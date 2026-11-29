"""Drive separate authenticated stdio sessions against one on-disk workspace."""

import concurrent.futures
import contextlib
import hashlib
import json
import os
from pathlib import Path
import secrets
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time
from datetime import datetime, timedelta, timezone

sys.dont_write_bytecode = True
from stdio import client, DOC, FIXTURES, GOLDEN

OWNER = "user:writer"
A, B, C = "user:alice", "user:bob", "user:chika"
ADMIN, OUTSIDER, AGENT, SERVICE = "user:admin", "user:viewer", "agent:desk", "service:workflow"
FLOW = {
    "workflow_start",
    "workflow_get_status",
    "workflow_list_pending",
    "workflow_approve",
    "workflow_reject",
    "workflow_cancel",
}
DB = ".office-state.sqlite3"


class Harness:
    def __init__(self, binary, root):
        self.binary, self.root = binary, root
        self.folder = root / "team"
        self.folder.mkdir()
        self.doc = self.folder / DOC
        shutil.copy2(FIXTURES / DOC, self.doc)
        self.raw = self.doc.read_bytes()
        self.tokens = {
            actor: secrets.token_hex(32) for actor in (OWNER, A, B, C, ADMIN, OUTSIDER, AGENT, SERVICE)
        }
        accounts = {
            hashlib.sha256(token.encode()).hexdigest(): {
                "id": actor,
                "admin": actor == ADMIN,
                "document_access": "edit" if actor == OWNER else "read" if actor in (A, B, C) else "none",
            }
            for actor, token in self.tokens.items()
        }
        self.config = root / ".office-actors.json"
        with self.config.open("x", encoding="utf-8") as f:
            self.config.chmod(0o600)
            json.dump(accounts, f)
        self.stack = contextlib.ExitStack()
        self.clients = {}

    def session(self, actor):
        if actor not in self.clients:
            self.clients[actor] = self.stack.enter_context(
                client(self.binary, self.root, token=self.tokens[actor])
            )
        return self.clients[actor]

    def call(self, actor, tool, args=None, error=None):
        return self.session(actor).call(tool, args, error)

    def start(self, steps, key=None, extra=None):
        args = {
            "path": "team/" + DOC,
            "workflow": "approval",
            "base_revision": 1,
            "params": {"steps": steps, **(extra or {})},
        }
        if key:
            args["idempotency_key"] = key
        return self.call(OWNER, "workflow_start", args)

    def status(self, wf, actor=OWNER):
        return self.call(actor, "workflow_get_status", {"workflow_id": wf["workflow_id"]})

    def vote(self, actor, wf, tool="workflow_approve", error=None, **fields):
        return self.call(
            actor,
            tool,
            {
                "workflow_id": wf["workflow_id"],
                "base_revision": wf["revision"],
                "step_id": wf["pending"]["step_id"],
                "content_hash_seen": wf["pending"]["content_hash"],
                **fields,
            },
            error,
        )

    def pending(self, actor):
        return self.call(actor, "workflow_list_pending")["pending"]

    def events(self, wf):
        return [r["type"] for r in self.status(wf)["history"]]

    def audits(self, wf):
        with sqlite3.connect(self.folder / DB) as db:
            rows = (json.loads(r[0]) for r in db.execute("SELECT entry FROM audit ORDER BY seq"))
            return [r for r in rows if r.get("workflow_id") == wf["workflow_id"]]

    def edit(self, revision=1):
        return self.call(
            OWNER,
            "doc_update_meta",
            {"path": "team/" + DOC, "base_revision": revision, "meta": {"title": "修正後の週報"}},
        )


def sequential(h):
    wf = h.start([{"assignees": [A, B]}], key="one-request")
    assert h.start([{"assignees": [A, B]}], key="one-request") == wf
    assert wf["thread_id"] == wf["workflow_id"] and wf["status"] == "waiting"
    assert not h.pending(B) and [p["workflow_id"] for p in h.pending(A)] == [wf["workflow_id"]]
    h.vote(B, wf, error="permission_denied")
    first = h.vote(A, wf, comment="初回確認", idempotency_key="alice")
    assert (
        first["status"] == "waiting"
        and first["pending"]["assignees"] == [B]
        and first["approved_hash"] is None
    )
    assert h.vote(A, wf, comment="初回確認", idempotency_key="alice") == first
    assert h.pending(A) == [] and len(h.pending(B)) == 1
    last = h.vote(B, first)
    assert last["status"] == "completed" and last["pending"] is None
    assert last["approved_hash"] == wf["content_hash"] == "sha256:" + GOLDEN[DOC]
    state = h.status(wf)
    assert state["result"]["outcome"] == "approved"
    assert [d["actor"] for d in state["steps"][0]["decisions"]] == [A, B]
    history = state["history"]
    assert [e["seq"] for e in history] == list(range(1, len(history) + 1))
    assert [e["actor"] for e in history if e["type"] == "decision"] == [A, B]
    applied = [a for a in h.audits(wf) if a["status"] not in ("replayed", "permission_denied")]
    assert [(e["seq"], e["type"]) for e in history] == [(a["seq"], a["status"]) for a in applied]
    assert all(a["actor"]["kind"] == "human" for a in applied)
    assert "初回確認" not in json.dumps(applied, ensure_ascii=False)
    h.vote(B, first, error="validation_failed")
    assert h.status(wf) == state and h.doc.read_bytes() == h.raw
    print(
        "sequential",
        wf["workflow_id"],
        "waiting Alice -> waiting Bob -> completed",
        last["approved_hash"],
        "events",
        len(history),
    )


