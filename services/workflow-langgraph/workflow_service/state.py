"""Version 1 of the approval, finalize and composite JSON state (WORKFLOW_SPEC §§2–7)."""

from copy import deepcopy
from datetime import UTC, datetime
from pathlib import Path
import json
import hashlib
import re
import secrets
import time

from jsonschema import Draft202012Validator

SCHEMA = Draft202012Validator(json.loads(
    (Path(__file__).resolve().parents[3] / "docs/schemas/workflow-state.json").read_text()
))
VERSION = "1"
SERVICE = "service:workflow"
TERMINAL = {"completed", "rejected", "cancelled", "expired", "failed"}
ACTIONS = {"approve": "approved", "reject": "rejected", "request_changes": "changes_requested"}
COMPOSITE = "approval_to_signing"
RESERVED = {"validate", "verify_hash", "pdf_finalize", "notify"}


def now():
    return datetime.now(UTC).isoformat()


def state_digest(state):
    return hashlib.sha256(json.dumps(state, ensure_ascii=False, sort_keys=True,
                                     separators=(",", ":")).encode()).hexdigest()


def deadline(value):
    if value is None:
        return None
    if not isinstance(value, str) or not re.fullmatch(
        r"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d+)?(?:Z|[+-]\d{2}:\d{2})", value
    ):
        raise ValueError("deadline requires an RFC3339 timestamp with an offset")
    return datetime.fromisoformat(value)


