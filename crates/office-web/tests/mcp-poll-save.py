"""Time an authenticated save, after the browser starts its periodic signing request."""
import hashlib
import json
from pathlib import Path
import secrets
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "services/workflow-langgraph"))
from workflow_service.mcp import Office

folder, binary, name = sys.argv[1:]
token = secrets.token_hex(32)
registry = Path(folder) / ".office-actors.json"
with registry.open("x") as stream:
    registry.chmod(0o600)
    json.dump({hashlib.sha256(token.encode()).hexdigest():
               {"id": "user:writer", "document_access": "edit", "admin": False}}, stream)
with Office(binary, folder, token) as office:
    original = office.meta(path=name)
    print(json.dumps({"ready": True}), flush=True)
    if input() != "save":
        raise ValueError("Expected one timed save")
    start = time.time_ns()
    clock = time.perf_counter_ns()
    result = office.call("doc_update_meta", path=name, base_revision=original["revision"],
                         meta={"title": "並行保存の計測"}, idempotency_key="common-edit-poll")
    elapsed = (time.perf_counter_ns() - clock) / 1e6
    end = time.time_ns()
    assert original["content_hash"] != result["content_hash"]
    assert office.meta(path=name)["content_hash"] == result["content_hash"]
    print(json.dumps({"document": name, "revision_before": original["revision"],
                      "revision_after": result["revision"], "elapsed_ms": elapsed,
                      "start_unix_ms": start / 1e6, "end_unix_ms": end / 1e6}), flush=True)
