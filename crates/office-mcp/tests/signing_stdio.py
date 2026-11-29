"""End-to-end L1 consent against real finalized PDFs, separate users and SQLite."""
import base64
import concurrent.futures
from datetime import datetime, timedelta, timezone
import hashlib
import json
from pathlib import Path
import shutil
import sqlite3
import sys
import tempfile
import time

sys.dont_write_bytecode = True
from finalize_stdio import start as finalize
from stdio import client
from workflow_stdio import Harness, OWNER, A, B, C, ADMIN, OUTSIDER, AGENT, SERVICE, DB

VAULT = ".office-signing.sqlite3"


def sha(raw):
    return "sha256:" + hashlib.sha256(raw).hexdigest()


def finalized(h):
    wf = finalize(h)
    return h.vote(A, wf)["result"]


def request_for(pdf, actors=(A, B), **plan):
    return {"document_id": pdf["finalized_id"], "base_revision": pdf["revision"],
            "signers": [{"actor": a, "name": a.removeprefix("user:"), "email": a[5:] + "@example.test"}
                        for a in actors], **plan}


def args(e, **extra):
    return {"signing_id": e["signing_id"], "base_revision": e["revision"], **extra}


def status(h, e, actor=OWNER, **options):
    return h.call(actor, "signing_get_status", {"signing_id": e["signing_id"], **options})


def verify(h, e):
    return h.call(OWNER, "signing_verify", {"signing_id": e["signing_id"]})


def confirm(h, e, tool="signing_request", key="send", **fields):
    call = args(e, idempotency_key=key, **fields)
    preview = h.call(OWNER, tool, call, "confirmation_required")
    assert preview["expires_in"] in range(1, 601) and preview["diff"]
    return h.call(OWNER, tool, {**call, "confirmation_token": preview["confirmation_token"]})


def decide(h, e, who, response="agree", error=None, **fields):
    return h.call(who, "signing_sign", args(e, response=response, **fields), error)


def kinds(h, e):
    return [v["type"] for v in status(h, e)["audit_log"]]


def make(h, actors=(A, B), **plan):
    return h.call(OWNER, "signing_prepare", request_for(finalized(h), actors, **plan))


def sequential(h):
    pdf = finalized(h)
    data = (h.root / pdf["path"]).read_bytes()
    e = h.call(OWNER, "signing_prepare", request_for(pdf, fields=[{"page": 1, "rect": [0, 0, 40, 30]}], message="週報を確認"))
    assert e["status"] == "draft" and e["document_hash"] == sha(data) == pdf["pdf_hash"]
    pre = h.call(OWNER, "signing_request", args(e), "confirmation_required")
    assert pre["diff"]["sent_to"] == [A] and kinds(h, e) == ["created"]
    sent = confirm(h, e)
    assert sent["sent_to"] == [A] and [s["status"] for s in sent["signers"]] == ["notified", "pending"]
    offered = status(h, e, A, include_pdf=True)
    assert base64.b64decode(offered["pdf"]["data"]) == data
    decide(h, e, B, error="permission_denied")
    seen = decide(h, e, A, "viewed", document_hash_seen=e["document_hash"])
    assert seen["signers"][0]["status"] == "viewed" and kinds(h, e).count("viewed") == 1
    first = decide(h, e, A, name="山田", stamp_ref="stamp:alice", consent_version=offered["consent"]["version"])
    assert first["status"] == "partially_signed" and first["signers"][1]["status"] == "notified"
    done = decide(h, e, B)
    assert done["status"] == "completed" and done["result"]["final_hash"] == sha(data)
    assert done["result"]["completion_basis"] == "L1_evidence_chain" and not done["result"]["cryptographic_signature"]
    assert (h.root / done["result"]["signed_pdf_ref"]).read_bytes() == data
    reports = status(h, e, include_reports=True)["reports"]
    machine, human = (base64.b64decode(reports[k]["data"]) for k in ("json", "pdf"))
    assert human.startswith(b"%PDF-") and sha(human) == reports["pdf"]["hash"]
    events = status(h, e)["audit_log"]
    assert json.loads(machine)["events"] == events and sha(machine) == reports["json"]["hash"]
    assert events[0]["type"] == "created" and events[-1]["type"] == "completed"
    for i, event in enumerate(events):
        assert event["seq"] == i + 1 and event["prev_hash"] == (events[i - 1]["event_hash"] if i else "")
        body = {k: v for k, v in event.items() if k != "event_hash"}
        assert event["event_hash"] == sha(json.dumps(body, separators=(",", ":"), sort_keys=True, ensure_ascii=False).encode())
        assert event["document_hash"] == pdf["pdf_hash"] and all(event.get(k) for k in ("at", "actor", "auth_method"))
    assert all(token not in json.dumps(events) for token in h.tokens.values())
    with sqlite3.connect(h.root / VAULT) as db:
        audits=[json.loads(row[0]) for row in db.execute("SELECT entry FROM signing_audit ORDER BY seq")]
    send=next(row for row in audits if row["tool"]=="signing_request" and row["status"]=="applied")
    assert send["confirmed"] and send["confirmed_by"]==OWNER and send["document_id"]==pdf["document_id"]
    assert send["before_content_hash"]==send["after_content_hash"]==e["document_hash"]
    assert all(token not in json.dumps(audits) for token in h.tokens.values())
    assert pre["confirmation_token"] not in json.dumps(audits) and "週報を確認" not in json.dumps(audits,ensure_ascii=False)
    for v in [verify(h, e), h.call(OWNER, "signing_verify", {"finalized_id": pdf["finalized_id"]})]:
        assert v["valid"] and v["details"]["final_hash"] == sha(data)
        assert v["details"]["cryptographic_signature"] == v["details"]["timestamp"] == "not_applicable"
        assert all(s["level"] == "L1" and s["auth_method"] == "session_credential" for s in v["details"]["signers"])
    graph = h.status(e)
    assert graph["status"] == graph["signing_status"] == "completed" and graph["history"] == events
    print("sequential", e["signing_id"], "pdf", len(data), sha(data), "events", len(events),
          "chain", e["evidence"]["ref"], events[-1]["event_hash"], "reports", len(machine), len(human))


