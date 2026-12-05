from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
from datetime import UTC, datetime, timedelta
from hashlib import sha256
import base64
import json
from pathlib import Path
import sqlite3
import sys
import time
import urllib.error
from unittest.mock import patch

from process_support import PROCESS_EXIT_TIMEOUT, ProcessHarness, line_from
from support import A, ADMIN, B, C, Case, DOC, GOLD, MCP, OTHER, OWNER
from workflow_service.mcp import CoreError, content_hash
from workflow_service.state import COMPOSITE, SERVICE


class CompositeTests(ProcessHarness, Case):
    def composite(self, *reviewers, signers=(B, C), **options):
        return self.start(*reviewers, graph=COMPOSITE, signing=options.pop(
            "signing", {"signers": [{"actor": actor} for actor in signers]}), **options)

    def draft(self, **options):
        return self.vote(A, self.composite(**options), idempotency_key="last-vote")

    def envelope(self, s, **options):
        return self.client(OWNER).call("signing_get_status", signing_id=s["result"]["signing_id"], **options)

    def response(self, s, decision, key, **options):
        p = s["pending"]
        return {"step_id": p["step_id"], "round": p["round"], "content_hash_seen": p["content_hash"],
                "decision": decision, "idempotency_key": key, **options}

    def send(self, s):
        wf = s["workflow_id"]
        args = self.response(s, "send", "send")
        with self.assertRaises(CoreError) as preview:
            self.svc.respond(self.client(OWNER), wf, **args)
        self.assertEqual(preview.exception.code, "confirmation_required")
        self.assertEqual(self.envelope(s)["status"], "draft")
        args["confirmation_token"] = preview.exception.reply["confirmation_token"]
        return self.svc.respond(self.client(OWNER), wf, **args)

    def counts(self):
        # Only the tests inspect product storage, independently of service receipts.
        vault = self.root / ".office-signing.sqlite3"
        if not vault.exists():
            return (len(self.pdfs()), 0, 0, 0, 0)
        with closing(sqlite3.connect(vault)) as db:
            tables = ("signing_envelopes", "signing_signatures", "signing_seals", "signing_events")
            return (len(self.pdfs()), *(db.execute("SELECT count(*) FROM " + t).fetchone()[0] for t in tables))

    def paused(self, s, phase, actor=A, response=None):
        self.svc.close()
        env = {"TEST_OWNER": self.tokens[OWNER], "TEST_REVIEWER": self.tokens[actor]}
        if response:
            env["TEST_RESPONSE"] = json.dumps(response)
        worker = self.process([sys.executable, Path(__file__).with_name("crash_worker.py"), MCP,
                               self.root, self.directory, s["workflow_id"], phase], env)
        mark = json.loads(line_from(worker))
        self.assertEqual(mark["barrier"], phase)
        return worker, mark["receipt"]

    def test_three_receipts_and_two_l1_signers(self):
        s = self.composite(steps=[{"assignees": [A, C, OWNER], "mode": "parallel", "quorum": "majority"}], signing={
            "mode": "parallel", "signers": [{"actor": B}, {"actor": C}]})
        wf = s["workflow_id"]
        self.assertEqual((s["current_stage"], s["result"]), ("approval", {}))
        one = self.vote(C, s, idempotency_key="vote-c")
        self.assertEqual(self.counts(), (0, 0, 0, 0, 0))
        draft = self.vote(A, one, idempotency_key="vote-a")
        self.assertEqual((draft["current_stage"], draft["signing_status"]), ("signing", "draft"))
        self.assertEqual(self.svc.status(self.client(B), wf), draft)
        snapshots = [snap.values["state"] for snap in self.svc.graph.get_state_history(self.svc.config(wf))
                     if "state" in snap.values]
        keys = ("approved_hash", "finalized_id", "signing_id")
        sizes = [sum(k in checkpoint["result"] for k in keys) for checkpoint in reversed(snapshots)]
        self.assertEqual(sorted(set(sizes)), [0, 1, 2, 3])
        self.assertEqual(sizes, sorted(sizes))
        sent = self.send(draft)
        self.assertCountEqual(sent["pending"]["assignees"], [B, C])
        accepted = self.vote(C, sent, "agree", idempotency_key="agree-c")
        self.assertEqual((accepted["signing_status"], accepted["pending"]["assignees"]), ("partially_signed", [B]))
        # Changes to the working original after handoff do not alter the signed PDF.
        self.edit()
        done = self.vote(B, accepted, "agree", idempotency_key="agree-b")
        e = self.envelope(done, include_pdf=True, include_reports=True)
        pdf = base64.b64decode(e["pdf"]["data"])
        self.assertEqual(done["result"]["approved_hash"], "sha256:" + GOLD[DOC])
        for key in ("document_id", "approved_hash", "finalized_id"):
            self.assertIn(done["result"][key].encode(), pdf)
        self.assertEqual((done["status"], done["result"]["outcome"], done["pending"]), ("completed", "signed", None))
        self.assertEqual(done["result"]["final_hash"], content_hash(pdf))
        self.assertEqual((e["document_hash"], e["result"]["final_hash"]), (content_hash(pdf),) * 2)
        self.assertEqual(done["result"]["evidence"], e["evidence"])
        self.assertEqual(done["result"]["signing_id"], e["signing_id"])
        self.assertEqual(len(e["reports"]), 2)
        self.assertEqual(self.counts(), (1, 1, 2, 1, 13))
        history = self.history(done)
        for event in ("approved", "pdf_finalize", "signing_prepared", "completed"):
            self.assertEqual(sum(row["type"] == event for row in history), 1)
        print("composite", wf, *(done["result"][k] for k in keys), len(pdf), content_hash(pdf),
              "stages", sorted(set(sizes)), "artifacts", self.counts())

    def test_reject_changes_and_resubmit(self):
        s = self.composite()
        req = self.response(s, "request_changes", "correction", comment="契約期限を明記")
        corrected = self.svc.respond(self.client(A), s["workflow_id"], **req)
        self.assertEqual(corrected["stopped"], {"stage": "approval", "code": "changes_requested",
                                               "actor": A, "reason": "契約期限を明記"})
        self.assertEqual(self.svc.respond(self.client(A), s["workflow_id"], **req), corrected)
        self.assertEqual(self.counts(), (0, 0, 0, 0, 0))
        self.edit()
        again = self.vote(OWNER, corrected, "resubmit", idempotency_key="resubmit")
        self.assertNotIn("stopped", again)
        rejected = self.vote(A, again, "reject", comment="金額を否認", idempotency_key="reject")
        self.assertEqual((rejected["payload"]["round"], rejected["status"]), (2, "rejected"))
        self.assertEqual(rejected["stopped"], {"stage": "approval", "code": "rejected", "actor": A, "reason": "金額を否認"})
        self.assertIsNone(rejected["payload"]["core_workflow_id"])
        self.assertEqual(self.counts(), (0, 0, 0, 0, 0))

    def test_edit_after_approval_reopens_review(self):
        s = self.composite()
        worker, _ = self.paused(s, "before_verify")
        self.stop(worker)
        self.open_service()
        approved = self.svc.status(self.client(OWNER), s["workflow_id"])
        self.assertEqual(approved["result"], {"approved_hash": "sha256:" + GOLD[DOC]})
        new = self.edit()
        waiting = self.svc.recover(self.client(A), s["workflow_id"])
        self.assertEqual((waiting["current_stage"], waiting["result"], waiting["approved_hash"]), ("approval", {}, None))
        self.assertEqual(waiting["stopped"]["stage"], "finalize")
        self.assertEqual(waiting["stopped"]["code"], "revision_conflict")
        self.assertEqual(self.counts(), (0, 0, 0, 0, 0))
        draft = self.vote(A, waiting, idempotency_key="new-vote")
        self.assertEqual(draft["result"]["approved_hash"], new["content_hash"])
        self.assertEqual(self.envelope(draft)["revision"], new["revision"])
        print("reapproved", approved["approved_hash"], new["content_hash"], self.counts())

    def test_edit_after_pdf_before_envelope_keeps_only_pdf(self):
        s = self.composite()
        worker, _ = self.paused(s, "before_core_vote")
        with closing(sqlite3.connect(self.root / ".office-state.sqlite3")) as db, db:
            db.execute("""CREATE TRIGGER pause_publish BEFORE UPDATE OF published ON finalized_pdfs
                          BEGIN SELECT RAISE(ABORT,'publication barrier'); END""")
        worker.stdin.write("continue\n")
        worker.stdin.flush()
        pdf_only = json.loads(line_from(worker))
        self.assertEqual(worker.wait(timeout=PROCESS_EXIT_TIMEOUT), 0)
        self.assertIn("finalized_id", pdf_only["result"])
        self.assertNotIn("signing_id", pdf_only["result"])
        self.assertTrue(pdf_only["error"]["retryable"])
        self.assertEqual(self.counts(), (1, 0, 0, 0, 0))
        self.edit()
        restored = self.edit(2, "開発チーム週次報告")
        self.assertEqual((restored["revision"], restored["content_hash"]), (3, pdf_only["result"]["approved_hash"]))
        with closing(sqlite3.connect(self.root / ".office-state.sqlite3")) as db, db:
            db.execute("DROP TRIGGER pause_publish")
        self.open_service()
        end = self.svc.recover(self.client(A), s["workflow_id"])
        self.assertEqual((end["status"], end["stopped"]["code"]), ("failed", "revision_conflict"))
        self.assertEqual(end["result"]["finalized_id"], pdf_only["result"]["finalized_id"])
        self.assertEqual(end["error"]["details"]["current_content_hash"], restored["content_hash"])
        self.assertEqual(self.counts(), (1, 0, 0, 0, 0))
        self.assertEqual([e["type"] for e in self.history(end)].count("pdf_finalize"), 1)
        print("post-PDF revision", restored["revision"], end["result"]["finalized_id"],
              end["stopped"]["stage"], self.counts())

    def test_external_decline_and_evidence_reach_parent(self):
        s = self.send(self.draft())
        partial = self.vote(B, s, "agree")
        result = partial["result"]
        self.client(C).call("signing_sign", signing_id=result["signing_id"], base_revision=result["revision"],
                            response="decline", reason="支払条件の再確認", idempotency_key="outside")
        end = self.svc.status(self.client(A), s["workflow_id"])
        self.assertEqual((end["status"], end["signing_status"], end["result"]["actor"]), ("rejected", "declined", C))
        self.assertEqual(end["stopped"], {"stage": "signing", "code": "declined", "actor": C, "reason": "支払条件の再確認"})
        self.assertEqual(end["result"]["evidence"], self.envelope(s)["evidence"])
        self.assertEqual(self.counts()[:4], (1, 1, 1, 0))
        history = self.history(end)
        self.assertEqual(self.svc.recover(self.client(OWNER), s["workflow_id"]), end)
        self.assertEqual(self.history(end), history)

    def test_signing_deadline_and_late_agreement(self):
        self.open_service()
        for who in (A, B):
            self.client(who)
        # The real envelope expires at the time supplied when the workflow starts.
        # Allow time for approval, PDF creation and the confirmed send.
        expiry = datetime.now(UTC) + timedelta(minutes=2)
        s = self.composite(deadline=(expiry + timedelta(hours=1)).isoformat(),
                           signing={"signers": [{"actor": B}], "expires_at": expiry.isoformat()})
        sent = self.send(self.vote(A, s))
        self.assertEqual(sent["signing_status"], "sent")
        time.sleep(max(0, (expiry - datetime.now(UTC)).total_seconds()) + .02)
        self.assertEqual(self.svc.scan_deadlines(), [s["workflow_id"]])
        self.assertEqual(self.svc.scan_deadlines(), [])
        end = self.svc.status(self.client(B), s["workflow_id"])
        self.assertEqual((end["status"], end["signing_status"]), ("expired", "expired"))
        self.assertEqual(end["stopped"]["actor"], SERVICE)
        self.assertEqual(end["stopped"]["stage"], "signing")
        with self.assertRaises(CoreError) as err:
            self.vote(B, sent, "agree")
        self.assertEqual(err.exception.code, "validation_failed")
        self.assertEqual(self.counts()[2:4], (0, 0))
        self.assertEqual([v["type"] for v in self.envelope(sent)["audit_log"]].count("expired"), 1)

    def test_cancel_and_authenticated_roles(self):
        review = self.composite()
        wf = review["workflow_id"]
        with self.assertRaises(PermissionError):
            self.vote(OTHER, review)
        for user in (A, B, ADMIN, OTHER):
            with self.assertRaises(PermissionError):
                self.svc.cancel(self.client(user), wf)
        with self.assertRaises(CoreError) as preview:
            self.svc.cancel(self.client(OWNER), wf, reason="申請の撤回", idempotency_key="cancel")
        token = preview.exception.reply["confirmation_token"]
        cancel = dict(reason="申請の撤回", confirmation_token=token, idempotency_key="cancel")
        end = self.svc.cancel(self.client(OWNER), wf, **cancel)
        self.assertEqual(self.svc.cancel(self.client(OWNER), wf, **cancel), end)
        self.assertEqual(end["stopped"], {"stage": "approval", "code": "cancelled", "actor": OWNER, "reason": "申請の撤回"})
        self.assertEqual(self.counts(), (0, 0, 0, 0, 0))

        draft = self.draft()
        wf = draft["workflow_id"]
        with self.assertRaises(CoreError) as err:
            self.vote(B, draft, "send")
        self.assertEqual(err.exception.code, "permission_denied")
        sent = self.send(draft)
        for who in (A, ADMIN, OWNER, C):
            with self.assertRaises(CoreError) as err:
                self.vote(who, sent, "agree")
            self.assertEqual(err.exception.code, "permission_denied")
        with self.assertRaises(PermissionError):
            self.svc.cancel(self.client(ADMIN), wf)
        with self.assertRaises(CoreError) as preview:
            self.svc.cancel(self.client(OWNER), wf)
        partial = self.vote(B, sent, "agree")
        with self.assertRaises(CoreError) as stale:
            self.svc.cancel(self.client(OWNER), wf, confirmation_token=preview.exception.reply["confirmation_token"])
        self.assertEqual(stale.exception.code, "confirmation_mismatch")
        with self.assertRaises(CoreError) as preview:
            self.svc.cancel(self.client(OWNER), wf, reason="依頼を撤回", idempotency_key="stop")
        end = self.svc.cancel(self.client(OWNER), wf, reason="依頼を撤回", idempotency_key="stop",
                              confirmation_token=preview.exception.reply["confirmation_token"])
        self.assertEqual(end["stopped"], {"stage": "signing", "code": "cancelled", "actor": OWNER, "reason": "依頼を撤回"})
        self.assertEqual(end["result"]["already_signed"], [B])
        self.assertEqual(self.envelope(partial)["status"], "cancelled")
        self.assertEqual(self.counts()[:4], (1, 1, 1, 0))

    def test_restart_after_product_commits_and_key_replays(self):
        start = dict(path=DOC, graph_id=COMPOSITE, steps=[{"assignees": [A]}],
                     signers=[{"actor": B}, {"actor": C}], idempotency_key="start")
        owner = self.client(OWNER)
        s = self.open_service().start(owner, **start)
        self.assertEqual(self.svc.start(owner, **start), s)
        with self.assertRaises(CoreError):
            self.svc.start(owner, **{**start, "signers": [{"actor": C}]})
        worker, receipt = self.paused(s, "after_core_commit")
        self.stop(worker)
        self.edit()  # The guarded product handoff already bound the PDF and draft.
        self.open_service()
        wf = s["workflow_id"]
        self.assertEqual(self.svc.status(owner, wf)["result"], {"approved_hash": s["payload"]["content_hash"]})
        draft = self.vote(A, s, idempotency_key="last-vote")
        self.assertEqual(draft["result"]["signing_id"], receipt["signing_id"])
        with self.assertRaises(CoreError):
            self.vote(A, s, "reject", comment="別の応答", idempotency_key="last-vote")
        req = self.response(draft, "send", "send")
        with self.assertRaises(CoreError) as preview:
            self.svc.respond(owner, wf, **req)
        req["confirmation_token"] = preview.exception.reply["confirmation_token"]
        worker, _ = self.paused(draft, "after_send", OWNER, req)
        self.stop(worker)
        self.open_service()
        sent = self.svc.respond(owner, wf, **req)
        self.assertEqual(sent["signing_status"], "sent")
        partial = self.vote(B, sent, "agree", idempotency_key="agree")
        req = self.response(partial, "agree", "agree")
        worker, seal = self.paused(partial, "after_agree", C, req)
        self.stop(worker)
        self.open_service()
        done = self.svc.respond(self.client(C), wf, **req)
        self.assertEqual(done["status"], "completed")
        self.assertEqual(done["result"]["evidence"], seal)
        history = self.history(done)
        self.assertEqual(self.svc.start(owner, **start), done)
        self.assertEqual(self.svc.respond(self.client(C), wf, **req), done)
        self.assertEqual(self.history(done), history)
        self.assertEqual(self.counts(), (1, 1, 2, 1, 13))
        for kind in ("decision", "pdf_finalize", "signing_prepared", "completed"):
            self.assertEqual([v["type"] for v in history].count(kind), 1)
        print("three SIGKILLs", wf, done["result"]["signing_id"], "PDF/envelope/signatures/seal/events", self.counts())

    def test_l2_l3_are_structured_errors_before_start(self):
        for level in ("L2", "L3"):
            for plan in ({"signers": [{"actor": B}], "level_default": level},
                         {"signers": [{"actor": B, "level": level}]}):
                with self.assertRaises(CoreError) as err:
                    self.composite(signing=plan)
                self.assertEqual(err.exception.code, "unsupported")
                self.assertEqual(err.exception.reply["error"]["details"], {"requested_level": level, "supported_levels": ["L1"]})
        self.assertFalse(self.svc.thread_ids())
        self.assertEqual(self.counts(), (0, 0, 0, 0, 0))
        # Page bounds become known once the real product has a fixed PDF.
        s = self.composite(signing={"signers": [{"actor": B}], "fields": [{"page": 999, "rect": [1, 1, 12, 12]}]})
        end = self.vote(A, s)
        self.assertEqual((end["status"], end["stopped"]["stage"], end["error"]["code"]),
                         ("failed", "signing", "validation_failed"))
        self.assertIn("finalized_id", end["result"])
        self.assertEqual(next(step["status"] for step in end["steps"] if step["step_id"] == "pdf_finalize"), "completed")
        self.assertEqual(self.counts(), (1, 0, 0, 0, 0))

    def test_cancel_paused_finalization_and_refuse_agents(self):
        registry = self.root / ".office-actors.json"
        accounts = json.loads(registry.read_text())
        for who in ("agent:desk", SERVICE):
            self.tokens[who] = sha256(("synthetic-" + who).encode()).hexdigest()
            accounts[sha256(self.tokens[who].encode()).hexdigest()] = {"id": who, "document_access": "none"}
        registry.write_text(json.dumps(accounts))
        s = self.composite()
        for who in ("agent:desk", SERVICE):
            with self.assertRaises(PermissionError):
                self.vote(who, s)
            with self.assertRaises(PermissionError):
                self.svc.start(self.client(who), path=DOC, steps=[{"assignees": [A]}],
                               graph_id=COMPOSITE, signers=[{"actor": B}])
        worker, _ = self.paused(s, "before_core_vote")
        self.stop(worker)
        self.open_service()
        wf = s["workflow_id"]
        child = self.svc.status(self.client(OWNER), wf)["payload"]["core_workflow_id"]
        with self.assertRaises(PermissionError):
            self.svc.cancel(self.client(ADMIN), wf)
        with self.assertRaises(CoreError) as preview:
            self.svc.cancel(self.client(OWNER), wf)
        end = self.svc.cancel(self.client(OWNER), wf, confirmation_token=preview.exception.reply["confirmation_token"])
        self.assertEqual((end["status"], end["stopped"]["stage"]), ("cancelled", "finalize"))
        self.assertEqual(self.client(OWNER).call("workflow_get_status", workflow_id=child)["status"], "cancelled")
        self.assertEqual(self.counts(), (0, 0, 0, 0, 0))

    def test_start_claim_survives_loss_before_first_checkpoint(self):
        args = {"graph_id": COMPOSITE, "path": DOC, "steps": [{"assignees": [A]}],
                "signers": [{"actor": B}], "idempotency_key": "claimed"}
        svc = self.open_service()
        with patch.object(svc, "run", side_effect=ConnectionError("interrupted before LangGraph")):
            with self.assertRaises(ConnectionError):
                svc.start(self.client(OWNER), **args)
        svc.close()
        self.edit()
        self.open_service()
        start = self.svc.start(self.client(OWNER), **args)
        self.assertEqual(self.svc.start(self.client(OWNER), **args), start)
        self.assertEqual(self.svc.thread_ids(), [start["workflow_id"]])
        self.assertEqual(start["pending"]["revision"], 1)
        second = self.vote(A, start)
        self.assertEqual((second["pending"]["round"], second["pending"]["revision"]), (2, 2))
        self.assertEqual(self.counts(), (0, 0, 0, 0, 0))

    def test_loopback_confirmation_restart_and_concurrent_agreement(self):
        server = self.http_server()
        request = {"graph_id": COMPOSITE, "path": DOC, "steps": [{"assignees": [A]}],
                   "signers": [{"actor": B}], "idempotency_key": "create"}
        with self.assertRaises(urllib.error.HTTPError) as bad:
            self.http(OWNER, "", {**request, "level_default": "L3"})
        with bad.exception as response:
            self.assertEqual(json.load(response)["error"]["code"], "unsupported")
        s = self.http(OWNER, "", request)
        path = "/" + s["workflow_id"]
        draft = self.http(A, path + "/resume", self.response(s, "approve", "vote"))
        args = self.response(draft, "send", "send")
        with self.assertRaises(urllib.error.HTTPError) as preview:
            self.http(OWNER, path + "/resume", args)
        with preview.exception as response:
            self.assertEqual(response.code, 409)
            body = json.load(response)
            self.assertEqual(body["error"]["code"], "confirmation_required")
            args["confirmation_token"] = body["confirmation_token"]
        self.stop(server)
        self.http_server()
        self.assertEqual(self.http(OWNER, path), draft)
        with self.assertRaises(urllib.error.HTTPError) as unauthorized:
            self.http(B, path + "/resume", args)
        with unauthorized.exception as response:
            self.assertEqual(json.load(response)["error"]["code"], "permission_denied")
        sent = self.http(OWNER, path + "/resume", args)
        agree = self.response(sent, "agree", "concurrent")
        with ThreadPoolExecutor(2) as pool:
            replies = list(pool.map(lambda _: self.http(B, path + "/resume", agree), range(2)))
        self.assertEqual(replies[0], replies[1])
        self.assertEqual(self.http(OWNER, "", request)["status"], "completed")
        self.assertEqual(self.counts()[:4], (1, 1, 1, 1))
        audit = json.dumps(self.http(OWNER, path + "/history"))
        self.assertNotIn(args["confirmation_token"], audit)
        self.assertTrue(all(token not in audit for token in self.tokens.values()))

    def test_resend_an_interrupted_approval_command(self):
        s = self.composite()
        worker, _ = self.paused(s, "in_aggregate")
        self.stop(worker)
        self.open_service()
        ready = self.vote(A, s, idempotency_key="last-vote")
        self.assertEqual(ready["signing_status"], "draft")
        self.assertEqual([row["type"] for row in self.history(ready)].count("decision"), 1)
        self.assertEqual(self.counts(), (1, 1, 0, 0, 1))

    def test_confirmed_cancel_survives_before_dispatch(self):
        s = self.composite()
        owner = self.client(OWNER)
        args = {"reason": "取り下げ", "idempotency_key": "once"}
        with self.assertRaises(CoreError) as preview:
            self.svc.cancel(owner, s["workflow_id"], **args)
        args["confirmation_token"] = preview.exception.reply["confirmation_token"]
        with patch.object(self.svc, "control", side_effect=ConnectionError("before cancel dispatch")):
            with self.assertRaises(ConnectionError):
                self.svc.cancel(owner, s["workflow_id"], **args)
        self.svc.close()
        self.open_service()
        end = self.svc.cancel(owner, s["workflow_id"], **args)
        self.assertEqual(end["stopped"], {"stage": "approval", "code": "cancelled", "actor": OWNER, "reason": "取り下げ"})
        self.assertEqual([e["type"] for e in self.history(end)].count("cancelled"), 1)
        self.assertEqual(self.counts(), (0, 0, 0, 0, 0))

    def test_finalization_deadline_records_the_parent_stage(self):
        self.open_service()
        self.client(A)
        # The parent deadline also covers creation, child startup and the barrier.
        expiry = datetime.now(UTC) + timedelta(minutes=5)
        s = self.composite(deadline=expiry.isoformat())
        worker, _ = self.paused(s, "before_core_vote")
        self.stop(worker)
        time.sleep(max(0, (expiry - datetime.now(UTC)).total_seconds()) + .02)
        self.open_service()
        end = self.svc.status(self.client(OWNER), s["workflow_id"])
        self.assertEqual((end["status"], end["stopped"]["stage"], end["stopped"]["actor"]),
                         ("expired", "finalize", SERVICE))
        self.assertEqual(end["result"]["approved_hash"], "sha256:" + GOLD[DOC])
        self.assertEqual(self.counts(), (0, 0, 0, 0, 0))
