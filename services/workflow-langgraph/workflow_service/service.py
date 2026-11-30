"""Single local writer. Every restart opens the same LangGraph threads."""

from contextlib import ExitStack
from datetime import UTC, datetime
import fcntl
from functools import wraps
import json
from pathlib import Path
import re
import sqlite3
from threading import RLock

from langgraph.checkpoint.serde.jsonplus import JsonPlusSerializer
from langgraph.checkpoint.sqlite import SqliteSaver
from langgraph.types import Command
from langsmith import tracing_context

from .graph import Context, compile_graph
from .mcp import CoreError
from .requests import confirm_cancel, recorded, request_key, same_request
from .signing import child_status, validate_plan
from .state import ACTIONS, COMPOSITE, SCHEMA, SERVICE, TERMINAL, VERSION, deadline, new_state, state_digest


def serialized(method):
    @wraps(method)
    def run_locked(self, *args, **kwargs):
        with self.lock:
            return method(self, *args, **kwargs)
    return run_locked


class WorkflowService:
    def __init__(self, directory, owner, admins=()):
        self.files = ExitStack()
        self.lock = RLock()
        try:
            directory = Path(directory)
            directory.mkdir(mode=0o700, parents=True, exist_ok=True)
            lock = self.files.enter_context((directory / "writer.lock").open("a"))
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            self.owner, self.admins = owner, set(admins)
            self.checkpoints = self.database(directory / "checkpoints.sqlite3")
            with self.checkpoints:
                self.checkpoints.execute("CREATE TABLE IF NOT EXISTS binding "
                                         "(slot INTEGER PRIMARY KEY, workspace TEXT, initiator TEXT)")
                self.checkpoints.execute("INSERT OR IGNORE INTO binding VALUES (1,?,?)",
                                         (owner.workspace, owner.actor))
                self.checkpoints.execute("CREATE TABLE IF NOT EXISTS start_requests "
                                         "(key TEXT PRIMARY KEY, fingerprint TEXT NOT NULL, initial_state TEXT NOT NULL)")
                self.checkpoints.execute("CREATE TABLE IF NOT EXISTS cancel_previews "
                                         "(token_hash TEXT PRIMARY KEY, binding TEXT NOT NULL, expires INTEGER NOT NULL)")
                self.checkpoints.execute("CREATE TABLE IF NOT EXISTS confirmed_cancels "
                                         "(workflow_id TEXT PRIMARY KEY, intent TEXT NOT NULL)")
                binding = self.checkpoints.execute("SELECT workspace,initiator FROM binding WHERE slot=1").fetchone()
                if binding != (owner.workspace, owner.actor):
                    raise ValueError("State directory belongs to another workspace or initiator")
            saver = SqliteSaver(self.checkpoints, serde=JsonPlusSerializer(allowed_msgpack_modules=[]))
            saver.setup()
            self.graph = compile_graph(saver)
            self.audit = self.database(directory / "audit.sqlite3")
            self.audit.executescript("""
                CREATE TABLE IF NOT EXISTS events (
                    workflow_id TEXT NOT NULL, seq INTEGER NOT NULL, entry TEXT NOT NULL,
                    PRIMARY KEY (workflow_id, seq)
                );
                CREATE TRIGGER IF NOT EXISTS events_no_update BEFORE UPDATE ON events
                    BEGIN SELECT RAISE(ABORT, 'append only'); END;
                CREATE TRIGGER IF NOT EXISTS events_no_delete BEFORE DELETE ON events
                    BEGIN SELECT RAISE(ABORT, 'append only'); END;
                CREATE TRIGGER IF NOT EXISTS events_next_seq BEFORE INSERT ON events
                    WHEN NEW.seq != (SELECT coalesce(max(seq),0)+1 FROM events WHERE workflow_id=NEW.workflow_id)
                    BEGIN SELECT RAISE(ABORT, 'expected next seq'); END;
            """)
            for wf in self.thread_ids():
                snap = self.graph.get_state(self.config(wf))
                if "state" not in snap.values and snap.next == ("__start__",):
                    self.run(wf, None, Context(self.owner, self.owner))
                else:
                    self.finish_confirmed_cancel(self.snapshot(wf))
        except BaseException:
            self.close()
            raise

    def database(self, path):
        conn = sqlite3.connect(path, check_same_thread=False)
        self.files.callback(conn.close)
        return conn

    def close(self):
        self.files.close()

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()

    def thread_ids(self):
        return [r[0] for r in self.checkpoints.execute(
            "SELECT DISTINCT thread_id FROM checkpoints WHERE checkpoint_ns = '' ORDER BY thread_id")]

    @staticmethod
    def config(wf):
        if not isinstance(wf, str) or not re.fullmatch(r"[0-7][0-9A-HJKMNP-TV-Z]{25}", wf):
            raise ValueError("Invalid workflow ULID")
        return {"configurable": {"thread_id": wf}, "max_concurrency": 8}

    def project_events(self, wf, journal):
        # The checkpoint is a durable outbox. A crash between the two database
        # commits leaves a suffix to append on next open, without orphan events.
        with self.audit:
            existing = self.audit.execute(
                "SELECT seq,entry FROM events WHERE workflow_id=? ORDER BY seq", (wf,)).fetchall()
            if len(existing) > len(journal):
                raise RuntimeError("Checkpoint is older than the audit log")
            for seq, event in enumerate(journal, 1):
                if (event["workflow_id"], event["seq"]) != (wf, seq):
                    raise RuntimeError("Broken audit sequence in checkpoint")
                entry = json.dumps(event, ensure_ascii=False, sort_keys=True, separators=(",", ":"))
                if seq > len(existing):
                    self.audit.execute("INSERT INTO events VALUES (?,?,?)", (wf, seq, entry))
                elif existing[seq - 1] != (seq, entry):
                    raise RuntimeError("Checkpoint and append-only audit disagree")

    def snapshot(self, wf):
        snap = self.graph.get_state(self.config(wf))
        if not snap.values:
            raise KeyError(wf)
        state = snap.values["state"]
        SCHEMA.validate(state)
        if (state["workflow_id"], state["graph_version"]) != (wf, VERSION):
            raise RuntimeError("Checkpoint thread ID or graph version mismatch")
        journal = snap.values["journal"]
        if journal and journal[-1].get("state_sha256") != state_digest(state):
            raise RuntimeError("Checkpoint state digest mismatch")
        if state["status"] == "waiting":
            pending = state["pending"]
            if pending and pending["kind"] == "signing":
                result = state["result"]
                if (state.get("current_stage") != "signing" or pending["signing_id"] != result["signing_id"]
                        or pending["content_hash"] != result["pdf_hash"] or pending["revision"] != state["payload"]["revision"]):
                    raise RuntimeError("Pending signature disagrees with checkpoint")
            elif not pending or (pending["step_id"], pending["revision"], pending["content_hash"]) != (
                state["steps"][state["current_step"]]["step_id"],
                state["payload"]["revision"], state["payload"]["content_hash"]
            ):
                raise RuntimeError("Pending approval disagrees with checkpoint")
            if any(i.value["pending"] != pending for i in snap.interrupts):
                raise RuntimeError("Interrupt disagrees with pending approval")
        self.project_events(wf, journal)
        return snap

    def run(self, wf, command, ctx):
        try:
            with tracing_context(enabled=False):
                self.graph.invoke(command, self.config(wf), context=ctx, durability="sync")
        finally:
            snap = self.snapshot(wf)
        return snap.values["state"]

    @serialized
    def start(self, caller, *, path, steps, graph_id="approval", deadline=None, rule_set=None,
              signing=None, idempotency_key=None, **signing_options):
        if caller.kind != "human" or caller.actor != self.owner.actor:
            raise PermissionError("Start with the local initiator's MCP session")
        if signing_options and signing is not None:
            raise ValueError("Specify the signing plan only once")
        plan = signing if signing is not None else signing_options
        req = request_key(idempotency_key, [caller.actor, path, graph_id, steps, deadline, rule_set, plan])
        if req:
            row = self.checkpoints.execute("SELECT fingerprint,initial_state FROM start_requests WHERE key=?",
                                           (req["key"],)).fetchone()
            if row:
                same_request(row[0], req["fingerprint"])
                s = json.loads(row[1])
                wf = s["workflow_id"]
                snap = self.graph.get_state(self.config(wf))
                if "state" in snap.values:
                    return self.status(caller, wf)
                if snap.next:
                    return self.run(wf, None, Context(self.owner, caller))
                return self.run(wf, {"state": s, "journal": [], "responses": []}, Context(self.owner, caller))
        if graph_id == COMPOSITE:
            validate_plan(caller, plan, steps)
        elif plan or signing is not None:
            raise ValueError("Signing parameters require approval_to_signing")
        meta = caller.meta(path=path)
        if (graph_id in ("finalize", COMPOSITE) and not rule_set and meta["format"] == "jsheet"
                and caller.has_invoice_layout(meta["document_id"])):
            rule_set = "invoice-jp"
        s = new_state(meta, caller.actor, graph_id, steps, deadline, rule_set, plan)
        if req:
            with self.checkpoints:
                self.checkpoints.execute("INSERT INTO start_requests VALUES (?,?,?)",
                                         (req["key"], req["fingerprint"], json.dumps(s)))
        return self.run(s["workflow_id"], {"state": s, "journal": [], "responses": []}, Context(self.owner, caller))

    def accessible(self, caller, wf):
        snap = self.snapshot(wf)
        s = snap.values["state"]
        if caller.kind != "human" or not (caller.actor == s["initiator"] or caller.actor in self.admins
                or any(caller.actor in step.get("assignees", []) for step in s["steps"])
                or caller.actor in s["payload"].get("signing_participants", [])):
            raise PermissionError("Participant access required")
        return self.finish_confirmed_cancel(snap)

    def finish_confirmed_cancel(self, snap):
        s = snap.values["state"]
        if s["graph_id"] != COMPOSITE:
            return snap
        wf = s["workflow_id"]
        row = self.checkpoints.execute("SELECT intent FROM confirmed_cancels WHERE workflow_id=?", (wf,)).fetchone()
        if row:
            intent = json.loads(row[0])
            if intent["actor"] != self.owner.actor or s["initiator"] != intent["actor"]:
                raise RuntimeError("Cancellation principal disagrees with checkpoint")
            if s["status"] not in TERMINAL and not s["result"].get("signing_id"):
                ctx = Context(self.owner, self.owner, "__cancel__", request=intent["request"], reason=intent["reason"])
                self.control(snap, ctx)
                snap = self.snapshot(wf)
            with self.checkpoints:
                self.checkpoints.execute("DELETE FROM confirmed_cancels WHERE workflow_id=?", (wf,))
        return snap

    def refresh_signing(self, snap, ctx):
        state = snap.values["state"]
        if state.get("current_stage") == "signing" and state["status"] == "waiting":
            if not snap.interrupts:
                self.run(state["workflow_id"], None, ctx)
                snap = self.snapshot(state["workflow_id"])
                state = snap.values["state"]
                if state["status"] != "waiting":
                    return state
            child = child_status(state, ctx.owner)
            if child["result"]["evidence"] != state["result"]["evidence"]:
                return self.run(state["workflow_id"], Command(resume={snap.interrupts[0].id: "refresh"}), ctx)
        return state

    @serialized
    def status(self, caller, wf):
        snap = self.accessible(caller, wf)
        s = snap.values["state"]
        ctx = Context(self.owner, caller)
        if (s["graph_id"] == COMPOSITE and s["status"] not in TERMINAL and s["current_stage"] != "signing"
                and s["deadline"] and deadline(s["deadline"]) <= datetime.now(UTC)):
            return self.control(snap, Context(self.owner, caller, "__timeout__"))
        return self.refresh_signing(snap, ctx)

    @serialized
    def history(self, caller, wf):
        self.status(caller, wf)
        return [json.loads(r[0]) for r in self.audit.execute(
            "SELECT entry FROM events WHERE workflow_id=? ORDER BY seq", (wf,))]

    def signal(self, snap, ctx, answer):
        pending = snap.values["state"]["pending"]
        branches = {i.value["assignee"]: i.id for i in snap.interrupts}
        if set(branches) != set(pending["assignees"]):
            raise RuntimeError("Recover the interrupted graph before submitting a response")
        control = answer["decision"].startswith("__")
        target = next(iter(branches)) if control else answer["actor"]
        resume = {key: answer if actor == target else {"decision": "__defer__"}
                  for actor, key in branches.items()}
        return self.run(snap.values["state"]["workflow_id"], Command(resume=resume), ctx)

    @serialized
    def respond(self, caller, wf, *, step_id, round, decision, content_hash_seen=None, comment="",
                idempotency_key=None, confirmation_token=None):
        snap = self.accessible(caller, wf)
        state = snap.values["state"]
        # Recover an accepted Command that was interrupted between the
        # reviewer task and the aggregate checkpoint before considering a new vote.
        if self.incomplete_review(snap):
            self.run(wf, None, Context(self.owner, caller))
            snap = self.snapshot(wf)
            state = snap.values["state"]
        req = request_key(idempotency_key, ["resume", step_id, round, decision, content_hash_seen, comment])
        if recorded(snap, caller.actor, req):
            if state["status"] == "running" and caller.actor != state["payload"]["last_approver"]:
                return self.status(caller, wf)
            return self.recover(caller, wf)
        if state["graph_id"] == COMPOSITE and step_id in ("signing_request", "signing_sign"):
            if round != state["payload"]["round"] or not state["result"].get("signing_id"):
                raise CoreError.error("validation_failed", "The parent has no matching signing stage")
            if not isinstance(comment, str) or (comment and decision != "decline"):
                raise ValueError("A signing comment belongs to a decline")
            if step_id == "signing_request" and decision == "send":
                if content_hash_seen is not None and content_hash_seen != state["result"]["pdf_hash"]:
                    raise CoreError.error("revision_conflict", "提示された確定 PDF のハッシュが一致しません。")
                args = {}
                if confirmation_token is not None:
                    args["confirmation_token"] = confirmation_token
            elif step_id == "signing_sign" and decision in ("viewed", "agree", "decline"):
                if confirmation_token is not None or not isinstance(content_hash_seen, str):
                    raise ValueError("Sign with the presented PDF hash")
                args = {"response": decision, "document_hash_seen": content_hash_seen}
                if decision == "decline":
                    args["reason"] = comment
            else:
                raise ValueError("Invalid signing decision")
            return self.signing_action(caller, snap, step_id, args, req, decision)
        if confirmation_token is not None:
            raise ValueError("Unexpected confirmation token")
        pending = state["pending"]
        if not pending or (pending["step_id"], pending["round"]) != (step_id, round):
            raise ValueError("No matching pending step and round")
        if caller.actor not in pending["assignees"]:
            raise PermissionError("Response requires the assigned human's MCP session")
        if not isinstance(comment, str) or (decision in ("reject", "request_changes") and not comment.strip()):
            raise ValueError("A reason is required")
        if pending["kind"] == "changes_requested":
            if decision != "resubmit":
                raise ValueError("Waiting for resubmission")
        elif decision not in ACTIONS or not isinstance(content_hash_seen, str) or not re.fullmatch(
            r"sha256:[0-9a-f]{64}", content_hash_seen
        ):
            raise ValueError("Specify a decision and the SHA-256 shown to the reviewer")
        return self.signal(snap, Context(self.owner, caller), {
            "actor": caller.actor, "decision": decision, "comment": comment,
            "content_hash_seen": content_hash_seen, "request": req,
        })

    def signing_action(self, caller, snap, tool, args, req, decision):
        s = snap.values["state"]
        result = s["result"]
        # One scope per service parent and caller key. The product also binds
        # the receipt and confirmation to the authenticated actor and arguments.
        key = req["key"] if req else state_digest([caller.actor, tool, decision])
        try:
            caller.call(tool, signing_id=result["signing_id"], base_revision=result["revision"],
                        idempotency_key=f'{s["workflow_id"]}:{key}', **args)
        except CoreError:
            self.refresh_signing(snap, Context(self.owner, caller))
            raise
        return self.refresh_signing(snap, Context(self.owner, caller))

    def control(self, snap, ctx):
        wf = snap.values["state"]["workflow_id"]
        if not snap.interrupts:
            self.run(wf, None, ctx)
            snap = self.snapshot(wf)
        if snap.interrupts:
            if (snap.values["state"]["pending"] or {}).get("kind") == "signing":
                return self.refresh_signing(snap, ctx)
            if snap.values["state"]["status"] == "running":
                return self.run(wf, Command(resume={snap.interrupts[0].id: ctx.control}), ctx)
            actor = ctx.caller.actor if ctx.control == "__cancel__" else SERVICE
            return self.signal(snap, ctx, {"decision": ctx.control, "actor": actor})
        return snap.values["state"]

    @serialized
    def cancel(self, caller, wf, *, idempotency_key=None, confirmation_token=None, reason=None):
        snap = self.accessible(caller, wf)
        s = snap.values["state"]
        if caller.actor != s["initiator"] and (s["graph_id"] == COMPOSITE or caller.actor not in self.admins):
            raise PermissionError("Cancellation requires the initiator for a composite workflow")
        if reason is not None and (not isinstance(reason, str) or not reason.strip()):
            raise ValueError("Specify a nonempty cancellation reason")
        req = request_key(idempotency_key, ["cancel", reason])
        if recorded(snap, caller.actor, req):
            return self.recover(caller, wf)
        if s.get("current_stage") == "finalize" and s["payload"]["core_workflow_id"] and s["status"] not in TERMINAL:
            child = child_status(s, self.owner)
            if (child["result"] or {}).get("signing_id") or child["status"] in TERMINAL:
                self.recover(caller, wf)
                snap = self.snapshot(wf)
                s = snap.values["state"]
        if s["graph_id"] == COMPOSITE and s["result"].get("signing_id"):
            args = {"reason": reason or "開始者による取り消し"}
            if confirmation_token is not None:
                args["confirmation_token"] = confirmation_token
            return self.signing_action(caller, snap, "signing_cancel", args, req, "cancel")
        if s["status"] in TERMINAL:
            raise ValueError("Workflow is terminal")
        if s["graph_id"] == COMPOSITE:
            try:
                meta = self.owner.meta(document_id=s["document_id"])
                source_version = [meta["document_id"], meta["revision"], meta["content_hash"]]
            except CoreError as exc:
                if exc.code not in ("not_found", "validation_failed"):
                    raise
                source_version = exc.code
            confirm_cancel(self.checkpoints, s, caller.actor, reason, req, confirmation_token, source_version)
            end = self.finish_confirmed_cancel(snap).values["state"]
            if end["status"] not in TERMINAL:
                raise CoreError.error("confirmation_mismatch", "署名段に移りました。取り消しを再確認してください。")
            return end
        return self.control(snap, Context(self.owner, caller, "__cancel__", request=req, reason=reason))

    @staticmethod
    def incomplete_review(snap):
        pending = snap.values["state"]["pending"]
        return (snap.next and pending and pending["kind"] != "signing"
                and set(pending["assignees"]) != {i.value["assignee"] for i in snap.interrupts})

    @serialized
    def recover(self, caller, wf):
        snap = self.accessible(caller, wf)
        if snap.values["state"].get("current_stage") == "signing" and snap.values["state"]["status"] == "waiting":
            return self.refresh_signing(snap, Context(self.owner, caller))
        if snap.interrupts and snap.values["state"]["status"] == "running":
            return self.run(wf, Command(resume={snap.interrupts[0].id: "retry"}), Context(self.owner, caller))
        if snap.next and (not snap.interrupts or self.incomplete_review(snap)):
            return self.run(wf, None, Context(self.owner, caller))
        return snap.values["state"]

    @serialized
    def scan_deadlines(self, as_of=None):
        at = as_of or datetime.now(UTC)
        changed = []
        for wf in self.thread_ids():
            snap = self.finish_confirmed_cancel(self.snapshot(wf))
            s = snap.values["state"]
            if s["status"] in TERMINAL:
                continue
            if s.get("current_stage") == "signing":
                updated = self.refresh_signing(snap, Context(self.owner, self.owner))
                if s != updated:
                    changed.append(wf)
                continue
            step = s["steps"][s["current_step"]]
            if s["deadline"] and deadline(s["deadline"]) <= at:
                signal = "__timeout__"
            elif (snap.interrupts and step.get("deadline") and deadline(step["deadline"]) <= at
                  and s["payload"].get("reminded") != [s["payload"]["round"], step["step_id"]]):
                signal = "__remind__"
            else:
                continue
            self.control(snap, Context(self.owner, self.owner, signal, at))
            changed.append(wf)
        return changed