def source(h):
    original = h.call(OWNER, "file_read_meta", {"path": "team/" + h.doc.name})
    h.call(OWNER, "signing_prepare", request_for({"finalized_id": original["document_id"], "revision": 1}), "not_found")
    assert not (h.root / VAULT).exists()
    pdf = finalized(h)
    for plan in ({"level_default": "L2"}, {"level_default": "L3"}, {"signers": [{"actor": A, "level": "L2"}]}):
        v = h.call(OWNER, "signing_prepare", {**request_for(pdf), **plan}, "unsupported")
        assert v["error"]["details"]["supported_levels"] == ["L1"]
    h.call(A, "signing_prepare", request_for(pdf), "permission_denied")
    h.call(OWNER, "signing_prepare", request_for(pdf, (A, A)), "validation_failed")
    h.call(OWNER, "signing_prepare", {**request_for(pdf), "base_revision": 2}, "revision_conflict")
    doc = h.root / pdf["path"]
    doc.chmod(0o600)
    doc.write_bytes(b"unverified replacement")
    h.call(OWNER, "signing_prepare", request_for(pdf), "validation_failed")
    with sqlite3.connect(h.root / VAULT) as db:
        assert db.execute("SELECT count(*) FROM signing_envelopes").fetchone() == (0,)


def parallel(h):
    pdf = finalized(h)
    plan = request_for(pdf, (C, A, B), mode="parallel")
    start = {"workflow": "signing", "document_id": plan.pop("document_id"), "base_revision": plan.pop("base_revision"),
             "params": plan, "idempotency_key": "graph"}
    wf = h.call(OWNER, "workflow_start", start)
    assert wf == h.call(OWNER, "workflow_start", start)
    assert wf["signing_status"] == "draft" and wf["status"] == "waiting" and wf["pending"]["step_id"] == "signing_request"
    e = status(h, wf)
    assert e["workflow_id"] == wf["workflow_id"]
    assert [p["resume_tool"] for p in h.pending(OWNER)] == ["signing_request"]
    assert confirm(h, e)["sent_to"] == [C, A, B]
    assert [p["signing_id"] for p in h.pending(C)] == [e["signing_id"]]
    first = decide(h, e, A)
    assert first["status"] == "partially_signed" and [s["status"] for s in first["signers"]] == ["notified", "signed", "notified"]
    assert h.status(wf)["pending"]["assignees"] == [C, B] and h.pending(A) == []
    again = confirm(h, e, key="new-notification", resend=True)
    assert again["sent_to"] == [C, B] and kinds(h, e).count("resent") == 1
    decide(h, e, B)
    assert decide(h, e, C)["status"] == "completed" and h.pending(C) == []
    h.call(OWNER, "workflow_start", {**start, "workflow": "approval_to_signing"}, "unsupported")


def decline(h):
    e = make(h)
    confirm(h, e)
    decide(h, e, A)
    end = decide(h, e, B, "decline", reason="条項を再確認したい")
    assert end["status"] == "declined" and end["result"]["reason"] == "条項を再確認したい"
    assert [s["status"] for s in end["signers"]] == ["signed", "declined"]
    assert h.status(e)["status"] == "rejected" and status(h, e)["audit_log"][-1]["details"]["reason"] == end["result"]["reason"]
    assert kinds(h, e).count("signed") == 1 and verify(h, e)["valid"]
    decide(h, e, B, error="validation_failed")


