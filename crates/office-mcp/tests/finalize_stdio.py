"""Exercise the approval-to-PDF boundary using the shipped stdio server and real storage."""

import concurrent.futures
import errno
import hashlib
import os
import json
from pathlib import Path
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time
import xml.etree.ElementTree as ET
from unittest.mock import patch

sys.dont_write_bytecode = True
from forms_stdio import generate_args, TEMPLATE
from stdio import client, FIXTURES, ROOT
from workflow_stdio import Harness, OWNER, A, B, C, ADMIN, OUTSIDER, AGENT, SERVICE, DB, DOC

PATH = "team/" + DOC
BUNDLED_ICC = ROOT / "crates/office-pdf/assets/sRGB-v4.icc"


def request(steps, path=PATH, revision=1, **extra):
    return {
        "workflow": "finalize",
        "path": path,
        "base_revision": revision,
        "params": {"steps": steps},
        **extra,
    }


def start(h, who=(A,), **extra):
    return h.call(OWNER, "workflow_start", request([{"assignees": list(who)}], **extra))


def archive_rows(h):
    with sqlite3.connect(h.folder / DB) as db:
        return db.execute(
            "SELECT finalized_id,action_key,pdf_hash,bytes,published FROM finalized_pdfs"
        ).fetchall()


def digest(raw):
    return "sha256:" + hashlib.sha256(raw).hexdigest()


def verify(h, wf):
    state = h.status(wf)
    result = state["result"]
    assert state["graph_id"] == "finalize" and state["status"] == "completed"
    assert result["outcome"] == "finalized" and state["pending"] is None
    (row,) = archive_rows(h)
    fid, key, pdf_hash, saved, published = row
    assert published == 1 and key == wf["workflow_id"] + ":pdf_finalize"
    assert fid == result["finalized_id"] and fid != wf["workflow_id"]
    path = h.root / result["path"]
    raw = path.read_bytes()
    assert path.stem == fid and raw.startswith(b"%PDF-") and raw == saved
    assert digest(raw) == pdf_hash == result["pdf_hash"]
    xmp = ET.fromstring(raw[raw.index(b"<x:xmpmeta") : raw.index(b"</x:xmpmeta>") + len(b"</x:xmpmeta>")])
    pdfa = "{http://www.aiim.org/pdfa/ns/id/}"

    def xmp_field(name):
        return next(
            (e.attrib[pdfa + name] for e in xmp.iter() if pdfa + name in e.attrib),
            xmp.findtext(".//" + pdfa + name),
        )

    assert xmp_field("part") == "2" and xmp_field("conformance") == "B"
    assert all(
        token in raw for token in [b"/OutputIntents", b"/DestOutputProfile", b"/FontFile", b"/ToUnicode"]
    )

    assert result["content_hash"] == state["approved_hash"]
    assert result["revision"] == state["payload"]["revision"]
    for value in [state["document_id"], fid, state["approved_hash"], "revision=" + str(result["revision"])]:
        assert value.encode() in raw
    actions = [
        e
        for e in state["history"]
        if e["type"] in ("validate", "approved", "verify_hash", "pdf_finalize", "notify", "completed")
    ]
    assert [e["type"] for e in actions][-4:] == [
        "verify_hash",
        "pdf_finalize",
        "notify",
        "completed",
    ]
    assert actions[0]["type"] == "validate"
    approval = next(e for e in reversed(actions) if e["type"] == "approved")
    assert approval["round"] == state["payload"]["round"] and approval["seq"] < actions[-4]["seq"]
    (audit,) = [e for e in h.audits(wf) if e["tool"] == "pdf_finalize" and e["status"] == "pdf_finalize"]
    assert audit["confirmed"] and audit["confirmation_method"] == "workflow_approval"
    assert audit["approved_hash"] == state["approved_hash"] and audit["pdf_hash"] == pdf_hash
    assert audit["actor"]["id"] == SERVICE and audit["confirmed_by"] == approval["actor"]
    return state, path


