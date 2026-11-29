from dataclasses import dataclass
from datetime import UTC, datetime
from operator import add
from typing import Annotated, TypedDict

from langgraph.graph import END, START, StateGraph
from langgraph.runtime import Runtime
from langgraph.types import Overwrite, Send, interrupt

from .mcp import CoreError, Office
from .state import ACTIONS, SERVICE, TERMINAL, Turn, deadline, now


class Frame(TypedDict):
    state: dict
    journal: Annotated[list, add]
    responses: Annotated[list, add]


@dataclass
class Context:
    owner: Office
    caller: Office
    control: str | None = None
    as_of: datetime | None = None


def close_then(t, outcome, **details):
    # Persist why the core request is being closed before sending its cancel.
    # Its terminal receipt alone cannot distinguish a stale hash from a user cancel.
    t.p["close_child"] = {"outcome": outcome, **details}
    t.event("core_cancel_requested", outcome, core_workflow_id=t.p["core_workflow_id"])


def stop_if_due(t, ctx, signal=None):
    due = deadline(t.s["deadline"])
    if due and due <= (ctx.as_of or datetime.now(UTC)):
        status, actor = "expired", SERVICE
    elif signal == "__cancel__" or ctx.control == "__cancel__":
        status, actor = "cancelled", ctx.caller.actor
    else:
        return False
    if t.p["core_workflow_id"]:
        close_then(t, status, actor=actor)
    else:
        t.finish(status, status, actor)
    return True


def source(t, ctx):
    try:
        return ctx.owner.meta(document_id=t.s["document_id"])
    except CoreError as exc:
        if exc.code not in ("not_found", "validation_failed"):
            raise
        if t.p["core_workflow_id"]:
            close_then(t, "failed", code=exc.code, message=str(exc))
        else:
            t.fail(exc.code, str(exc))
        return None


def enter_review(t, ctx, diff=""):
    if t.step["step_id"] == "validate":
        t.start_step()
        if t.p["rule_set"]:
            try:
                report = ctx.owner.call("validate_form", document_id=t.s["document_id"],
                                        rule_set=t.p["rule_set"])
            except CoreError as exc:
                t.fail(exc.code, str(exc))
                return
            if report["issues"]:
                t.fail("validation_failed", "帳票検証に失敗しました。")
                return
        t.complete_step()
    t.wait(diff)


def begin(frame: Frame, runtime: Runtime[Context]):
    t = Turn(frame)
    t.event("started", "承認依頼を開始", t.s["initiator"])
    if not stop_if_due(t, runtime.context):
        enter_review(t, runtime.context)
    return t.output()


def reviewer(branch):
    answer = interrupt(branch)
    if answer["decision"] == "__defer__":
        return {}
    if answer["decision"] not in ("__cancel__", "__timeout__", "__remind__") and answer["actor"] != branch["assignee"]:
        raise ValueError("Response addressed to a different reviewer")
    return {"responses": [answer]}


