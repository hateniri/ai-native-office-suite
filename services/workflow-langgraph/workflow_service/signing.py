"""Bind the service checkpoint to the product's PDF and L1 envelope over MCP."""

from jsonschema import Draft202012Validator
from langgraph.types import interrupt

from .mcp import CoreError
from .state import TERMINAL, Turn, deadline


def validate_plan(office, plan, steps):
    # Validate the shape against the actual connected product. The product owns
    # semantic checks such as signer order and whether a field fits the PDF.
    schema = next(t["inputSchema"] for t in office.request("tools/list", {})["tools"]
                  if t["name"] == "workflow_start")
    args = {"workflow": "approval_to_signing", "path": "source", "base_revision": 1,
            "params": {"steps": steps, "signing": plan}}
    error = next(Draft202012Validator(schema).iter_errors(args), None)
    if error:
        raise CoreError.error("validation_failed", "Invalid approval steps or signing plan",
                              location="/params")
    levels = [plan.get("level_default", "L1"), *(s.get("level", "L1") for s in plan["signers"])]
    for level in levels:
        if level != "L1":
            raise CoreError.error("unsupported", "このサービスで利用できる署名水準は L1 です。",
                                  requested_level=level, supported_levels=["L1"])
    deadline(plan.get("expires_at"))


def child_status(state, office):
    return office.call("workflow_get_status", workflow_id=state["payload"]["core_workflow_id"])


def sync_signing(frame, runtime):
    t = Turn(frame)
    owner = runtime.context.owner
    receipt = t.s["result"]
    target_fields = ("document_id", "revision", "approved_hash", "finalized_id")
    target = tuple(receipt[field] for field in target_fields) + (receipt["pdf_hash"],)
    # A direct MCP client can sign between the two reads. Only combine views
    # that describe the same committed evidence head.
    for _ in range(3):
        child = child_status(t.s, owner)
        product = child["result"]
        envelope = owner.call("signing_get_status", signing_id=product["signing_id"])
        product_target = tuple(product[field] for field in target_fields) + (product["pdf_hash"],)
        envelope_target = tuple(envelope[field] for field in target_fields) + (envelope["document_hash"],)
        if (child["graph_id"] != t.s["graph_id"] or child["workflow_id"] != t.p["core_workflow_id"]
                or envelope["workflow_id"] != child["workflow_id"]
                or envelope["signing_id"] != product["signing_id"]
                or ("signing_id" in receipt and receipt["signing_id"] != envelope["signing_id"])
                or envelope["created_by"] != t.s["initiator"]
                or not t.matches(product) or not t.matches(receipt)
                or receipt["approved_hash"] != t.s["approved_hash"]
                or product_target != target or envelope_target != target):
            raise RuntimeError("Signing target disagrees with the approved PDF receipt")
        if child["signing_status"] == envelope["status"] and product["evidence"] == envelope["evidence"]:
            break
    else:
        raise RuntimeError("Signing progress changed during the read. Retry the same workflow")

    first = "signing_id" not in receipt
    if first:
        t.start_step()
    receipt.update(signing_id=envelope["signing_id"], evidence=envelope["evidence"])
    t.s.update(current_stage="signing", signing_status=envelope["status"], error=None)
    t.p["signing_participants"] = [s["actor"] for s in envelope["signers"]]
    t.s.pop("stopped", None)
    last = envelope["audit_log"][-1]
    t.event("signing_prepared" if first else "signing_progress", envelope["status"], last["actor"],
            signing_id=envelope["signing_id"], evidence=envelope["evidence"])
    if child["status"] in TERMINAL:
        if child["status"] == "completed":
            valid = owner.call("signing_verify", signing_id=envelope["signing_id"])
            if not valid["valid"] or valid["details"]["final_hash"] != receipt["pdf_hash"]:
                t.fail("validation_failed", "確定 PDF と署名証跡の検証に失敗しました。")
                return t.output()
            t.complete_step()
        receipt.update(envelope["result"])
        t.finish(child["status"], envelope["result"]["outcome"], last["actor"], stopped=child.get("stopped"))
    else:
        t.s["status"] = t.step["status"] = "waiting"
        t.s["pending"] = {**child["pending"], "round": t.p["round"]}
    return t.output()


def await_signing(frame):
    # Credentials and confirmation tokens never pass through the checkpointer.
    # A wake-up only asks the product for its authoritative state.
    interrupt({"kind": "signing", "pending": frame["state"]["pending"]})
    return {}