def happy(h):
    wf = start(h, (A, B))
    assert [s["kind"] for s in wf["steps"]] == ["check", "approval", "check", "action", "notify"]
    assert wf["steps"][0]["status"] == "completed" and wf["pending"]["assignees"] == [A]
    assert not archive_rows(h)
    done = h.vote(B, h.vote(A, wf))
    state, path = verify(h, wf)
    assert done["result"] == state["result"] and h.raw == h.doc.read_bytes()
    for step in state["steps"]:
        events = [e["type"] for e in state["history"] if e["step_id"] == step["step_id"]]
        assert events.count("step_started") == events.count("step_completed") == 1
        assert events.index("step_started") < events.index("step_completed")

    texts = json.loads(
        subprocess.check_output(["python3", ROOT / "crates/office-pdf/tests/read_pdf.py", path])
    )
    assert "次週の作業" in "".join("".join(texts).split())
    print(
        "finalized",
        wf["workflow_id"],
        done["result"]["finalized_id"],
        done["approved_hash"],
        done["result"]["pdf_hash"],
        path.stat().st_size,
        len(state["history"]),
    )


def mismatched_startup_icc(h):
    profile = h.root / "custom.icc"
    changed = bytearray(BUNDLED_ICC.read_bytes())
    changed[-1] ^= 1
    profile.write_bytes(changed)
    with subprocess.Popen(
        [h.binary, "--workspace", h.folder],
        env={**os.environ, "OFFICE_PDFA_SRGB_ICC": str(profile)},
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
    ) as proc:
        # Keep stdin open without sending initialize. A serving process would wait here.
        try:
            code = proc.wait(timeout=10)
        except subprocess.TimeoutExpired:
            proc.kill()
            raise
        stdout, stderr = proc.communicate()
    assert code == 1 and not stdout, (code, stdout, stderr)
    assert stderr == (f"OFFICE_PDFA_SRGB_ICC ({profile}): "
                      "保存用の色設定には同梱版の sRGB v4 ICC プロファイルを指定してください。\n"), stderr
    assert list(h.folder.iterdir()) == [h.doc]


def matching_startup_icc(h):
    profile = h.root / "copied.icc"
    shutil.copyfile(BUNDLED_ICC, profile)
    with patch.dict(os.environ, {"OFFICE_PDFA_SRGB_ICC": str(profile)}):
        happy(h)


def unset_startup_icc(h):
    with patch.dict(os.environ):
        os.environ.pop("OFFICE_PDFA_SRGB_ICC", None)
        happy(h)


def unapproved(h):
    args = request([{"assignees": [A, B, C], "mode": "parallel", "quorum": "majority"}])
    h.call(OWNER, "workflow_start", request([]), "validation_failed")
    wf = h.call(OWNER, "workflow_start", args)
    one = h.vote(A, wf)
    assert one["status"] == "waiting" and one["approved_hash"] is None and not archive_rows(h)
    h.call(
        OWNER,
        "workflow_start",
        {"workflow": "finalize", "path": PATH, "base_revision": 1, "workflow_id": wf["workflow_id"]},
        "validation_failed",
    )
    rejected = h.vote(C, one, "workflow_reject", reason="修正が必要")
    assert rejected["status"] == "rejected" and not archive_rows(h) and not list(h.root.rglob("*.pdf"))
    lost = start(h)
    h.doc.unlink()
    h.vote(A, lost, error="not_found")
    h.doc.write_bytes(h.raw)
    assert h.status(lost)["status"] == "failed" and not archive_rows(h)
    print(
        "empty steps denied, one of three below majority, rejection and missing original produced zero PDFs"
    )


def pause_action(h):
    # Abort the action transaction. The actual final human vote has already
    # committed in its own checkpoint, as it would before a worker restart.
    with sqlite3.connect(h.folder / DB) as db:
        db.execute(
            "CREATE TRIGGER pause_action BEFORE INSERT ON finalized_pdfs BEGIN SELECT RAISE(ABORT,'action offline'); END"
        )


