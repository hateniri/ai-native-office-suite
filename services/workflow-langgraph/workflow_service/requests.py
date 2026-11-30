"""Request bindings for service-owned starts, approval votes and cancellation."""

import json
import secrets
import time

from .mcp import CoreError
from .state import state_digest


def request_key(key, arguments):
    if key is None:
        return None
    if not isinstance(key, str) or not 1 <= len(key) <= 256:
        raise CoreError.error("validation_failed", "Specify a 1–256 character idempotency key")
    return {"key": state_digest(key), "fingerprint": state_digest(arguments)}


def same_request(first, request):
    if first != request:
        raise CoreError.error("validation_failed", "The idempotency key belongs to a different request")


def recorded(snapshot, actor, request):
    if request:
        for event in snapshot.values["journal"]:
            first = event.get("request")
            if first and event["actor"] == actor and first["key"] == request["key"]:
                same_request(first, request)
                return True
    return False


def confirm_cancel(db, state, actor, reason, request, token, source_version):
    # The service can own an approval before a product workflow exists. Bind
    # its preview to the exact durable checkpoint, actor and requested reason.
    binding = state_digest([state_digest(state), actor, reason, request, source_version])
    wf, at = state["workflow_id"], int(time.time())
    with db:
        db.execute("DELETE FROM cancel_previews WHERE expires<=?", (at,))
        if token is not None:
            if not isinstance(token, str) or not db.execute(
                "SELECT 1 FROM cancel_previews WHERE token_hash=? AND binding=? AND expires>?",
                (state_digest(token), binding, at)
            ).fetchone():
                raise CoreError.error("confirmation_mismatch", "取り消しの対象または期限が変わりました。")
            # A crash after consuming the user's confirmation must not let a
            # subsequent reviewer publish before the accepted cancel is applied.
            db.execute("INSERT INTO confirmed_cancels VALUES (?,?)",
                       (wf, json.dumps({"actor": actor, "reason": reason, "request": request})))
            return
        token = secrets.token_urlsafe(32)
        db.execute("INSERT INTO cancel_previews VALUES (?,?,?)", (state_digest(token), binding, at + 600))
    raise CoreError({"ok": False, "status": "confirmation_required", "workflow_id": wf,
                     "confirmation_token": token, "expires_in": 600,
                     "summary": "このワークフローを取り消します。",
                     "diff": {"before": state["status"], "after": "cancelled", "reason": reason},
                     "error": {"code": "confirmation_required", "message": "開始者の確認が必要です。",
                               "retryable": True, "details": {"stage": state["current_stage"]}}})
