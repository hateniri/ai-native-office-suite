"""The entire document boundary is the product's line-delimited stdio MCP."""

import hashlib
import json
import os
from pathlib import Path
import subprocess


def content_hash(canonical_bytes: bytes) -> str:
    """Digest of the SingleText representation defined by FORMAT_SPEC §7."""
    return "sha256:" + hashlib.sha256(canonical_bytes).hexdigest()


class CoreError(Exception):
    @classmethod
    def error(cls, code, message, **details):
        return cls({"ok": False, "error": {"code": code, "message": message, "details": details,
                                            "retryable": False}})

    def __init__(self, reply):
        self.reply = reply
        self.code = reply["error"]["code"]
        super().__init__(reply["error"]["message"])


class Office:
    def __init__(self, binary, workspace, token):
        self.workspace = str(Path(workspace).resolve())
        env = os.environ.copy()
        env.pop("OFFICE_MCP_TOKEN", None)
        if token is not None:
            env["OFFICE_MCP_TOKEN"] = token
        self.process = subprocess.Popen(
            [binary, "--workspace", workspace], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            encoding="utf-8", env=env,
        )
        self.sequence = 0
        try:
            hello = self.request("initialize", {
                "protocolVersion": "2025-11-25", "capabilities": {},
                "clientInfo": {"name": "workflow-langgraph", "version": "1"},
            })
            if hello["serverInfo"]["name"] != "office-mcp" or "tools" not in hello["capabilities"]:
                raise ConnectionError("Expected office-mcp with tools")
            self.send({"method": "notifications/initialized"})
            actor = self.call("office_get_capabilities")["actor"]
            self.actor, self.kind = actor["id"], actor["kind"]
        except BaseException:
            self.close()
            raise

    def send(self, message):
        self.process.stdin.write(json.dumps({"jsonrpc": "2.0", **message}) + "\n")
        self.process.stdin.flush()

    def request(self, method, params):
        self.sequence += 1
        self.send({"id": self.sequence, "method": method, "params": params})
        line = self.process.stdout.readline()
        if not line:
            raise ConnectionError("office-mcp closed its stdio session")
        reply = json.loads(line)
        if reply.get("id") != self.sequence or "result" not in reply:
            raise ConnectionError(f"office-mcp rejected {method}")
        return reply["result"]

    def call(self, name, **arguments):
        reply = self.request("tools/call", {"name": name, "arguments": arguments})["structuredContent"]
        if not reply["ok"]:
            raise CoreError(reply)
        return reply

    def meta(self, **selector):
        return self.call("file_read_meta", **selector)

    def has_invoice_layout(self, document_id):
        args = {"document_id": document_id}
        while True:
            page = self.call("sheet_list_sheets", **args)
            if any(s["kind"] == "layout" and s["name"] == "請求書" for s in page["sheets"]):
                return True
            if not page["next_cursor"]:
                return False
            args["cursor"] = page["next_cursor"]

    def close(self):
        try:
            self.process.stdin.close()
            self.process.wait(timeout=5)
        except (OSError, subprocess.TimeoutExpired):
            self.process.kill()
            self.process.wait()
        finally:
            self.process.stdout.close()

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()