def release(h, trigger):
    with sqlite3.connect(h.folder / DB) as db:
        db.execute("DROP TRIGGER " + trigger)


def changed(h):
    wf = start(h)
    pause_action(h)
    h.vote(A, wf, error="validation_failed", idempotency_key="last-vote")
    approved = h.status(wf)
    assert approved["status"] == "running" and approved["approved_hash"] == wf["content_hash"]
    assert approved["steps"][approved["current_step"]]["step_id"] == "verify_hash" and not archive_rows(h)
    current = h.edit()
    release(h, "pause_action")
    err = h.vote(A, wf, error="revision_conflict", idempotency_key="last-vote")
    assert err["error"]["details"]["current_content_hash"] == current["content_hash"]
    waiting = h.status(wf)
    assert (
        waiting["status"] == "waiting"
        and waiting["pending"]["revision"] == 2
        and waiting["approved_hash"] is None
    )
    assert "承認後に変更" in waiting["pending"]["diff_summary"] and "verify_hash_conflict" in h.events(wf)
    assert not archive_rows(h) and not list(h.root.rglob("*.pdf"))
    assert len(waiting["steps"][1]["decisions"]) == 1
    done = h.vote(A, waiting, idempotency_key="new-vote")
    verify(h, wf)
    assert done["approved_hash"] == current["content_hash"]
    h.vote(A, wf, error="revision_conflict", idempotency_key="last-vote")
    print(
        "post-approval edit rejected at verify_hash; round 1 PDF count 0, round 2 finalized",
        done["approved_hash"],
    )


def changed_after_render(h):
    wf = start(h)
    # glibc opens the TZ file lazily on its first local time conversion. SQLite's
    # 'localtime' modifier in the trigger calls that conversion. The reviewer
    # server must not use local time before the trigger fires, so glibc waits
    # for the zoneinfo header until we close the FIFO after the edit.
    # A missed FIFO rendezvous cannot silently pass. The test fails when the
    # 180-second watchdog expires or the vote finishes before a reader arrives.
    zone = h.root / "zoneinfo"
    with patch.dict(os.environ, {"TZ": str(zone)}):
        reviewer = h.session(A)
    os.mkfifo(zone)
    with sqlite3.connect(h.folder / DB) as db:
        db.execute("""CREATE TRIGGER wait_for_editor AFTER INSERT ON finalized_pdfs
            WHEN substr(NEW.bytes, 1, 5) = CAST('%PDF-' AS BLOB)
            BEGIN SELECT datetime(0, 'unixepoch', 'localtime'); END""")

    edited = h.root / "edited.tmp"
    changed_bytes = h.raw.replace("開発チーム週次報告".encode(), "外部編集後の週報".encode())
    assert changed_bytes != h.raw
    edited.write_bytes(changed_bytes)
    with concurrent.futures.ThreadPoolExecutor(1) as pool:
        vote = pool.submit(h.vote, A, wf, error="revision_conflict")
        try:
            deadline = time.monotonic() + 180
            while True:
                try:
                    writer = os.open(zone, os.O_WRONLY | os.O_NONBLOCK)
                    break
                except OSError as e:
                    if e.errno != errno.ENXIO:
                        raise
                    if vote.done():
                        vote.result()
                        raise AssertionError("approval ended before the rendered PDF reached the trigger")
                    if time.monotonic() >= deadline:
                        raise TimeoutError("no rendered PDF reached the trigger within 180s")
                    time.sleep(0.05)
            try:
                edited.replace(h.doc)
                os.write(writer, b"\0")  # The reader must still be waiting for its header.
            finally:
                os.close(writer)
            reply = vote.result(timeout=180)
        finally:
            if not vote.done():
                reviewer.interrupt()

    state = h.status(wf)
    pending = state["pending"]
    assert state["status"] == "waiting" and pending["revision"] == wf["revision"] + 1
    assert pending["content_hash"] == reply["error"]["details"]["current_content_hash"]
    assert pending["content_hash"] != wf["content_hash"]
    assert not archive_rows(h) and not list(h.root.rglob("*.pdf"))
    print("post-render edit:", reply["error"]["code"], "revision", pending["revision"], "DB=0 PDF=0")


