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
    DOC: "6bfbb9994cbc5d892dfc24de8417e1c72d4114cd5484c70e54cc3e564cdd72b2",
    "invoice.jsheet": "b6efe307ce39aa7b3b6107c8a8673a42514d2b6021e5927c38674b9b9356770e",
    "proposal.jslide": "8ca9167a11a487703f5be982a23b52bc2fbb808c9cffd6f894d089fa48899bbc",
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
