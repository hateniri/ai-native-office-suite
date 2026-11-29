"""Drive the composite through authenticated stdio connections and its two real databases."""
import concurrent.futures
from datetime import datetime, timedelta, timezone
import os
from pathlib import Path
import sqlite3
import sys
import tempfile
import time
from unittest.mock import patch

sys.dont_write_bytecode = True
from finalize_stdio import PATH, archive_rows, pause_action, release, stop_clients
from signing_stdio import VAULT, args, confirm, decide, kinds, request_for, sha, status, verify
from stdio import client
from workflow_stdio import ADMIN, AGENT, A, B, C, DB, Harness, OUTSIDER, OWNER, SERVICE


def request(reviewers=(C,), signers=(A, B), nested=False, **options):
    plan = {"signers": [{"actor": actor} for actor in signers], **options}
    return {"workflow": "approval_to_signing", "path": PATH, "base_revision": 1,
            "params": {"steps": [{"assignees": list(reviewers)}],
                       **({"signing": plan} if nested else plan)}}


def start(h, **options):
    return h.call(OWNER, "workflow_start", request(**options))


def draft(h, **options):
    wf = start(h, **options)
    return h.vote(C, wf)


def envelope(h, parent):
    return status(h, parent["result"])


def count(h, table):
    dbpath = h.root / VAULT
    if not dbpath.exists():
        return 0
    with sqlite3.connect(dbpath) as db:
        return db.execute("SELECT count(*) FROM " + table).fetchone()[0]


def no_artifacts(h):
    assert not archive_rows(h) and not list(h.folder.glob("*.pdf"))
    assert count(h, "signing_envelopes") == 0


def pause_publication(h):
    with sqlite3.connect(h.folder / DB) as db:
        db.execute("""CREATE TRIGGER pause_publish BEFORE UPDATE OF published ON finalized_pdfs
                   BEGIN SELECT RAISE(ABORT,'publication interrupted'); END""")


def happy(h):
    cap = h.call(OWNER, "office_get_capabilities")
    listed = h.session(OWNER).request("tools/list", {})["tools"]
    assert len(listed) == len(cap["tools"]) == 34 and cap["signing_levels"] == ["L1"]
    assert "approval_to_signing" in cap["workflow_graphs"]
    wf = start(h, reviewers=(C, B), nested=True)
    assert wf["current_stage"] == "approval" and wf["result"] == {}
    first = h.vote(C, wf)
    no_artifacts(h)
    ready = h.vote(B, first)
    assert ready["current_stage"] == "signing" and ready["pending"]["resume_tool"] == "signing_request"
    assert [p["workflow_id"] for p in h.pending(OWNER)] == [wf["workflow_id"]]
    result = ready["result"]
    e = envelope(h, ready)
    assert result["signing_id"] == e["signing_id"] and e["workflow_id"] == wf["workflow_id"]
    assert result["finalized_id"] == e["finalized_id"]
    pdf = (h.root / result["path"]).read_bytes()
    assert result["approved_hash"] == e["approved_hash"] == wf["content_hash"] == result["content_hash"]
    assert result["approved_hash"].encode() in pdf and wf["document_id"].encode() in pdf
    assert result["revision"] == e["revision"] == 1 and e["document_id"] == wf["document_id"]
    assert e["document_hash"] == result["pdf_hash"] == sha(pdf)
    assert e["status"] == "draft" and kinds(h, e) == ["created"]
    assert confirm(h, e)["sent_to"] == [A]
    assert [p["workflow_id"] for p in h.pending(A)] == [wf["workflow_id"]]
    decide(h, e, B, error="permission_denied")
    decide(h, e, A, document_hash_seen=e["document_hash"])
    partial = h.status(wf, C)
    assert partial["signing_status"] == "partially_signed" and partial["pending"]["assignees"] == [B]
    assert h.status(wf, B) == partial
    signed = decide(h, e, B, document_hash_seen=e["document_hash"])
    done = h.status(wf)
    assert done["status"] == done["signing_status"] == signed["status"] == "completed"
    assert done["pending"] is None and done["result"]["outcome"] == "signed"
    assert done["result"]["final_hash"] == signed["result"]["final_hash"] == sha(pdf)
    assert all(done["result"][key] == result[key] for key in ("approved_hash", "finalized_id", "signing_id"))
    assert all(step["status"] == "completed" for step in done["steps"])
    assert done["result"]["evidence"] == signed["evidence"] and verify(h, e)["valid"]
    ev = h.events(wf)
    assert ev.index("approved") < ev.index("finalized") < ev.index("signing_prepared") < ev.index("completed")
    audit = next(a for a in h.audits(wf) if a["status"] == "pdf_finalize")
    assert audit["confirmed_by"] == B and audit["confirmation_method"] == "workflow_approval"
    print("happy", result["approved_hash"], result["finalized_id"], result["signing_id"],
          "pdf", len(pdf), sha(pdf), "signing events", signed["evidence"]["count"], "tools", len(listed))