def stop_clients(h):
    for c in h.clients.values():
        c.interrupt()
    h.stack.close()
    h.clients.clear()


def restart(h):
    wf = start(h, (A, B))
    second = h.vote(A, wf)
    before = h.status(wf)
    stop_clients(h)
    assert h.status(wf, B) == before
    with sqlite3.connect(h.folder / DB) as db:
        db.execute(
            "CREATE TRIGGER pause_publish BEFORE UPDATE OF published ON finalized_pdfs BEGIN SELECT RAISE(ABORT,'publish interrupted'); END"
        )
    h.vote(B, second, error="validation_failed", idempotency_key="publish-once")
    fid, key, pdf_hash, raw, published = archive_rows(h)[0]
    assert published == 0
    path = h.folder / (fid + ".pdf")
    assert digest(path.read_bytes()) == pdf_hash
    with sqlite3.connect(h.folder / DB) as db:
        history_before = [r[0] for r in db.execute("SELECT entry FROM workflow_events ORDER BY seq")]
    stop_clients(h)
    path.unlink()
    release(h, "pause_publish")
    state, path = verify(h, wf)
    assert path.read_bytes() == raw
    with sqlite3.connect(h.folder / DB) as db:
        assert [
            r[0] for r in db.execute("SELECT entry FROM workflow_events ORDER BY seq")
        ] == history_before
    assert h.vote(B, second, idempotency_key="publish-once")["result"] == state["result"]
    print(
        "restart waiting and after action commit; immutable PDF re-published from archive once",
        fid,
        len(history_before),
    )


def authority(h):
    wf = start(h)
    for actor in (AGENT, SERVICE, OUTSIDER, ADMIN):
        h.vote(actor, wf, error="permission_denied")
        h.vote(actor, wf, "workflow_reject", "permission_denied", reason="判断")
    h.call(
        AGENT,
        "workflow_approve",
        {"workflow_id": wf["workflow_id"], "base_revision": 1, "actor": A},
        "validation_failed",
    )
    assert h.status(wf)["status"] == "waiting" and not archive_rows(h)
    assert h.call(OWNER, "office_get_capabilities")["features"]["signing"] is True
    for graph in ("unknown_graph",):
        h.call(
            OWNER, "workflow_start", {"workflow": graph, "path": PATH, "base_revision": 1}, "unsupported"
        )
    print("agent, service, unassigned person and administrator denied; composite signing graph unsupported")


def replay(h):
    args = request(
        [{"assignees": [A, B, C], "mode": "parallel", "quorum": "any"}], idempotency_key="issue-once"
    )
    owner = h.session(OWNER)
    with client(h.binary, h.root, token=h.tokens[OWNER]) as second:
        with concurrent.futures.ThreadPoolExecutor(2) as pool:
            starts = list(pool.map(lambda c: c.call("workflow_start", args), (owner, second)))
    assert starts[0] == starts[1]
    wf = starts[0]
    h.session(B)
    vote = {
        "workflow_id": wf["workflow_id"],
        "base_revision": 1,
        "step_id": wf["pending"]["step_id"],
        "content_hash_seen": wf["content_hash"],
        "idempotency_key": "once",
    }
    with client(h.binary, h.root, token=h.tokens[B]) as second:
        with concurrent.futures.ThreadPoolExecutor(2) as pool:
            finishes = list(pool.map(lambda c: c.call("workflow_approve", vote), (h.session(B), second)))
    assert finishes[0] == finishes[1]
    verify(h, wf)
    assert h.call(OWNER, "workflow_start", args) == wf
    assert len(archive_rows(h)) == len(list(h.root.rglob("*.pdf"))) == 1
    print(
        "two concurrent starts, two final votes, one approval and one finalized ID",
        finishes[0]["result"]["finalized_id"],
    )