def parallel(h):
    for quorum, needed in [("majority", 2), ("all", 3), ("any", 1)]:
        wf = h.start([{"assignees": [A, B, C], "mode": "parallel", "quorum": quorum}])
        state = wf
        for i, actor in enumerate([C, A, B][:needed], 1):
            state = h.vote(actor, state)
            if i < needed:
                assert state["status"] == "waiting" and actor not in state["pending"]["assignees"]
                h.vote(actor, state, error="permission_denied")
        assert state["status"] == "completed" and len(state["steps"][0]["decisions"]) == needed
        print("parallel", quorum, needed, "of 3", state["status"])
    wf = h.start([{"assignees": [A, B], "mode": "parallel"}, {"step_id": "review2", "assignees": [C]}])
    h.session(A)
    h.session(B)
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        list(pool.map(lambda a: h.vote(a, wf), [A, B]))
    state = h.status(wf)
    assert state["current_step"] == 1 and state["pending"]["step_id"] == "review2"
    assert {v["actor"] for v in state["steps"][0]["decisions"]} == {A, B}
    assert h.vote(C, state)["status"] == "completed"


def changed_document(h):
    wf = h.start([{"assignees": [A]}, {"assignees": [B]}])
    second = h.vote(A, wf)
    changed = h.edit()
    failure = h.vote(B, second, error="revision_conflict")
    assert failure["error"]["details"]["current_content_hash"] == changed["content_hash"]
    state = h.status(wf)
    assert state["base_revision"] == 1 and state["revision"] == 2 and state["current_step"] == 0
    assert (
        state["pending"]["assignees"] == [A] and state["pending"]["content_hash"] == changed["content_hash"]
    )
    assert len(state["steps"][0]["decisions"]) == 1 and not state["steps"][1]["decisions"]
    h.vote(A, state, content_hash_seen=wf["content_hash"], error="revision_conflict")
    assert h.status(wf) == state
    final = h.vote(B, h.vote(A, state))
    assert final["approved_hash"] == changed["content_hash"]
    assert [v["round"] for v in final["steps"][0]["decisions"]] == [1, 2]
    print(
        "changed document",
        wf["content_hash"],
        "->",
        final["approved_hash"],
        "old approval rejected, two new votes",
    )


def rejected(h):
    wf = h.start([{"assignees": [A, B]}])
    for fields in ({}, {"reason": ""}, {"reason": "  "}):
        h.vote(A, wf, "workflow_reject", "validation_failed", **fields)
    result = h.vote(A, wf, "workflow_reject", reason="見積明細を確認")
    assert result["status"] == "rejected" and result["result"]["reason"] == "見積明細を確認"
    assert result["approved_hash"] is None and not h.pending(B)
    assert result["steps"][0]["decisions"][0]["comment"] == "見積明細を確認"
    state = h.status(wf)
    assert [e["comment"] for e in state["history"] if e["type"] == "decision"] == ["見積明細を確認"]
    h.vote(A, wf, error="validation_failed")
    assert h.status(wf) == state
    print("rejected", wf["workflow_id"], "reason retained in vote and history")


def changes(h):
    wf = h.start([{"assignees": [A, B]}])
    state = h.vote(B, h.vote(A, wf), "workflow_reject", decision="request_changes", reason="金額の再確認")
    assert state["status"] == "waiting" and state["pending"]["kind"] == "changes_requested"
    assert (
        state["pending"]["assignees"] == [OWNER] and h.pending(OWNER)[0]["resume_tool"] == "workflow_start"
    )
    h.vote(OWNER, state, error="permission_denied")
    edit = h.edit()
    args = {
        "workflow_id": wf["workflow_id"],
        "document_id": wf["document_id"],
        "base_revision": edit["revision"],
        "workflow": "approval",
        "idempotency_key": "corrected",
    }
    h.call(A, "workflow_start", args, "permission_denied")
    state = h.call(OWNER, "workflow_start", args)
    assert (
        state["workflow_id"] == wf["workflow_id"]
        and state["current_step"] == 0
        and state["pending"]["assignees"] == [A]
    )
    assert h.call(OWNER, "workflow_start", args) == state
    last = h.vote(B, h.vote(A, state))
    assert last["approved_hash"] == edit["content_hash"] and last["payload"]["round"] == 2
    assert [v["decision"] for v in last["steps"][0]["decisions"]] == [
        "approved",
        "changes_requested",
        "approved",
        "approved",
    ]
    print(
        "changes requested -> waiting initiator -> resubmitted same ID -> completed; four immutable decisions"
    )