def reject(h):
    wf = start(h)
    corrected = h.vote(C, wf, "workflow_reject", decision="request_changes", reason="金額を再確認")
    assert corrected["stopped"] == {"stage":"approval","code":"changes_requested","actor":C,"reason":"金額を再確認"}
    assert corrected["pending"]["kind"] == "changes_requested"
    no_artifacts(h)
    current = h.edit()
    again = h.call(OWNER, "workflow_start", {"workflow":"approval_to_signing","workflow_id":wf["workflow_id"],
                                              "path":PATH,"base_revision":current["revision"]})
    assert again["payload"]["round"] == 2 and "stopped" not in again
    end = h.vote(C, again, "workflow_reject", reason="条項に同意できない")
    assert end["status"] == "rejected" and end["result"]["reason"] == end["stopped"]["reason"] == "条項に同意できない"
    assert end["stopped"]["stage"] == "approval" and end["stopped"]["actor"] == C
    assert not {"approved", "finalized", "signing_prepared"}.intersection(h.events(wf))
    no_artifacts(h)


def changed(h):
    wf = start(h)
    pause_action(h)
    h.vote(C, wf, idempotency_key="vote", error="validation_failed")
    approved = h.status(wf)
    assert approved["current_stage"] == "finalize" and approved["result"] == {"approved_hash":wf["content_hash"]}
    edited = h.edit()
    release(h, "pause_action")
    h.vote(C, wf, idempotency_key="vote", error="revision_conflict")
    waiting = h.status(wf)
    assert waiting["current_stage"] == "approval" and waiting["status"] == "waiting"
    assert waiting["stopped"]["stage"] == "finalize" and waiting["stopped"]["code"] == "revision_conflict"
    assert waiting["pending"]["content_hash"] == edited["content_hash"] and waiting["payload"]["round"] == 2
    assert waiting["approved_hash"] is None and "approved_hash" not in waiting["result"]
    no_artifacts(h)
    new = h.vote(C, waiting, idempotency_key="new-vote")
    assert new["result"]["approved_hash"] == edited["content_hash"] == envelope(h, new)["approved_hash"]
    print("reapproval", wf["content_hash"], edited["content_hash"], "PDFs", len(archive_rows(h)))


def decline(h):
    p = draft(h)
    e = envelope(h, p)
    confirm(h, e)
    decide(h, e, A)
    decided = decide(h, e, B, "decline", reason="支払条項の再確認")
    end = h.status(p)
    assert decided["status"] == end["signing_status"] == "declined" and end["status"] == "rejected"
    assert end["stopped"] == {"stage":"signing","code":"declined","actor":B,"reason":"支払条項の再確認"}
    assert end["result"]["actor"] == B and end["pending"] is None
    assert end["result"]["evidence"] == decided["evidence"] and kinds(h, e)[-1] == "declined" and verify(h, e)["valid"]
    assert count(h, "signing_signatures") == 1 and count(h, "signing_seals") == 0


def expiry(h):
    # Set the parent deadline earlier than the signature plan. Both status tools
    # must close on the same instant regardless of which endpoint is read first.
    h.session(OWNER)
    h.session(C)
    h.session(A)
    end = datetime.now(timezone.utc) + timedelta(seconds=30)
    req = request(expires_at=(end + timedelta(hours=1)).isoformat())
    req["params"]["deadline"] = end.isoformat()
    wf = h.call(OWNER, "workflow_start", req)
    e = envelope(h, h.vote(C, wf))
    confirm(h, e)
    time.sleep(max(0, (end - datetime.now(timezone.utc)).total_seconds()) + .05)
    parent = h.status(wf)
    assert parent["status"] == parent["signing_status"] == "expired"
    assert parent["stopped"]["stage"] == "signing" and parent["stopped"]["code"] == "expired"
    decide(h, e, A, error="validation_failed")
    assert status(h, e)["status"] == "expired" and kinds(h, e).count("expired") == 1
    assert parent == h.status(wf) and not h.pending(A) and count(h, "signing_signatures") == 0