def krilla_invoice(h):
    os.environ["OFFICE_PDF_BACKEND"] = "krilla"
    name = "invoice.jsheet"
    args = request([{"assignees": [A]}], "team/" + name)
    shutil.copyfile(FIXTURES / name, h.folder / name)
    invalid = h.call(OWNER, "workflow_start", args, "validation_failed")
    assert invalid["error"]["details"]["issues"] and not list(h.folder.glob("*.pdf"))

    valid = "invoice-valid.jsheet"
    shutil.copyfile(FIXTURES / "forms" / valid, h.folder / valid)
    wf = h.call(OWNER, "workflow_start", request([{"assignees": [A]}], "team/" + valid))
    h.vote(A, wf)
    state, path = verify(h, wf)
    assert state["result"]["pages"] == 2 and b"NotoSansJP-Regular" in path.read_bytes()
    weekly = h.vote(A, start(h))
    assert weekly["result"]["pages"] == 1 and len(archive_rows(h)) == 2
    assert digest((h.root / weekly["result"]["path"]).read_bytes()) == weekly["result"]["pdf_hash"]
    # A document can pass structural validation and still lack a printable glyph.
    name = "missing-glyph.jmd"
    source = h.raw.decode().replace("開発チーム週次報告", "字形の検査🧪")
    (h.folder / name).write_text(source.replace(weekly["document_id"], "01J9Z3K7Q8M2N4P6R8T0V2X4Y9"))
    wf = h.call(OWNER, "workflow_start", request([{"assignees": [A]}], "team/" + name))
    err = h.vote(A, wf, error="pdf_generation_failed")
    assert "字形" in err["error"]["message"] and len(archive_rows(h)) == 2
    assert len(list(h.folder.glob("*.pdf"))) == 2


def forms(h):
    shutil.copy2(FIXTURES / "forms" / TEMPLATE, h.folder / TEMPLATE)
    invalid = h.call(
        OWNER, "workflow_start", request([{"assignees": [A]}], "team/" + TEMPLATE), "validation_failed"
    )
    issues = invalid["error"]["details"]["issues"]
    assert issues and not list(h.folder.glob("*.pdf"))
    generated = h.call(OWNER, "generate_from_template", generate_args("team/" + TEMPLATE))
    wf = h.call(OWNER, "workflow_start", request([{"assignees": [A]}], generated["path"]))
    assert wf["payload"]["rule_set"] == "invoice-jp"
    correction = h.vote(A, wf, "workflow_reject", decision="request_changes", reason="宛名を確認")
    assert correction["status"] == "waiting" and not archive_rows(h)
    resume = {
        "workflow": "finalize",
        "workflow_id": wf["workflow_id"],
        "document_id": wf["document_id"],
        "base_revision": 1,
    }
    h.call(OWNER, "workflow_start", {**resume, "workflow": "approval"}, "validation_failed")
    second = h.call(OWNER, "workflow_start", resume)
    assert second["payload"]["round"] == 2 and second["workflow_id"] == wf["workflow_id"]
    h.vote(A, second)
    state, path = verify(h, wf)
    assert state["result"]["document_id"] == generated["document_id"]
    print(
        "invalid invoice blocked before approval",
        len(issues),
        "issues; validated invoice resubmitted and finalized",
        path.name,
    )


def recover_action(h):
    wf = start(h)
    with sqlite3.connect(h.folder / DB) as db:
        db.execute("""CREATE TRIGGER stop_final_event AFTER INSERT ON workflow_events
            WHEN json_extract(NEW.entry,'$.type')='pdf_finalize'
            BEGIN SELECT RAISE(ABORT,'checkpoint interrupted'); END""")
    h.vote(A, wf, error="validation_failed", idempotency_key="recover-action")
    recorded = h.status(wf)
    assert recorded["status"] == "running" and recorded["approved_hash"] == wf["content_hash"]
    assert not archive_rows(h) and not list(h.root.rglob("*.pdf"))
    assert not any(e["tool"] == "pdf_finalize" for e in h.audits(wf))
    release(h, "stop_final_event")
    stop_clients(h)
    completed, path = verify(h, wf)
    assert h.vote(A, wf, idempotency_key="recover-action")["result"] == completed["result"]
    print(
        "restart resumed a durable final vote; failed final event left zero artifacts; recovered", path.name
    )


