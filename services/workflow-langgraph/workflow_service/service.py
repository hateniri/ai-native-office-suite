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
from .state import ACTIONS, SCHEMA, SERVICE, TERMINAL, VERSION, deadline, new_state, state_digest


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
                    self.snapshot(wf)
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
            if not pending or (pending["step_id"], pending["revision"], pending["content_hash"]) != (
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
    def start(self, caller, *, path, steps, graph_id="approval", deadline=None, rule_set=None):
        if caller.kind != "human" or caller.actor != self.owner.actor:
            raise PermissionError("Start with the local initiator's MCP session")
        meta = caller.meta(path=path)
        if (graph_id == "finalize" and not rule_set and meta["format"] == "jsheet"
                and caller.has_invoice_layout(meta["document_id"])):
            rule_set = "invoice-jp"
        s = new_state(meta, caller.actor, graph_id, steps, deadline, rule_set)
        return self.run(s["workflow_id"], {"state": s, "journal": [], "responses": []},
                        Context(self.owner, caller))

    def accessible(self, caller, wf):
        snap = self.snapshot(wf)
        s = snap.values["state"]
        if caller.kind != "human" or not (caller.actor == s["initiator"] or caller.actor in self.admins
                or any(caller.actor in step.get("assignees", []) for step in s["steps"])):
            raise PermissionError("Participant access required")
        return snap

    @serialized
    def status(self, caller, wf):
        return self.accessible(caller, wf).values["state"]

    @serialized
    def history(self, caller, wf):
        self.accessible(caller, wf)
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
    def respond(self, caller, wf, *, step_id, round, decision, content_hash_seen=None, comment=""):
        snap = self.accessible(caller, wf)
        pending = snap.values["state"]["pending"]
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
            "content_hash_seen": content_hash_seen,
        })

    def control(self, snap, ctx):
        wf = snap.values["state"]["workflow_id"]
        if not snap.interrupts:
            self.run(wf, None, ctx)
            snap = self.snapshot(wf)
        if snap.interrupts:
            if snap.values["state"]["status"] == "running":
                return self.run(wf, Command(resume={snap.interrupts[0].id: ctx.control}), ctx)
            actor = ctx.caller.actor if ctx.control == "__cancel__" else SERVICE
            return self.signal(snap, ctx, {"decision": ctx.control, "actor": actor})
        return snap.values["state"]

    @serialized
    def cancel(self, caller, wf):
        snap = self.accessible(caller, wf)
        s = snap.values["state"]
        if caller.actor != s["initiator"] and caller.actor not in self.admins:
            raise PermissionError("Only the initiator or a local administrator may cancel")
        if s["status"] in TERMINAL:
            raise ValueError("Workflow is terminal")
        return self.control(snap, Context(self.owner, caller, "__cancel__"))

    @serialized
    def recover(self, caller, wf):
        snap = self.accessible(caller, wf)
        if snap.interrupts and snap.values["state"]["status"] == "running":
            return self.run(wf, Command(resume={snap.interrupts[0].id: "retry"}), Context(self.owner, caller))
        pending = snap.values["state"]["pending"]
        incomplete = pending and set(pending["assignees"]) != {i.value["assignee"] for i in snap.interrupts}
        if snap.next and (not snap.interrupts or incomplete):
            return self.run(wf, None, Context(self.owner, caller))
        return snap.values["state"]

    @serialized
    def scan_deadlines(self, as_of=None):
        at = as_of or datetime.now(UTC)
        changed = []
        for wf in self.thread_ids():
            snap = self.snapshot(wf)
            s = snap.values["state"]
            if s["status"] in TERMINAL:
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