def ulid():
    alphabet = "0123456789ABCDEFGHJKMNPQRSTVWXYZ"
    value = ((time.time_ns() // 1_000_000) << 80) | secrets.randbits(80)
    return "".join(alphabet[(value >> shift) & 31] for shift in range(125, -1, -5))


def new_state(meta, initiator, graph_id, steps, overall_deadline, rule_set, signing=None):
    if graph_id not in {"approval", "finalize", COMPOSITE} or rule_set not in (None, "invoice-jp"):
        raise ValueError("Unsupported graph or form rule")
    if graph_id == "approval" and rule_set:
        raise ValueError("Form rules apply to finalize workflows")
    if not isinstance(steps, list) or not 1 <= len(steps) <= 100:
        raise ValueError("Specify 1–100 approval steps")
    deadline(overall_deadline)
    review = []
    ids = RESERVED | ({"signing", "signing_request", "signing_sign"} if graph_id == COMPOSITE else set())
    for i, spec in enumerate(steps, 1):
        if not isinstance(spec, dict) or spec.keys() - {
            "step_id", "title", "kind", "assignees", "mode", "quorum", "deadline"
        }:
            raise ValueError("Invalid approval step")
        step_id = spec.get("step_id", f"s{i}")
        people = spec.get("assignees")
        if (not isinstance(step_id, str) or not step_id or step_id in ids or step_id.startswith("pdf_finalize.")
                or spec.get("kind", "approval") != "approval"):
            raise ValueError("Each approval step needs a unique ID")
        if not isinstance(people, list) or not 1 <= len(people) <= 1000 or not all(
            isinstance(p, str) and re.fullmatch(r"user:\S+|uid:[0-9]+", p) for p in people
        ) or len(set(people)) != len(people):
            raise ValueError("Specify distinct human assignees")
        mode, quorum = spec.get("mode", "sequential"), spec.get("quorum", "all")
        if mode not in ("sequential", "parallel") or quorum not in ("all", "any", "majority"):
            raise ValueError("Unknown approval mode or quorum")
        if mode == "sequential" and quorum != "all":
            raise ValueError("Sequential approval requires all reviewers")
        if graph_id == "finalize" and quorum != "all":
            raise ValueError("Publication requires all assigned reviewers")
        deadline(spec.get("deadline"))
        ids.add(step_id)
        review.append({"step_id": step_id, "title": spec.get("title", step_id), "kind": "approval",
                       "mode": mode, "quorum": quorum, "assignees": people.copy(),
                       "deadline": spec.get("deadline"), "status": "pending", "decisions": []})
    if graph_id in ("finalize", COMPOSITE):
        def auto(step_id, title, kind):
            return {"step_id": step_id, "title": title, "kind": kind, "status": "pending"}
        review = [auto("validate", "文書の検証", "check"), *review,
                  auto("verify_hash", "承認版の照合", "check"),
                  auto("pdf_finalize", "PDF の確定", "action"), auto("notify", "確定記録", "notify")]
        if graph_id == COMPOSITE:
            review.append(auto("signing", "L1 署名", "action"))
    at = now()
    state = {"workflow_id": ulid(), "graph_id": graph_id, "graph_version": VERSION,
             "document_id": meta["document_id"], "base_revision": meta["revision"],
             "approved_hash": None, "initiator": initiator, "status": "running",
             "steps": review, "current_step": 0, "pending": None, "result": None, "error": None,
             "created_at": at, "updated_at": at, "deadline": overall_deadline,
             "payload": {"revision": meta["revision"], "content_hash": meta["content_hash"],
                         "round": 1, "rule_set": rule_set, "last_approver": None,
                         "core_workflow_id": None}}
    if graph_id == COMPOSITE:
        state.update(current_stage="approval", result={})
        state["payload"]["signing_plan"] = signing
    SCHEMA.validate(state)
    return state


class Turn:
    """One coordinator node's immutable input, JSON updates and ordered audit events."""

    def __init__(self, frame):
        self.s = deepcopy(frame["state"])
        self.p = self.s["payload"]
        self.events = []
        self.seq = len(frame["journal"])

    @property
    def step(self):
        return self.s["steps"][self.s["current_step"]]

    def event(self, kind, summary, actor=SERVICE, **details):
        at = now()
        self.s["updated_at"] = at
        self.events.append({
            "workflow_id": self.s["workflow_id"], "seq": self.seq + len(self.events) + 1,
            **({"stage": self.s["current_stage"]} if "current_stage" in self.s else {}),
            "at": at, "type": kind, "summary": summary, "actor": actor, "executor": SERVICE,
            "step_id": self.step["step_id"], "status": self.s["status"], "round": self.p["round"],
            "document_revision": self.p["revision"], "content_hash": self.p["content_hash"], **details,
        })

    def start_step(self):
        self.step["status"] = "active"
        self.event("step_started", self.step["title"])

    def complete_step(self):
        self.step["status"] = "completed"
        self.event("step_completed", self.step["title"])
        if self.s["current_step"] + 1 < len(self.s["steps"]):
            self.s["current_step"] += 1

    def wait(self, diff="", *, changes=False):
        if self.step["status"] == "pending":
            self.start_step()
        current = self.current_votes()
        people = [p for p in self.step["assignees"] if p not in current]
        if self.step["mode"] == "sequential":
            people = people[:1]
        self.step["status"] = self.s["status"] = "waiting"
        self.s["pending"] = {
            "kind": "changes_requested" if changes else "approval", "step_id": self.step["step_id"],
            "title": self.step["title"], "summary": "修正後に再提出してください。" if changes else "提示した版を確認してください。",
            "document_id": self.s["document_id"], "revision": self.p["revision"],
            "content_hash": self.p["content_hash"], "diff_summary": diff or self.p.get("diff_summary", ""),
            "round": self.p["round"],
            "actions": [] if changes else list(ACTIONS), "requested_at": now(),
            "assignees": [self.s["initiator"]] if changes else people,
        }
        self.event("waiting", self.s["pending"]["summary"], assignees=self.s["pending"]["assignees"])

    def current_votes(self):
        return {v["actor"]: v for v in self.step["decisions"] if v["round"] == self.p["round"]}

    def matches(self, meta):
        return (self.s["document_id"], self.p["revision"], self.p["content_hash"]) == (
            meta["document_id"], meta["revision"], meta["content_hash"])

    def stopped(self, code, actor, reason):
        if self.s["graph_id"] == COMPOSITE:
            self.s["stopped"] = {"stage": self.s["current_stage"], "code": code, "actor": actor, "reason": reason}

    def finish(self, status, outcome, actor=SERVICE, *, stopped=None, **details):
        if self.step["status"] in {"active", "waiting"}:
            self.step["status"] = "failed" if status in {"rejected", "failed"} else "skipped"
        for step in self.s["steps"]:
            if step["status"] == "pending":
                step["status"] = "skipped"
        result = {"outcome": outcome, **details}
        if self.s["graph_id"] == COMPOSITE:
            if stopped:
                self.s.update(current_stage=stopped["stage"], stopped=stopped)
            elif status != "completed":
                self.stopped(details.get("code", outcome), actor, details.get("reason") or self.s["error"] or outcome)
            result = {**self.s["result"], **result}
        self.s.update(status=status, pending=None, result=result)
        self.event(status, outcome, actor, **details, **({"stopped": self.s["stopped"]} if self.s.get("stopped") else {}))

    def fail(self, code, message):
        self.s["error"] = {"code": code, "message": message, "retryable": False}
        self.finish("failed", "failed", code=code)

    def new_round(self, meta, diff, *, resubmitted=False):
        if self.s["graph_id"] == COMPOSITE:
            if resubmitted:
                self.s.pop("stopped", None)
            else:
                self.stopped("revision_conflict", SERVICE,
                             {"revision": meta["revision"], "content_hash": meta["content_hash"]})
            self.s.update(current_stage="approval", result={})
        self.p.update(revision=meta["revision"], content_hash=meta["content_hash"],
                      round=self.p["round"] + 1, last_approver=None, core_workflow_id=None,
                      diff_summary=diff)
        self.s.update(approved_hash=None, current_step=0, pending=None, status="running", error=None)
        for step in self.s["steps"]:
            step["status"] = "pending"
            if step["step_id"].split(".")[0] == "pdf_finalize":
                # Different approved rounds are different MCP requests. A
                # transport replay within a round must retain exactly one key.
                step["step_id"] = f'pdf_finalize.r{self.p["round"]}'
        self.event("review_restarted", diff)

    def output(self):
        self.events[-1]["state_sha256"] = state_digest(self.s)
        return {"state": self.s, "journal": self.events}
