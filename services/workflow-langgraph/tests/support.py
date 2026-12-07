from contextlib import ExitStack
from hashlib import sha256
import json
import os
from pathlib import Path
import secrets
import shutil
import tempfile
import unittest

from workflow_service.mcp import Office
from workflow_service.service import WorkflowService

ROOT = Path(__file__).resolve().parents[3]
FIX = ROOT / "tests/fixtures"
MCP = Path(os.environ.get("OFFICE_MCP_BIN", ROOT / "target/debug/office-mcp")).resolve()
INSPECT = Path(os.environ.get("OFFICE_INSPECT_BIN", ROOT / "target/debug/office-inspect")).resolve()
DOC = "weekly-report.jmd"
OWNER, A, B, C, ADMIN, OTHER = ("user:" + s for s in ("writer", "alice", "bob", "chi", "admin", "other"))
GOLD = {
    DOC: "c7a21cc7a9bec37de6639f963d4a074768a692630d7034c83ff8bb9467f2d435",
    "invoice.jsheet": "9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff",
    "proposal.jslide": "bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b",
}


class Case(unittest.TestCase):
    def setUp(self):
        self.stack = ExitStack()
        self.addCleanup(self.stack.close)
        base = Path(self.stack.enter_context(tempfile.TemporaryDirectory()))
        self.root, self.directory = base / "documents", base / "service"
        self.root.mkdir()
        for name in GOLD:
            shutil.copyfile(FIX / name, self.root / name)
        self.tokens = {user: secrets.token_hex(32) for user in (OWNER, A, B, C, ADMIN, OTHER)}
        actors = {sha256(token.encode()).hexdigest():
                  {"id": user, "document_access": "edit" if user == OWNER else "read", "admin": user == ADMIN}
                  for user, token in self.tokens.items()}
        registry = self.root / ".office-actors.json"
        registry.write_text(json.dumps(actors))
        registry.chmod(0o600)
        self.sessions = {}

    def client(self, user):
        if user not in self.sessions:
            self.sessions[user] = self.stack.enter_context(Office(MCP, self.root, self.tokens[user]))
        return self.sessions[user]

    def open_service(self):
        self.svc = self.stack.enter_context(WorkflowService(self.directory, self.client(OWNER), [ADMIN]))
        return self.svc

    def start(self, *people, graph="approval", mode="sequential", **options):
        if not hasattr(self, "svc"):
            self.open_service()
        step = {"assignees": list(people) or [A], "mode": mode}
        return self.svc.start(self.client(OWNER), path=DOC, graph_id=graph,
                              steps=options.pop("steps", [step]), **options)

    def vote(self, user, s, decision="approve", **kwargs):
        p = s["pending"]
        args = {"decision": decision, "round": p["round"], "step_id": p["step_id"],
                "content_hash_seen": p["content_hash"], **kwargs}
        return self.svc.respond(self.client(user), s["workflow_id"], **args)

    def edit(self, revision=1, title="改訂した週報"):
        return self.client(OWNER).call("doc_update_meta", path=DOC, base_revision=revision,
                                       meta={"title": title})

    def history(self, s):
        return self.svc.history(self.client(OWNER), s["workflow_id"])

    def pdfs(self):
        return list(self.root.glob("*.pdf"))