def original_lost_after_approval(h):
    wf = start(h)
    pause_action(h)
    h.vote(A, wf, error="validation_failed", idempotency_key="missing")
    assert h.status(wf)["approved_hash"] == wf["content_hash"]
    h.doc.unlink()
    release(h, "pause_action")
    h.vote(A, wf, error="not_found", idempotency_key="missing")
    h.doc.write_bytes(h.raw)
    assert h.status(wf)["status"] == "failed" and not archive_rows(h)
    print("missing original at verify_hash remained failed after restoration, zero PDFs")


def slides(h):
    name = "proposal.jslide"
    shutil.copy2(FIXTURES / name, h.folder / name)
    wf = h.call(OWNER, "workflow_start", request([{"assignees": [A]}], "team/" + name))
    h.vote(A, wf, idempotency_key="slide-final")
    state, path = verify(h, wf)
    raw = path.read_bytes()
    assert state["result"]["pages"] > 1
    path.unlink()
    path.write_bytes(b"another file")
    assert h.status(wf) == state
    h.vote(A, wf, error="validation_failed", idempotency_key="slide-final")
    assert path.read_bytes() == b"another file" and archive_rows(h)[0][3] == raw
    path.unlink()
    assert h.status(wf) == state and not path.exists()
    assert h.vote(A, wf, idempotency_key="slide-final")["result"] == state["result"]
    assert path.read_bytes() == raw
    print(
        "slides finalized", state["result"]["pages"], "pages; foreign file preserved and original restored"
    )


def session_with_icc(h, actor):
    profile = h.root / "profile.icc"
    shutil.copyfile(BUNDLED_ICC, profile)
    with patch.dict(os.environ, {"OFFICE_PDFA_SRGB_ICC": str(profile)}):
        h.session(actor)
    return profile


def structure(h):
    doc = json.loads((FIXTURES / "proposal.jslide").read_text())
    doc["slides"][1]["id"] = doc["slides"][0]["id"]
    bad = h.folder / "duplicate.jslide"
    bad.write_text(json.dumps(doc, ensure_ascii=False))
    args = request([{"assignees": [A]}], "team/" + bad.name)
    err = h.call(OWNER, "workflow_start", args, "validation_failed")
    assert any(
        i["code"] == "duplicate_id" and i["location"].startswith("/slides/1")
        for i in err["error"]["details"]["issues"]
    )
    assert not h.pending(A) and not list(h.folder.glob("*.pdf"))
    # A normalization warning may be present on a well-formed, author-attributed original.
    h.doc.write_bytes(
        h.raw.replace(
            b"language: ja-JP",
            "language: ja-JP\ncreated_by: author-test\ndescription_test: cafe\u0301".encode(),
        )
    )
    meta = h.call(OWNER, "file_read_meta", {"path": PATH})
    wf = h.call(OWNER, "workflow_start", request([{"assignees": [A]}], revision=meta["revision"]))
    h.vote(A, wf)
    st, path = verify(h, wf)
    raw = path.read_bytes()
    xmp = ET.fromstring(raw[raw.index(b"<x:xmpmeta") : raw.index(b"</x:xmpmeta>") + len(b"</x:xmpmeta>")])
    creator = xmp.find(".//{http://purl.org/dc/elements/1.1/}creator")
    assert creator is not None and "author-test" in list(creator.itertext())
    print(
        "duplicate slide ID rejected before approval, normalized source retained its PDF author",
        st["result"]["finalized_id"],
    )