def restart(h):
    wf = h.start([{"assignees": [A, B]}])
    first = h.vote(A, wf)
    state = h.status(wf)
    h.stack.close()
    h.clients.clear()
    # Kill a live server while waiting, then start an unrelated stdio session.
    from stdio import Client

    interrupted = Client(h.binary, h.root, token=h.tokens[B])
    assert interrupted.call("workflow_get_status", {"workflow_id": wf["workflow_id"]}) == state
    interrupted.p.kill()
    interrupted.p.wait(timeout=10)
    assert h.status(wf, B) == state
    assert h.vote(B, first)["status"] == "completed"
    print(
        "restart",
        wf["workflow_id"],
        "history entries",
        len(state["history"]),
        "identical after process kill",
    )


def authority(h):
    wf = h.start([{"assignees": [A]}])
    state = h.status(wf)
    for actor in (OUTSIDER, AGENT, SERVICE, ADMIN):
        h.vote(actor, wf, error="permission_denied")
        h.vote(actor, wf, "workflow_reject", "permission_denied", reason="判断")
    for name in ("workflow_approve", "workflow_reject"):
        fields = {"reason": "判断"} if name == "workflow_reject" else {}
        h.vote(OUTSIDER, wf, name, "validation_failed", actor_id=A, **fields)
        h.call(
            OUTSIDER,
            name,
            {"workflow_id": wf["workflow_id"], "actor": A, "base_revision": 1, **fields},
            "validation_failed",
        )
    h.call(OUTSIDER, "workflow_get_status", {"workflow_id": wf["workflow_id"]}, "permission_denied")
    h.call(OUTSIDER, "workflow_list_pending", {"actor": A}, "permission_denied")
    assert h.pending(OUTSIDER) == [] and h.status(wf) == state
    assert h.call(AGENT, "office_get_capabilities")["actor"] == {"kind": "agent", "id": AGENT}
    h.call(ADMIN, "doc_get", {"path": "team/" + DOC}, "permission_denied")
    h.call(
        A,
        "doc_update_meta",
        {"path": "team/" + DOC, "base_revision": 1, "meta": {"title": "編集"}},
        "permission_denied",
    )
    for token in (None, secrets.token_hex(32)):
        env = os.environ.copy()
        env.pop("OFFICE_MCP_TOKEN", None)
        if token:
            env["OFFICE_MCP_TOKEN"] = token
        attempt = subprocess.run(
            [h.binary, "--workspace", h.root], input=b"", capture_output=True, env=env, timeout=15
        )
        assert attempt.returncode != 0
    print("outside assignee, admin acting as reviewer, agent, service and forged actors denied")


def cancel(h):
    for who in (OWNER, ADMIN):
        wf = h.start([{"assignees": [A, B]}])
        args = {
            "workflow_id": wf["workflow_id"],
            "base_revision": 1,
            "idempotency_key": "cancel-" + wf["workflow_id"],
        }
        h.call(A, "workflow_cancel", args, "permission_denied")
        preview = h.call(who, "workflow_cancel", args, "confirmation_required")
        assert (
            h.call(who, "workflow_cancel", args, "confirmation_required")["confirmation_token"]
            == preview["confirmation_token"]
        )
        h.vote(A, wf)
        h.call(
            who,
            "workflow_cancel",
            {**args, "confirmation_token": preview["confirmation_token"]},
            "confirmation_mismatch",
        )
        p = h.call(who, "workflow_cancel", args, "confirmation_required")
        h.call(
            A,
            "workflow_cancel",
            {**args, "confirmation_token": p["confirmation_token"]},
            "permission_denied",
        )
        confirm = {**args, "confirmation_token": p["confirmation_token"]}
        end = h.call(who, "workflow_cancel", confirm)
        assert end["status"] == "cancelled" and end["pending"] is None and end["approved_hash"] is None
        assert h.call(who, "workflow_cancel", confirm) == end
        h.vote(B, wf, error="validation_failed")
        audit = [e for e in h.audits(wf) if e["status"] == "cancelled"]
        assert len(audit) == 1 and audit[0]["confirmed_by"] == who
    print("cancel requires authenticated initiator/admin and confirmation for the current progress")


