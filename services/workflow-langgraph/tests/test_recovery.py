from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
import json
import os
from pathlib import Path
import selectors
import sqlite3
import subprocess
import sys
import urllib.error
import urllib.request

from support import A, B, C, Case, DOC, MCP, OWNER


def line_from(process):
    with selectors.DefaultSelector() as sel:
        sel.register(process.stdout, selectors.EVENT_READ)
        if not sel.select(timeout=40):
            raise TimeoutError("Child did not reach the test barrier")
    line = process.stdout.readline()
    if not line:
        raise RuntimeError(f"Child exited ({process.wait(timeout=10)})")
    return line.strip()


class RecoveryTests(Case):
    def process(self, args, env):
        package = str(Path(__file__).resolve().parents[1])
        process = subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                   env={**os.environ, "PYTHONPATH": package, **env}, text=True)
        self.addCleanup(self.stop, process)
        return process

    @staticmethod
    def stop(process):
        if process.poll() is None:
            process.kill()
        process.wait(timeout=15)
        process.stdin.close()
        process.stdout.close()

    def paused(self, phase):
        s = self.start(graph="finalize")
        wf = s["workflow_id"]
        self.svc.close()
        p = self.process([sys.executable, Path(__file__).with_name("crash_worker.py"), MCP,
                          self.root, self.directory, wf, phase],
                         {"TEST_OWNER": self.tokens[OWNER], "TEST_REVIEWER": self.tokens[A]})
        mark = json.loads(line_from(p))
        self.assertEqual(mark["barrier"], phase)
        return wf, p, mark["receipt"]

    def test_edit_after_last_vote_before_verify(self):
        wf, worker, _ = self.paused("before_verify")
        self.stop(worker)
        self.open_service()
        current = self.svc.status(self.client(OWNER), wf)
        self.assertEqual(current["status"], "running")
        self.assertEqual(current["approved_hash"], current["payload"]["content_hash"])
        self.assertIsNone(current["payload"]["core_workflow_id"])
        new = self.edit()
        pending = self.svc.recover(self.client(A), wf)
        self.assertEqual(pending["status"], "waiting")
        self.assertIsNone(pending["approved_hash"])
        self.assertIn("承認後に変更あり", pending["pending"]["diff_summary"])
        self.assertEqual(pending["pending"]["content_hash"], new["content_hash"])
        self.assertFalse(self.pdfs())
        events = self.history(pending)
        mismatch, = [e for e in events if e["type"] == "verify_hash"]
        self.assertFalse(mismatch["matched"])
        self.assertFalse(any(e["type"] == "core_workflow_started" for e in events))
        done = self.vote(A, pending)
        self.assertEqual(done["result"]["content_hash"], new["content_hash"])
        print("post-approval edit", wf, current["approved_hash"], new["content_hash"],
              "rounds", [v["round"] for v in done["steps"][1]["decisions"]], "PDFs", len(self.pdfs()))

    def test_core_closes_race_after_service_hash_check(self):
        wf, worker, _ = self.paused("before_core_vote")
        new = self.edit()
        worker.stdin.write("continue\n")
        worker.stdin.flush()
        self.assertEqual(json.loads(line_from(worker))["status"], "waiting")
        self.assertEqual(worker.wait(timeout=15), 0)
        self.open_service()
        s = self.svc.status(self.client(A), wf)
        self.assertEqual(s["pending"]["revision"], 2)
        self.assertFalse(self.pdfs())
        events = self.history(s)
        child, = [e["core_workflow_id"] for e in events if e["type"] == "core_workflow_cancelled"]
        self.assertEqual(self.client(OWNER).call("workflow_get_status", workflow_id=child)["status"], "cancelled")
        self.assertEqual(self.vote(A, s)["result"]["content_hash"], new["content_hash"])
        self.assertEqual(len(self.pdfs()), 1)

    def test_crash_after_core_commits_then_edit(self):
        wf, worker, receipt = self.paused("after_core_commit")
        self.stop(worker)
        self.assertEqual(len(self.pdfs()), 1)
        self.edit()
        self.open_service()
        before = self.svc.status(self.client(OWNER), wf)
        self.assertEqual(before["status"], "running")
        done = self.svc.recover(self.client(A), wf)
        self.assertEqual(done["result"], receipt)
        self.assertEqual(self.svc.recover(self.client(A), wf), done)
        self.assertEqual([e["type"] for e in self.history(done)].count("pdf_finalize"), 1)
        with closing(sqlite3.connect(self.root / ".office-state.sqlite3")) as db:
            rows = db.execute("SELECT finalized_id,action_key FROM finalized_pdfs").fetchall()
        self.assertEqual(rows, [(receipt["finalized_id"], done["payload"]["core_workflow_id"] + ":pdf_finalize")])
        print("crash after core commit", wf, "core", done["payload"]["core_workflow_id"],
              "finalized", receipt["finalized_id"], "PDFs", len(self.pdfs()), "audit", len(self.history(done)))

    def test_cancel_running_after_restart(self):
        wf, worker, _ = self.paused("before_core_vote")
        self.stop(worker)
        self.open_service()
        child_id = self.svc.status(self.client(OWNER), wf)["payload"]["core_workflow_id"]
        cancelled = self.svc.cancel(self.client(OWNER), wf)
        self.assertEqual(cancelled["result"]["outcome"], "cancelled")
        self.assertEqual(self.client(OWNER).call("workflow_get_status", workflow_id=child_id)["status"], "cancelled")
        self.assertEqual(self.history(cancelled)[-1]["type"], "cancelled")
        self.assertFalse(self.pdfs())

    def test_restart_after_closing_stale_child_reopens_review(self):
        wf, worker, _ = self.paused("after_stale_cancel")
        updated = self.edit()
        worker.stdin.write("continue\n")
        worker.stdin.flush()
        self.assertEqual(json.loads(line_from(worker))["barrier"], "core_cancelled")
        self.stop(worker)
        self.open_service()
        s = self.svc.recover(self.client(A), wf)
        self.assertEqual((s["status"], s["pending"]["round"], s["pending"]["content_hash"]),
                         ("waiting", 2, updated["content_hash"]))
        self.assertFalse(self.pdfs())
        done = self.vote(A, s)
        event, = [e for e in self.history(done) if e["type"] == "pdf_finalize"]
        self.assertEqual(event["idempotency_key"], wf + ":pdf_finalize.r2")

    def http_server(self):
        p = self.process([sys.executable, "-m", "workflow_service", "--workspace", self.root,
                          "--state-dir", self.directory, "--office-mcp", MCP, "--port", "0"],
                         {"OFFICE_MCP_TOKEN": self.tokens[OWNER]})
        self.url = line_from(p)
        self.assertRegex(self.url, r"^http://127\.0\.0\.1:[0-9]+$")
        return p

    def http(self, user, path, data=None):
        request = urllib.request.Request(self.url + "/workflows" + path,
                                         data=None if data is None else json.dumps(data).encode(),
                                         headers={"Authorization": "Bearer " + self.tokens[user]})
        with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(request, timeout=25) as r:
            return json.load(r)

    def test_loopback_kill_restart_approve_and_reject(self):
        old = self.http_server()
        step = {"mode": "parallel", "assignees": [A, B, C]}
        s = self.http(OWNER, "", {"path": DOC, "steps": [step], "graph_id": "finalize"})
        second = self.http(OWNER, "", {"path": DOC, "steps": [{"assignees": [A]}]})
        path = "/" + s["workflow_id"]
        vote = {"step_id": "s1", "round": 1, "decision": "approve", "content_hash_seen": s["pending"]["content_hash"]}
        partial = self.http(C, path + "/resume", vote)
        history = self.http(OWNER, path + "/history")
        self.stop(old)
        restarted = self.http_server()
        self.assertNotEqual(old.pid, restarted.pid)
        self.assertEqual(self.http(A, path), partial)
        self.assertEqual(self.http(OWNER, path + "/history"), history)
        self.assertEqual(partial["pending"]["assignees"], [A, B])
        other = "/" + second["workflow_id"]
        rejected = self.http(A, other + "/resume", {**vote, "decision": "reject", "comment": "修正が必要"})
        self.assertEqual(rejected["status"], "rejected")
        with ThreadPoolExecutor(2) as pool:
            results = [pool.submit(self.http, user, path + "/resume", vote) for user in (A, B)]
            self.assertCountEqual([r.result()["status"] for r in results], ["waiting", "completed"])
        with self.assertRaises(urllib.error.HTTPError) as unauth:
            self.http(B, other)
        self.assertEqual(unauth.exception.code, 403)
        unauth.exception.close()
        done = self.http(OWNER, path)
        self.assertEqual(done["result"]["outcome"], "finalized")
        self.assertEqual(len(self.pdfs()), 1)
        print("HTTP restart", old.pid, restarted.pid, s["workflow_id"],
              "unanswered 3 -> 2 -> 1 -> 0", "restored events", len(history))