def expiry(h):
    pdf = finalized(h)
    end = datetime.now(timezone.utc) + timedelta(seconds=4)
    e = h.call(OWNER, "signing_prepare", request_for(pdf, expires_at=end.isoformat()))
    confirm(h, e)
    time.sleep(max(0, (end - datetime.now(timezone.utc)).total_seconds()) + .05)
    with sqlite3.connect(h.root / VAULT) as db:
        snapshot = db.execute("SELECT state FROM signing_envelopes").fetchone()
        assert verify(h, e)["valid"]
        assert db.execute("SELECT state FROM signing_envelopes").fetchone() == snapshot
    decide(h, e, A, error="validation_failed")
    end = status(h, e)
    assert end["status"] == h.status(e)["status"] == "expired"
    assert all(s["status"] == "expired" for s in end["signers"]) and kinds(h, e).count("expired") == 1


def authority(h):
    e = make(h, (A, B, C), mode="parallel")
    for who in (A, OUTSIDER, ADMIN, AGENT, SERVICE):
        h.call(who, "signing_cancel", args(e, reason="別版で依頼"), "permission_denied")
    for who in (OWNER, OUTSIDER, ADMIN, AGENT, SERVICE):
        decide(h, e, who, error="permission_denied")
    h.call(A, "signing_sign", args(e, actor=B, response="agree"), "validation_failed")
    h.call(ADMIN, "signing_get_status", {"signing_id":e["signing_id"], "include_pdf":True}, "permission_denied")
    confirm(h, e)
    fields = args(e, reason="別版で依頼", idempotency_key="cancel")
    old = h.call(OWNER, "signing_cancel", fields, "confirmation_required")
    decide(h, e, C)
    h.call(OWNER, "signing_cancel", {**fields,"confirmation_token":old["confirmation_token"]}, "confirmation_mismatch")
    end = confirm(h, e, "signing_cancel", "cancel", reason="別版で依頼")
    assert end["status"] == "cancelled" and end["result"]["already_signed"] == [C]
    assert status(h, e)["audit_log"][-1]["details"]["already_signed"] == [C]
    assert verify(h,e)["valid"]


def tamper(h):
    e = make(h, (A,))
    confirm(h, e)
    decide(h, e, A)
    assert verify(h, e)["valid"]
    sid = e["signing_id"]
    with sqlite3.connect(h.root / VAULT) as db:
        rows = db.execute("SELECT seq,entry FROM signing_events WHERE signing_id=? ORDER BY seq", (sid,)).fetchall()
        signed_seq, raw = next((seq, raw) for seq, raw in rows if json.loads(raw)["type"]=="signed")
        bad = json.loads(raw)
        bad["details"]["after_hash"] = "sha256:bad"
        db.execute("UPDATE signing_events SET entry=? WHERE signing_id=? AND seq=?", (json.dumps(bad),sid,signed_seq))
        db.commit()
        verified = verify(h, e)
        assert not verified["valid"] and {"field":"after_hash","signer":A,"seq":signed_seq} in verified["details"]["issues"]
        db.execute("UPDATE signing_events SET entry=? WHERE signing_id=? AND seq=?", (raw,sid,signed_seq))
        db.execute("DELETE FROM signing_events WHERE signing_id=? AND seq=?", (sid, len(rows)))
        db.commit()
        assert not verify(h,e)["valid"]
        db.execute("INSERT INTO signing_events VALUES(?,?,?)", (sid,len(rows),rows[-1][1]))
        for i in (1,2):
            db.execute("UPDATE signing_events SET entry=? WHERE signing_id=? AND seq=?", (rows[2-i][1],sid,i))
        db.commit()
        assert not verify(h,e)["valid"]
        for seq, raw in rows[:2]:
            db.execute("UPDATE signing_events SET entry=? WHERE signing_id=? AND seq=?", (raw,sid,seq))
        db.commit()
    assert verify(h,e)["valid"]
    pdf = h.root / e["pdf_ref"]
    pdf.chmod(0o600)
    pdf.write_bytes(pdf.read_bytes()+b" external edit")
    invalid=verify(h,e)
    assert not invalid["valid"] and invalid["details"]["current_pdf_hash"]==sha(pdf.read_bytes())
    assert pdf.read_bytes().endswith(b" external edit")