def terminal_and_scope(h):
    for graph in ("finalize", "signing", "approval_to_signing"):
        h.call(
            OWNER,
            "workflow_start",
            {"path": "team/" + DOC, "base_revision": 1, "workflow": graph},
            "unsupported",
        )
    start = {"path": "team/" + DOC, "base_revision": 1, "workflow": "approval"}
    for params in (
        {},
        {"steps": []},
        {"steps": [{"assignees": [A, A]}]},
        {"steps": [{"assignees": [AGENT]}]},
        {"steps": [{"assignees": [A], "decisions": [{"actor": B}]}]},
    ):
        h.call(OWNER, "workflow_start", {**start, "params": params}, "validation_failed")
    expired = h.start([{"assignees": [A]}], extra={"deadline": "2000-01-01T00:00:00Z"})
    assert expired["status"] == "expired" and h.events(expired).count("expired") == 1
    assert h.status(expired)["history"][-1]["actor"] == SERVICE
    h.call(
        A,
        "workflow_approve",
        {"workflow_id": expired["workflow_id"], "base_revision": 1},
        "validation_failed",
    )
    deadline = datetime.now(timezone.utc) + timedelta(seconds=2)
    active = h.start([{"assignees": [A]}], extra={"deadline": deadline.isoformat()})
    assert active["status"] == "waiting"
    time.sleep(max(0, (deadline - datetime.now(timezone.utc)).total_seconds()))
    assert h.pending(A) == []
    after = h.status(active)
    assert after["status"] == "expired" and h.status(active) == after
    assert sum(e["type"] == "expired" and e["actor"] == SERVICE for e in after["history"]) == 1
    live = h.start(
        [{"assignees": [A]}],
        extra={"deadline": (datetime.now(timezone.utc) + timedelta(days=1)).isoformat()},
    )
    corrupt = h.start([{"assignees": [A]}])
    cancellable = h.start([{"assignees": [A]}])
    h.doc.write_bytes(b"{")
    h.vote(A, corrupt, error="validation_failed")
    assert h.status(corrupt)["status"] == "failed"
    args = {"workflow_id": cancellable["workflow_id"], "base_revision": 1}
    preview = h.call(OWNER, "workflow_cancel", args, "confirmation_required")
    cancelled = h.call(
        OWNER, "workflow_cancel", {**args, "confirmation_token": preview["confirmation_token"]}
    )
    assert cancelled["status"] == "cancelled"
    h.doc.unlink()
    fail = h.vote(A, live, error="not_found")
    assert fail["error"]["details"]["status"] == "failed"
    failed = h.status(live)
    assert (
        failed["status"] == "failed" and failed["result"] and failed["error"] and failed["pending"] is None
    )
    assert h.status(live) == failed
    tools = h.session(OWNER).request("tools/list", {})["tools"]
    assert len(tools) == 28 and {t["name"] for t in tools if t["name"].startswith("workflow_")} == FLOW
    assert not any(t["name"].startswith("signing_") for t in tools)
    print("expired and failed terminal; 28 tools, unsupported graphs 3")


def atomic_checkpoint(h):
    wf = h.start([{"assignees": [A]}])
    before = h.status(wf)
    # A persistence failure after the checkpoint UPDATE must roll back the
    # decision, document audit, event and receipt as a unit.
    with sqlite3.connect(h.folder / DB) as db:
        db.execute(
            "CREATE TRIGGER stop_event BEFORE INSERT ON workflow_events BEGIN SELECT RAISE(ABORT,'simulated storage failure'); END"
        )
    h.vote(A, wf, error="validation_failed", idempotency_key="atomic")
    assert h.status(wf) == before
    with sqlite3.connect(h.folder / DB) as db:
        db.execute("DROP TRIGGER stop_event")
    final = h.vote(A, wf, idempotency_key="atomic")
    assert final["status"] == "completed" and h.vote(A, wf, idempotency_key="atomic") == final
    assert h.events(wf).count("decision") == 1
    print("failed checkpoint transaction rolled back; retry produced one decision and one receipt")


if __name__ == "__main__":
    cases = {
        fn.__name__: fn
        for fn in (
            sequential,
            parallel,
            changed_document,
            rejected,
            changes,
            restart,
            authority,
            cancel,
            terminal_and_scope,
            atomic_checkpoint,
        )
    }
    with tempfile.TemporaryDirectory(prefix="office-approval-") as tmp:
        h = Harness(sys.argv[2], Path(tmp))
        try:
            cases[sys.argv[1]](h)
        finally:
            h.stack.close()