def cancel_as_owner(h, wf):
    req = {"workflow_id":wf["workflow_id"],"base_revision":wf["revision"],"idempotency_key":wf["workflow_id"]}
    for who in (ADMIN, OUTSIDER, AGENT, SERVICE, A, C):
        h.call(who, "workflow_cancel", req, "permission_denied")
    preview = h.call(OWNER, "workflow_cancel", req, "confirmation_required")
    assert h.status(wf)["status"] in ("waiting","running")
    req["confirmation_token"] = preview["confirmation_token"]
    cancelled = h.call(OWNER, "workflow_cancel", req)
    assert cancelled["status"] == "cancelled" and cancelled["pending"] is None
    assert cancelled["stopped"]["actor"] == OWNER and h.call(OWNER, "workflow_cancel", req) == cancelled
    return cancelled


def authority(h):
    wf = start(h)
    for who in (ADMIN, OUTSIDER, AGENT, SERVICE, A):
        h.vote(who, wf, error="permission_denied")
    assert cancel_as_owner(h, wf)["stopped"]["stage"] == "approval"
    no_artifacts(h)
    second = start(h)
    pause_action(h)
    h.vote(C, second, error="validation_failed")
    assert cancel_as_owner(h, second)["stopped"]["stage"] == "finalize"
    release(h, "pause_action")
    no_artifacts(h)
    p = draft(h)
    e = envelope(h, p)
    for who in (ADMIN, A, OUTSIDER, AGENT, SERVICE):
        h.call(who, "signing_request", args(e), "permission_denied")
    confirm(h, e)
    for who in (ADMIN, OWNER, OUTSIDER, AGENT, SERVICE, C):
        decide(h, e, who, error="permission_denied")
    decide(h, e, A)
    cancelled = cancel_as_owner(h, p)
    assert cancelled["stopped"]["stage"] == "signing" and cancelled["result"]["already_signed"] == [A]
    assert status(h,e)["status"] == "cancelled" and kinds(h,e).count("cancelled") == 1
    decide(h, e, B, error="validation_failed")

    p = draft(h)
    e = envelope(h, p)
    confirm(h, e, tool="signing_cancel", reason="別の契約で再依頼")
    end = h.status(p)
    assert end["status"] == "cancelled" and end["stopped"]["reason"] == "別の契約で再依頼"
    assert end["result"]["evidence"] == status(h,e)["evidence"]


def restart(h):
    req = {**request(), "idempotency_key":"start"}
    wf = h.call(OWNER, "workflow_start", req)
    pause_publication(h)
    h.vote(C, wf, idempotency_key="vote", error="validation_failed")
    pdf_only = h.status(wf)["result"]
    assert pdf_only["approved_hash"] == wf["content_hash"] and pdf_only["finalized_id"] and "signing_id" not in pdf_only
    assert count(h, "signing_envelopes") == 0
    stop_clients(h)
    release(h, "pause_publish")
    p = h.status(wf)
    assert p["result"]["finalized_id"] == pdf_only["finalized_id"] and p["signing_status"] == "draft"
    assert wf == h.call(OWNER, "workflow_start", req)
    assert h.vote(C, wf, idempotency_key="vote")["result"] == p["result"]
    e = envelope(h, p)
    send = args(e, idempotency_key="send")
    send["confirmation_token"] = h.call(OWNER, "signing_request", send, "confirmation_required")["confirmation_token"]
    sent = h.call(OWNER, "signing_request", send)
    alice = decide(h, e, A, idempotency_key="agree")
    stop_clients(h)
    assert h.status(wf)["signing_status"] == "partially_signed"
    assert h.call(OWNER, "signing_request", send) == sent and decide(h, e, A, idempotency_key="agree") == alice
    vote = args(e, response="agree", idempotency_key="agree")
    with client(h.binary,h.root,token=h.tokens[B]) as other:
        sessions = [h.session(B), other]
        with concurrent.futures.ThreadPoolExecutor(2) as pool:
            replies = list(pool.map(lambda c: c.call("signing_sign",vote), sessions))
    assert replies[0] == replies[1]
    end = h.status(wf)
    evidence = status(h, e)
    stop_clients(h)
    assert h.status(wf) == end and status(h,e) == evidence
    assert h.vote(C,wf,idempotency_key="vote")["result"] == end["result"]
    assert h.call(B,"signing_sign",vote) == replies[0] and h.status(wf) == end
    history = h.events(wf)
    assert all(history.count(t) == 1 for t in ("decision","pdf_finalize","signing_prepared","completed"))
    events = kinds(h,e)
    assert events.count("created") == events.count("sent") == events.count("completed") == 1
    assert len(archive_rows(h)) == count(h,"signing_envelopes") == count(h,"signing_seals") == 1
    assert events.count("signed") == count(h,"signing_signatures") == 2 and verify(h,e)["valid"]
    print("restart: one PDF, one envelope, two signatures, one seal,", len(events), "evidence events")