def converter_retry(h):
    wf = start(h)
    profile = session_with_icc(h, A)
    profile.unlink()
    err = h.vote(A, wf, error="pdf_generation_failed", idempotency_key="repair")
    assert err["error"]["retryable"] and err["error"]["details"]["step_id"] == "pdf_finalize"
    retry = h.status(wf)
    assert retry["status"] == "running" and retry["approved_hash"] == wf["content_hash"]
    assert retry["error"]["retryable"] and retry["steps"][retry["current_step"]]["step_id"] == "verify_hash"
    failures = [e for e in h.audits(wf) if e["status"] == "pdf_finalize_failed"]
    assert len(failures) == 1 and failures[0]["confirmed_by"] == A and not archive_rows(h)
    assert failures[0]["code"] == "pdf_generation_failed" and failures[0]["retryable"]
    shutil.copyfile(BUNDLED_ICC, profile)
    h.vote(A, wf, idempotency_key="repair")
    st, path = verify(h, wf)
    assert st["error"] is None and h.events(wf).count("decision") == 1
    assert h.events(wf).count("verify_hash") == 2 and h.events(wf).count("pdf_finalize_failed") == 1
    print("recoverable renderer error recorded in status and audit; same vote produced one PDF", path.name)


def assert_icc_failure(h, wf, profile, label, reason):
    started = time.monotonic()
    with concurrent.futures.ThreadPoolExecutor(1) as pool:
        vote = pool.submit(h.vote, A, wf, error="pdf_generation_failed", idempotency_key="repair")
        try:
            reply = vote.result(timeout=60)
        except concurrent.futures.TimeoutError:
            h.clients[A].interrupt()
            raise AssertionError(f"{label}: no finalization response within 60s")
    elapsed = time.monotonic() - started
    error = reply["error"]
    assert error["message"] == f"sRGB ICC プロファイル {profile}: {reason}", error
    assert error["retryable"] and error["details"]["step_id"] == "pdf_finalize"
    assert not archive_rows(h) and not list(h.root.rglob("*.pdf"))
    print(f"{label}: {elapsed:.3f}s, {error['code']}, {reason} DB=0 PDF=0")


def repair_icc_and_retry(h, wf, profile):
    shutil.copyfile(BUNDLED_ICC, profile)
    h.vote(A, wf, idempotency_key="repair")
    state, path = verify(h, wf)
    assert state["error"] is None and h.events(wf).count("decision") == 1
    assert list(h.root.rglob("*.pdf")) == [path]
    print(f"same approval key: DB=1 PDF=1, {path.stat().st_size} bytes")


def fifo_at_finalize(h):
    wf = start(h)
    profile = session_with_icc(h, A)
    profile.unlink()
    os.mkfifo(profile)  # No writer is ever opened.
    assert_icc_failure(h, wf, profile, "FIFO", "通常の ICC ファイルを指定してください。")
    profile.unlink()
    repair_icc_and_retry(h, wf, profile)


def invalid_icc_at_finalize(h):
    wf = start(h)
    profile = session_with_icc(h, A)
    expected = BUNDLED_ICC.read_bytes()
    for label, content in [("same size", expected[:-1] + bytes([expected[-1] ^ 1])),
                           ("short", expected[:-1]), ("extra byte", expected + b"x")]:
        profile.write_bytes(content)
        assert_icc_failure(h, wf, profile, label,
                           "保存用の色設定には同梱版の sRGB v4 ICC プロファイルを指定してください。")
    profile.unlink()
    profile.mkdir()
    assert_icc_failure(h, wf, profile, "directory", "通常の ICC ファイルを指定してください。")
    profile.rmdir()
    repair_icc_and_retry(h, wf, profile)


CASES = {
    f.__name__: f
    for f in (
        happy,
        mismatched_startup_icc,
        matching_startup_icc,
        unset_startup_icc,
        unapproved,
        changed,
        changed_after_render,
        restart,
        authority,
        replay,
        forms,
        krilla_invoice,
        recover_action,
        original_lost_after_approval,
        slides,
        fifo_at_finalize,
        invalid_icc_at_finalize,
        structure,
        converter_retry,
    )
}
if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="office-finalize-") as folder:
        h = Harness(sys.argv[2], Path(folder))
        try:
            CASES[sys.argv[1]](h)
        finally:
            h.stack.close()
