from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
from datetime import UTC, datetime, timedelta, timezone
import json
import os
import shutil
import sqlite3
import subprocess
import time
from unittest.mock import patch

from workflow_service.mcp import Office, content_hash
from workflow_service.state import SCHEMA
from support import A, ADMIN, B, C, Case, DOC, FIX, GOLD, INSPECT, MCP, OTHER, OWNER, ROOT


class WorkflowTests(Case):
    def test_canonical_hashes_from_three_sources(self):
        core = self.client(OWNER)
        for name, golden in GOLD.items():
            with self.subTest(name=name):
                expected = "sha256:" + golden
                inspected = subprocess.check_output([INSPECT, self.root / name], text=True)
                self.assertIn("content_hash: " + expected, inspected.splitlines())
                reference = FIX / "canonical" / name if name == DOC else FIX / name
                self.assertEqual(content_hash(reference.read_bytes()), expected)
                self.assertEqual(core.meta(path=name)["content_hash"], expected)
        self.assertNotEqual(content_hash((FIX / DOC).read_bytes()), "sha256:" + GOLD[DOC])

    def test_hash_calculation_uses_changed_mcp_body(self):
        # The fixed header describes this synthetic example; doc_get supplies
        # the complete canonical body, including block IDs, after a real edit.
        core = self.client(OWNER)
        header = (FIX / "canonical" / DOC).read_bytes().split(b"\n---\n\n", 1)[0] + b"\n---\n\n"
        initial = core.call("doc_get", path=DOC, format="blocks")
        block = initial["blocks"][0]
        block["content"] = [{"t": "text", "text": "合成試験の見出し"}]
        core.call("doc_update_block", path=DOC, base_revision=1, block_id=block["id"], block=block)
        body = core.call("doc_get", path=DOC, format="text")
        self.assertIn("合成試験の見出し", body["text"])
        digest = content_hash(header + body["text"].rstrip("\n").encode() + b"\n")
        self.assertEqual(digest, core.meta(path=DOC)["content_hash"])
        self.assertNotEqual(digest, "sha256:" + GOLD[DOC])

    def test_product_registry_and_public_tools(self):
        raw = subprocess.check_output([MCP, "--print-registry"])
        self.assertEqual(raw, (ROOT / "docs/schemas/mcp-tools.json").read_bytes())
        public = self.client(OWNER).request("tools/list", {})["tools"]
        self.assertEqual(len(public), 34)
        self.assertEqual({t["name"] for t in public},
                         {t["name"] for t in json.loads(raw)["tools"] if t["x_implemented"]})

    def test_sequential_steps_and_terminal_history(self):
        s = self.start(steps=[{"assignees": [A, B]}, {"step_id": "second", "assignees": [C]}])
        for actor in (A, B, C):
            self.assertEqual(s["pending"]["assignees"], [actor])
            s = self.vote(actor, s)
        self.assertEqual((s["result"]["outcome"], s["approved_hash"]), ("approved", "sha256:" + GOLD[DOC]))
        SCHEMA.validate(s)
        self.assertIsNone(s["pending"])
        events = self.history(s)
        self.assertEqual([e["seq"] for e in events], list(range(1, len(events) + 1)))
        self.assertEqual([e["actor"] for e in events if e["type"] == "decision"], [A, B, C])
        self.assertEqual(events[-1]["type"], "completed")
        self.assertEqual([e["type"] for e in events].count("step_completed"), 2)
        with self.assertRaises(ValueError):
            self.svc.cancel(self.client(OWNER), s["workflow_id"])
        self.assertEqual(self.history(s), events)

    def test_parallel_all_real_pdf_and_attribution(self):
        s = self.start(A, B, C, graph="finalize", mode="parallel")
        wf = s["workflow_id"]
        before = len(self.svc.snapshot(wf).interrupts)
        self.assertEqual(before, 3)
        self.assertEqual(self.svc.snapshot(wf).config["configurable"]["thread_id"], wf)
        for actor, left in [(C, 2), (A, 1)]:
            s = self.vote(actor, s)
            self.assertEqual(len(self.svc.snapshot(wf).interrupts), left)
            self.assertIsNone(s["approved_hash"])
            self.assertFalse(self.pdfs())
        s = self.vote(B, s)
        self.assertEqual(s["result"]["outcome"], "finalized")
        pdf, = self.pdfs()
        self.assertTrue(pdf.read_bytes().startswith(b"%PDF-"))
        self.assertEqual(pdf.stem, s["result"]["finalized_id"])
        self.assertEqual(content_hash(pdf.read_bytes()), s["result"]["pdf_hash"])
        self.assertEqual([v["actor"] for v in s["steps"][1]["decisions"]], [C, A, B])
        child = self.client(OWNER).call("workflow_get_status", workflow_id=s["payload"]["core_workflow_id"])
        event, = [e for e in self.history(s) if e["type"] == "pdf_finalize"]
        self.assertEqual(child["result"], s["result"])
        self.assertEqual(event["confirmed_by"], B)
        self.assertEqual(event["idempotency_key"], wf + ":pdf_finalize")
        self.assertEqual(event["core_action_key"], child["workflow_id"] + ":pdf_finalize")
        with closing(sqlite3.connect(self.root / ".office-state.sqlite3")) as db:
            audit = [json.loads(r[0]) for r in db.execute("SELECT entry FROM audit")]
        action, = [e for e in audit if e["tool"] == "pdf_finalize" and e["status"] == "pdf_finalize"]
        self.assertEqual((action["actor"]["id"], action["confirmed_by"]), ("service:workflow", B))
        self.assertEqual(action["approved_hash"], s["approved_hash"])

    def test_simultaneous_submissions(self):
        s = self.start(A, B, mode="parallel")
        callers = [self.client(A), self.client(B)]
        args = {"step_id": "s1", "round": 1, "decision": "approve", "content_hash_seen": s["pending"]["content_hash"]}
        with ThreadPoolExecutor(2) as pool:
            jobs = [pool.submit(self.svc.respond, caller, s["workflow_id"], **args) for caller in callers]
            self.assertCountEqual([job.result()["status"] for job in jobs], ["waiting", "completed"])
        self.assertCountEqual([e["actor"] for e in self.history(s) if e["type"] == "decision"], [A, B])

    def test_parallel_quorum_and_single_reject(self):
        for quorum, required in (("any", 1), ("majority", 2)):
            steps = [{"assignees": [A, B, C], "mode": "parallel", "quorum": quorum}]
            s = self.start(steps=steps)
            for actor in (B, C)[:required]:
                s = self.vote(actor, s)
            self.assertEqual(s["status"], "completed")
            rejected = self.vote(C, self.start(steps=steps), "reject", comment="再確認")
            self.assertEqual(rejected["result"], {"outcome": "rejected", "reason": "再確認"})
            self.assertFalse(self.svc.snapshot(rejected["workflow_id"]).interrupts)
            with self.assertRaisesRegex(ValueError, "all assigned reviewers"):
                self.start(steps=steps, graph="finalize")

    def test_revision_request_and_resubmission_keep_votes(self):
        s = self.start(A, B, mode="parallel")
        s = self.vote(B, self.vote(A, s), "request_changes", comment="修正を依頼")
        self.assertEqual((s["pending"]["kind"], s["pending"]["assignees"]), ("changes_requested", [OWNER]))
        updated = self.edit()
        s = self.vote(OWNER, s, "resubmit")
        self.assertEqual((s["pending"]["revision"], s["payload"]["round"]), (2, 2))
        self.assertEqual(s["pending"]["assignees"], [A, B])
        s = self.vote(B, s)
        self.assertIn("修正後に再提出", s["pending"]["diff_summary"])
        s = self.vote(A, s)
        self.assertEqual(s["approved_hash"], updated["content_hash"])
        self.assertEqual([v["round"] for v in s["steps"][0]["decisions"]], [1, 1, 2, 2])

    def test_wrong_seen_and_stale_revision(self):
        s = self.start(A, B, mode="parallel")
        again = self.vote(A, s, content_hash_seen="sha256:" + "0" * 64)
        self.assertFalse(again["steps"][0]["decisions"])
        self.assertEqual(self.history(s)[-2]["matched"], False)
        s = self.vote(B, again)
        meta = self.edit()
        changed = self.vote(A, s)
        self.assertEqual(changed["pending"]["assignees"], [A, B])
        self.assertEqual(changed["pending"]["content_hash"], meta["content_hash"])
        with self.assertRaises(ValueError):
            self.vote(A, s)
        self.assertEqual(changed["steps"][0]["decisions"][0]["round"], 1)

    def test_permissions_validation_and_cancel(self):
        s = self.start(A, B)
        for user in (OTHER, B, ADMIN):
            with self.assertRaises(PermissionError):
                self.vote(user, s)
        with self.assertRaises(ValueError):
            self.vote(A, s, "reject", comment=" ")
        with self.assertRaises(PermissionError):
            self.svc.status(self.client(OTHER), s["workflow_id"])
        with self.assertRaises(PermissionError):
            self.svc.cancel(self.client(A), s["workflow_id"])
        cancelled = self.svc.cancel(self.client(ADMIN), s["workflow_id"])
        self.assertEqual(cancelled["status"], "cancelled")
        self.assertIsNone(cancelled["pending"])
        self.assertEqual(self.history(s)[-1]["actor"], ADMIN)
        with self.assertRaises(ValueError):
            self.start(steps=[{"assignees": ["service:workflow"]}])

    def test_revision_change_even_with_same_hash(self):
        s = self.start()
        self.edit()
        restored = self.edit(2, "開発チーム週次報告")
        self.assertEqual(restored["content_hash"], s["pending"]["content_hash"])
        renewed = self.vote(A, s)
        self.assertEqual((renewed["pending"]["round"], renewed["pending"]["revision"]), (2, 3))
        self.assertFalse(renewed["steps"][0]["decisions"])

    def test_expiry_job_is_idempotent_and_checks_offsets(self):
        at = datetime.now(UTC) + timedelta(hours=1)
        future = (at + timedelta(hours=1)).astimezone(timezone(timedelta(hours=9))).isoformat()
        s = self.start(steps=[{"assignees": [A, B], "mode": "parallel", "deadline": at.isoformat()}],
                       deadline=future)
        wf = s["workflow_id"]
        self.assertFalse(self.svc.scan_deadlines(at - timedelta(seconds=1)))
        self.assertEqual(self.svc.scan_deadlines(at), [wf])
        self.assertFalse(self.svc.scan_deadlines(at))
        self.assertEqual(self.svc.scan_deadlines(at + timedelta(hours=1)), [wf])
        self.assertFalse(self.svc.scan_deadlines(at + timedelta(hours=2)))
        self.assertEqual(self.svc.status(self.client(B), wf)["result"]["outcome"], "expired")
        self.assertEqual([e["type"] for e in self.history(s)].count("reminder"), 1)
        self.assertEqual(self.history(s)[-1]["type"], "expired")
        self.assertFalse(self.pdfs())

    def test_missing_source_is_terminal_even_after_restore(self):
        s = self.start(graph="finalize")
        (self.root / DOC).unlink()
        failed = self.vote(A, s)
        self.assertEqual((failed["status"], failed["error"]["code"]), ("failed", "not_found"))
        shutil.copyfile(FIX / DOC, self.root / DOC)
        self.assertEqual(self.svc.recover(self.client(A), s["workflow_id"]), failed)

    def test_late_response_expires_without_a_job_tick(self):
        self.open_service()
        self.client(A)
        end = datetime.now(UTC) + timedelta(seconds=1)
        s = self.start(deadline=end.isoformat())
        self.assertEqual(s["status"], "waiting")
        time.sleep(max(0, (end - datetime.now(UTC)).total_seconds()))
        expired = self.vote(A, s)
        self.assertEqual(expired["status"], "expired")
        self.assertFalse(expired["steps"][0]["decisions"])

    def test_real_pdf_failure_retries_same_child(self):
        s = self.start(graph="finalize")
        # Remove the reviewer's configured profile after its startup check.
        profile = self.root / "reviewer.icc"
        shutil.copyfile(ROOT / "crates/office-pdf/assets/sRGB-v4.icc", profile)
        with patch.dict(os.environ, {"OFFICE_PDFA_SRGB_ICC": str(profile)}):
            self.client(A)
        profile.unlink()
        failed_attempt = self.vote(A, s)
        self.assertEqual(failed_attempt["status"], "running")
        self.assertEqual(failed_attempt["error"]["code"], "pdf_generation_failed")
        self.assertFalse(self.pdfs())
        with Office(MCP, self.root, self.tokens[A]) as repaired:
            done = self.svc.recover(repaired, s["workflow_id"])
        self.assertEqual(done["result"]["outcome"], "finalized")
        self.assertEqual(done["payload"]["core_workflow_id"], failed_attempt["payload"]["core_workflow_id"])
        self.assertEqual(len(self.pdfs()), 1)
        self.assertEqual([e["type"] for e in self.history(s)].count("action_error"), 1)

    def test_form_validation_precedes_review(self):
        shutil.copyfile(FIX / "forms/invoice-incorrect.jsheet", self.root / "bad.jsheet")
        svc = self.open_service()
        bad = svc.start(self.client(OWNER), path="bad.jsheet", graph_id="finalize", steps=[{"assignees": [A]}])
        self.assertEqual(bad["status"], "failed")
        self.assertEqual(bad["payload"]["rule_set"], "invoice-jp")
        self.assertEqual(bad["error"]["code"], "validation_failed")
        self.assertFalse(svc.snapshot(bad["workflow_id"]).interrupts)

    def test_append_only_audit_is_independent(self):
        s = self.vote(A, self.start())
        events = self.history(s)
        with self.assertRaises(sqlite3.IntegrityError):
            self.svc.audit.execute("DELETE FROM events")
        with self.assertRaises(sqlite3.IntegrityError):
            self.svc.audit.execute("UPDATE events SET entry='{}'")
        with self.assertRaises(sqlite3.IntegrityError):
            self.svc.audit.execute("INSERT OR REPLACE INTO events SELECT * FROM events WHERE seq=1")
        self.svc.close()
        (self.directory / "checkpoints.sqlite3").unlink()
        with closing(sqlite3.connect(self.directory / "audit.sqlite3")) as db:
            self.assertEqual([json.loads(r[0]) for r in db.execute("SELECT entry FROM events ORDER BY seq")], events)

    def test_resume_detects_inconsistent_checkpoint(self):
        s = self.start()
        wf = s["workflow_id"]
        s["initiator"] = OTHER
        self.svc.graph.update_state(self.svc.config(wf), {"state": s}, as_node="begin")
        with self.assertRaisesRegex(RuntimeError, "digest"):
            self.svc.recover(self.client(A), wf)