def prerequisites(h):
    for level in ("L2", "L3"):
        for plan in (request(level_default=level), request(signers=(A,))):
            if "level_default" not in plan["params"]:
                plan["params"]["signers"][0]["level"] = level
            err = h.call(OWNER, "workflow_start", plan, "unsupported")
            assert err["error"]["details"]["supported_levels"] == ["L1"]
    h.call(OWNER, "workflow_start", request(signers=(A,A)), "validation_failed")
    wf = start(h)
    for wrong in (wf["document_id"], wf["workflow_id"]):
        h.call(OWNER, "signing_prepare", request_for({"finalized_id":wrong,"revision":1}), "not_found")
        h.call(OWNER,"signing_request",{"signing_id":wrong,"base_revision":1},"not_found")
    h.call(OWNER, "workflow_start", request(finalized_id=wf["document_id"]), "validation_failed")
    h.call(OWNER, "workflow_start", {**request(), "params":{"steps":[{"assignees":[C]}]}}, "validation_failed")
    assert h.status(wf)["result"] == {}
    no_artifacts(h)

    # Page-dependent validation first becomes possible on the published PDF.
    bad = start(h, fields=[{"page":999,"rect":[0,0,12,12]}])
    err = h.vote(C, bad, error="validation_failed", idempotency_key="field")
    end = h.status(bad)
    assert end["status"] == "failed" and end["stopped"]["stage"] == "signing"
    assert end["result"]["finalized_id"] and "signing_id" not in end["result"]
    assert end["error"] == err["error"] and not err["error"]["retryable"]
    assert h.vote(C, bad, error="validation_failed", idempotency_key="field") == err
    assert count(h,"signing_envelopes") == 0


def handoff_conflict(h):
    wf = start(h)
    pause_publication(h)
    h.vote(C, wf, idempotency_key="vote", error="validation_failed")
    pdf = h.status(wf)["result"]
    h.call(OWNER, "signing_prepare", request_for(pdf), "validation_failed")
    edited = h.edit()
    release(h, "pause_publish")
    h.vote(C, wf, idempotency_key="vote", error="revision_conflict")
    end = h.status(wf)
    assert end["status"] == "failed" and end["stopped"]["code"] == "revision_conflict"
    assert end["stopped"]["reason"]["details"]["current_content_hash"] == edited["content_hash"]
    assert end["result"]["finalized_id"] == pdf["finalized_id"] and "signing_id" not in end["result"]
    stop_clients(h)
    assert h.status(wf) == end and count(h,"signing_envelopes") == 0


def renderer(h):
    wf = start(h)
    with patch.dict(os.environ, {"OFFICE_PDFA_SRGB_ICC":str(h.root / "missing.icc")}):
        h.session(C)
    h.vote(C, wf, idempotency_key="vote", error="pdf_generation_failed")
    st = h.status(wf)
    assert st["stopped"]["stage"] == "finalize" and st["stopped"]["code"] == "pdf_generation_failed"
    assert st["error"]["retryable"] and st["result"] == {"approved_hash":wf["content_hash"]}
    no_artifacts(h)
    stop_clients(h)
    done = h.status(wf)
    assert done["signing_status"] == "draft" and "stopped" not in done
    assert len(archive_rows(h)) == count(h,"signing_envelopes") == 1 and h.events(wf).count("decision") == 1


def atomic(h):
    p = draft(h, signers=(A,))
    e = envelope(h, p)
    confirm(h, e)
    before, evidence = h.status(p), status(h,e)
    with sqlite3.connect(h.folder / DB) as db:
        db.execute("""CREATE TRIGGER stop_parent BEFORE UPDATE ON workflow_checkpoints
                      WHEN json_extract(NEW.state,'$.status')='completed'
                      BEGIN SELECT RAISE(ABORT,'parent unavailable'); END""")
    decide(h, e, A, idempotency_key="once", error="validation_failed")
    assert h.status(p) == before and status(h,e) == evidence
    assert count(h,"signing_signatures") == count(h,"signing_seals") == 0
    release(h, "stop_parent")
    signed = decide(h, e, A, idempotency_key="once")
    assert signed["status"] == h.status(p)["status"] == "completed"
    assert count(h,"signing_seals") == kinds(h,e).count("signed") == 1 and verify(h,e)["valid"]


CASES = {f.__name__: f for f in (happy, reject, changed, decline, expiry, authority, restart,
                                  prerequisites, handoff_conflict, renderer, atomic)}
if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="office-composite-") as folder:
        h = Harness(sys.argv[2], Path(folder))
        try:
            CASES[sys.argv[1]](h)
        finally:
            h.stack.close()