def restart(h):
    e = make(h,(A,))
    a = args(e, idempotency_key="send-once")
    preview = h.call(OWNER, "signing_request", a, "confirmation_required")
    a["confirmation_token"] = preview["confirmation_token"]
    sent = h.call(OWNER, "signing_request", a)
    h.session(OWNER).interrupt()
    del h.clients[OWNER]
    assert h.call(OWNER, "signing_request", a) == sent and kinds(h,e).count("sent") == 1
    request = args(e, response="agree", idempotency_key="only-once")
    with client(h.binary,h.root,token=h.tokens[A]) as other:
        first = h.session(A)
        with concurrent.futures.ThreadPoolExecutor(2) as pool:
            results=list(pool.map(lambda c:c.call("signing_sign",request),[first,other]))
    assert results[0] == results[1]
    before=status(h,e)
    h.session(A).interrupt()
    del h.clients[A]
    assert h.call(A,"signing_sign",request) == results[0] and status(h,e) == before
    with sqlite3.connect(h.root / VAULT) as db:
        assert db.execute("SELECT count(*) FROM signing_signatures").fetchone()==(1,)
        assert db.execute("SELECT count(*) FROM signing_seals").fetchone()==(1,)
    assert kinds(h,e).count("signed")==kinds(h,e).count("completed")==1


def retention(h):
    e = make(h,(A,))
    confirm(h,e)
    decide(h,e,A)
    before=status(h,e,include_reports=True)
    h.doc.unlink()
    assert verify(h,e)["valid"] and status(h,e,include_reports=True)==before
    with tempfile.TemporaryDirectory() as outside:
        shutil.move(h.folder,str(Path(outside)/"detached"))
        assert not verify(h,e)["valid"]
        assert status(h,e,include_reports=True)==before


def checkpoint(h):
    e = make(h, (A,))
    confirm(h, e)
    decide(h, e, A)
    vault = h.root / VAULT
    pdf = h.root / e["pdf_ref"]
    for path in (h.folder / DB, vault, pdf):
        assert path.is_file()
    def fingerprint():
        return [(sha(path.read_bytes()), path.stat().st_mtime_ns) for path in (h.folder / DB, vault, pdf)]
    before = fingerprint()
    assert verify(h, e)["valid"] and fingerprint() == before
    with sqlite3.connect(vault) as db:
        state, = db.execute("SELECT state FROM signing_envelopes WHERE id=?", (e["signing_id"],)).fetchone()
        altered = json.loads(state)
        altered["signers"][0]["signature_id"] = "invalid-id"
        db.execute("UPDATE signing_envelopes SET state=? WHERE id=?", (json.dumps(altered), e["signing_id"]))
        db.commit()
    before = fingerprint()
    result = verify(h, e)
    assert not result["valid"] and fingerprint() == before
    assert {"field": "signers[0].signature_id", "signer": A, "seq": None} in result["details"]["issues"]
    h.call(OUTSIDER, "signing_verify", {"signing_id": e["signing_id"]}, "permission_denied")


def commit(h):
    e=make(h,(A,))
    confirm(h,e)
    with sqlite3.connect(h.root/VAULT) as db:
        db.execute("CREATE TRIGGER halt BEFORE INSERT ON signing_seals BEGIN SELECT RAISE(ABORT,'interrupted'); END")
    decide(h,e,A,error="validation_failed",idempotency_key="resume")
    assert kinds(h,e).count("signed")==0 and status(h,e)["status"]=="sent"
    with sqlite3.connect(h.root/VAULT) as db:
        assert db.execute("SELECT count(*) FROM signing_signatures").fetchone()==(0,)
        db.execute("DROP TRIGGER halt")
    assert decide(h,e,A,idempotency_key="resume")["status"]=="completed" and verify(h,e)["valid"]


def initialize(h):
    approval = h.start([{"assignees": [A]}])
    pdf = finalized(h)
    # Reproduce a stop after exclusive file creation but before SQLite committed its schema.
    vault = h.root / VAULT
    vault.touch(mode=0o600)
    before = vault.stat().st_mtime_ns
    assert h.status(approval)["status"] == "waiting"
    assert [p["workflow_id"] for p in h.pending(A)] == [approval["workflow_id"]]
    h.call(OWNER, "signing_verify", {"signing_id": approval["workflow_id"]}, "not_found")
    assert vault.read_bytes() == b"" and vault.stat().st_mtime_ns == before
    req = request_for(pdf, idempotency_key="first-prepare")
    with client(h.binary, h.root, token=h.tokens[OWNER]) as other:
        first = h.session(OWNER)
        with concurrent.futures.ThreadPoolExecutor(2) as pool:
            results = list(pool.map(lambda c: c.call("signing_prepare", req), [first, other]))
    assert results[0] == results[1] and kinds(h, results[0]) == ["created"]
    assert h.vote(A, approval)["status"] == "completed"


if __name__ == "__main__":
    case,binary=sys.argv[1:]
    with tempfile.TemporaryDirectory() as tmp:
        h=Harness(binary,Path(tmp))
        with h.stack:
            globals()[case](h)