def record_vote(t, answer):
    actor, decision = answer["actor"], answer["decision"]
    vote = {"actor": actor, "decision": ACTIONS[decision], "comment": answer["comment"],
            "at": now(), "content_hash": t.p["content_hash"], "round": t.p["round"]}
    t.step["decisions"].append(vote)
    t.event("decision", ACTIONS[decision], actor)
    if decision == "reject":
        t.finish("rejected", "rejected", actor, reason=answer["comment"])
        return
    if decision == "request_changes":
        t.wait(changes=True)
        return
    people = t.step["assignees"]
    required = {"all": len(people), "any": 1, "majority": len(people) // 2 + 1}[t.step["quorum"]]
    votes = t.current_votes()
    if len(votes) < required:
        t.wait()
        return
    remaining = [p for p in people if p not in votes]
    if remaining:
        t.event("quorum_reached", "未応答の分岐を終了", assignees=remaining)
    last = t.s["current_step"] == len(t.s["steps"]) - 1
    t.complete_step()
    if not last and t.step["kind"] == "approval":
        t.wait()
        return
    t.s["approved_hash"] = t.p["content_hash"]
    t.p["last_approver"] = actor
    t.event("approved", "提示版の承認が成立", actor)
    if t.s["graph_id"] == "approval":
        t.finish("completed", "approved")


def aggregate(frame: Frame, runtime: Runtime[Context]):
    # One authenticated request per turn. Other branches release the barrier
    # without writing a vote. Remaining reviewers interrupt again at dispatch.
    answer, = frame["responses"]
    ctx, t = runtime.context, Turn(frame)
    decision = answer["decision"]
    if decision == "__remind__":
        if not stop_if_due(t, ctx):
            t.p["reminded"] = [t.p["round"], t.step["step_id"]]
            t.event("reminder", "手順の期限を超過", assignees=t.s["pending"]["assignees"])
        return {**t.output(), "responses": Overwrite([])}
    t.s.update(status="running", pending=None)
    t.event("resumed", decision, answer["actor"])
    if not stop_if_due(t, ctx, decision):
        meta = source(t, ctx)
        if meta and decision == "resubmit":
            t.new_round(meta, "修正後に再提出")
            enter_review(t, ctx, "修正後に再提出")
        elif meta:
            accepted = t.matches(meta) and answer["content_hash_seen"] == meta["content_hash"]
            t.event("review_hash", "一致" if accepted else "不一致", answer["actor"], matched=accepted,
                    seen=answer["content_hash_seen"], current_hash=meta["content_hash"],
                    current_revision=meta["revision"])
            if accepted:
                record_vote(t, answer)
            elif t.matches(meta):
                t.wait("提示した版を再確認してください。")
            else:
                t.new_round(meta, "承認対象に変更あり")
                enter_review(t, ctx, "承認対象に変更あり")
    return {**t.output(), "responses": Overwrite([])}


def verify(t, meta):
    matched = t.matches(meta) and t.s["approved_hash"] == meta["content_hash"]
    t.event("verify_hash", "一致" if matched else "不一致", matched=matched,
            approved_hash=t.s["approved_hash"], current_hash=meta["content_hash"],
            current_revision=meta["revision"])
    return matched


def restart(t, ctx, meta):
    t.new_round(meta, "承認後に変更あり")
    enter_review(t, ctx, "承認後に変更あり。新しい版を確認してください。")


def verify_approval(frame: Frame, runtime: Runtime[Context]):
    t, ctx = Turn(frame), runtime.context
    t.start_step()
    if not stop_if_due(t, ctx):
        meta = source(t, ctx)
        if meta and verify(t, meta):
            t.complete_step()
            t.start_step()
        elif meta:
            restart(t, ctx, meta)
    return t.output()


def open_core(frame: Frame, runtime: Runtime[Context]):
    # A separate durable node records the core's ULID before any request that
    # can publish a PDF. Replaying the identical start returns the same child.
    t, ctx = Turn(frame), runtime.context
    params = {"steps": [{"step_id": "publish", "assignees": [t.p["last_approver"]]}],
              "deadline": t.s["deadline"]}
    if t.p["rule_set"]:
        params["rule_set"] = t.p["rule_set"]
    try:
        child = ctx.owner.call("workflow_start", workflow="finalize", document_id=t.s["document_id"],
                               base_revision=t.p["revision"], params=params,
                               idempotency_key=f'{t.s["workflow_id"]}:prepare:{t.p["round"]}')
    except CoreError as exc:
        if exc.code == "revision_conflict":
            meta = source(t, ctx)
            if meta:
                verify(t, meta)
                restart(t, ctx, meta)
        elif exc.code in ("not_found", "validation_failed", "permission_denied"):
            t.fail(exc.code, str(exc))
        else:
            raise
    else:
        t.p["core_workflow_id"] = child["workflow_id"]
        t.event("core_workflow_started", "製品に確定を依頼", core_workflow_id=child["workflow_id"])
    return t.output()


def cancel_child(t, ctx, revision):
    args = {"workflow_id": t.p["core_workflow_id"], "base_revision": revision}
    try:
        ctx.owner.call("workflow_cancel", **args)
    except CoreError as exc:
        if exc.code != "confirmation_required":
            raise
        ctx.owner.call("workflow_cancel", **args, confirmation_token=exc.reply["confirmation_token"])


def close_core(frame: Frame, runtime: Runtime[Context]):
    t, ctx = Turn(frame), runtime.context
    intent = t.p.pop("close_child")
    child_id = t.p["core_workflow_id"]
    child = ctx.owner.call("workflow_get_status", workflow_id=child_id)
    if child["status"] in TERMINAL - {"cancelled"}:
        core_terminal(t, child)
        return t.output()
    if child["status"] != "cancelled":
        try:
            revision = ctx.owner.meta(document_id=t.s["document_id"])["revision"]
        except CoreError as exc:
            if exc.code not in ("not_found", "validation_failed"):
                raise
            revision = child["revision"]
        cancel_child(t, ctx, revision)
    t.event("core_workflow_cancelled", "確定依頼を取り消し", core_workflow_id=child_id)
    t.p["core_workflow_id"] = None
    outcome = intent["outcome"]
    if outcome == "review":
        if not stop_if_due(t, ctx):
            current = source(t, ctx)
            if current:
                restart(t, ctx, current)
    elif outcome == "failed":
        t.fail(intent["code"], intent["message"])
    else:
        t.finish(outcome, outcome, intent["actor"])
    return t.output()


def finalized(t, child):
    result = child["result"]
    if not t.matches(result) or result["content_hash"] != t.s["approved_hash"]:
        raise RuntimeError("Core finalized receipt disagrees with the approved checkpoint")
    t.event("core_receipt_verified", "製品の確定版と承認版が一致", matched=True,
            current_hash=result["content_hash"], current_revision=result["revision"])
    t.event("pdf_finalize", "確定 PDF を受領", confirmed_by=t.p["last_approver"],
            core_workflow_id=child["workflow_id"], finalized_id=result["finalized_id"],
            idempotency_key=t.s["workflow_id"] + ":" + t.step["step_id"],
            core_action_key=child["workflow_id"] + ":pdf_finalize", pdf_hash=result["pdf_hash"])
    t.complete_step()
    t.start_step()
    t.event("notify", "確定結果を記録", recipient=t.s["initiator"])
    t.complete_step()
    t.finish("completed", **result)


def core_terminal(t, child):
    if child["status"] == "completed":
        finalized(t, child)
    else:
        t.s["error"] = child["error"]
        t.finish(child["status"], child["result"]["outcome"], core_workflow_id=child["workflow_id"])


def publish_error(t, ctx, exc):
    child_id = t.p["core_workflow_id"]
    t.event("action_error", exc.code, core_workflow_id=child_id)
    child = ctx.owner.call("workflow_get_status", workflow_id=child_id)
    if child["status"] in TERMINAL:
        core_terminal(t, child)
    elif exc.code == "revision_conflict":
        current = source(t, ctx)
        if current:
            verify(t, current)
            close_then(t, "review")
    else:
        # An uncertain/failed publication keeps the same child and action key.
        # Recovery reads its receipt before making any further action request.
        t.s["error"] = {**exc.reply["error"], "retryable": True}


def await_retry(frame: Frame):
    interrupt({"kind": "retry_publication", "workflow_id": frame["state"]["workflow_id"]})
    return {}


def publish(frame: Frame, runtime: Runtime[Context]):
    t, ctx = Turn(frame), runtime.context
    t.s["error"] = None
    child_id = t.p["core_workflow_id"]
    child = ctx.owner.call("workflow_get_status", workflow_id=child_id)
    # The core may have committed before the sidecar crashed. Its immutable
    # receipt takes precedence even if the source changed or expired since.
    if child["status"] in TERMINAL:
        core_terminal(t, child)
        return t.output()
    meta = source(t, ctx)
    if meta is None or stop_if_due(t, ctx):
        return t.output()
    if not verify(t, meta):
        close_then(t, "review")
        return t.output()
    if ctx.caller.actor != t.p["last_approver"]:
        raise PermissionError("The final reviewer must authenticate to resume publication")
    try:
        receipt = ctx.caller.call("workflow_approve", workflow_id=child_id, step_id="publish",
                                  base_revision=meta["revision"], content_hash_seen=meta["content_hash"],
                                  idempotency_key=t.s["workflow_id"] + ":" + t.step["step_id"])
    except CoreError as exc:
        publish_error(t, ctx, exc)
    else:
        finalized(t, receipt)
    return t.output()


def dispatch(frame: Frame):
    s = frame["state"]
    if s["status"] in TERMINAL:
        return END
    if s["status"] == "waiting":
        return [Send("reviewer", {"assignee": actor, "pending": s["pending"]})
                for actor in s["pending"]["assignees"]]
    if s["payload"].get("close_child"):
        return "close_core"
    if s["error"] and s["error"]["retryable"]:
        return "await_retry"
    if s["steps"][s["current_step"]]["step_id"] == "verify_hash":
        return "verify_approval"
    return "publish" if s["payload"]["core_workflow_id"] else "open_core"


def compile_graph(saver):
    graph = StateGraph(Frame, context_schema=Context)
    for node in (begin, aggregate, verify_approval, open_core, publish, close_core):
        graph.add_node(node)
        graph.add_conditional_edges(node.__name__, dispatch)
    graph.add_node(reviewer)
    graph.add_node(await_retry)
    graph.add_edge("await_retry", "publish")
    graph.add_edge(START, "begin")
    graph.add_edge("reviewer", "aggregate")
    return graph.compile(checkpointer=saver)
