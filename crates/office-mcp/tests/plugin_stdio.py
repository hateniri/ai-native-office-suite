"""Exercise startup, tool contracts and audit through the shipped stdio process."""
import hashlib
import json
from pathlib import Path
import shutil
import sqlite3
import sys
import tempfile

sys.dont_write_bytecode = True
from stdio import BOOK, DOC, FIXTURES, GOLDEN, ROOT, TOOLS, audit, client
from workflow_stdio import A, OUTSIDER, Harness

SAMPLE = ROOT / "examples/plugins/document-stats.json"
NAME = "plugin.document_stats.count_blocks"
INFO = {"plugin_id": "document_stats", "version": "1.0.0", "tools": [NAME]}


def manifest(plugin_id="document_stats"):
    definition = json.loads(SAMPLE.read_bytes())
    definition["plugin_id"] = plugin_id
    definition["tools"][0]["name"] = f"plugin.{plugin_id}.count_blocks"
    return definition


def install(root, definition, filename=None):
    folder = root / ".office-plugins"
    folder.mkdir(exist_ok=True)
    (folder / (filename or (definition["plugin_id"] + ".json"))).write_text(
        json.dumps(definition, ensure_ascii=False), encoding="utf-8"
    )


def definitions(c):
    tools = c.request("tools/list", {})["tools"]
    by_name = {t["name"]: t for t in tools}
    assert len(by_name) == len(tools)
    return by_name


def errors(stream):
    stream.seek(0)
    return [json.loads(line) for line in stream if line.strip()]


def discovery(binary, root):
    install(root, manifest())
    raw = (root / DOC).read_bytes()
    with client(binary, root) as c:
        tools = definitions(c)
        assert set(tools) == set(TOOLS) | {NAME}
        entry = tools[NAME]
        original = manifest()["tools"][0]
        for key in ("name", "description", "inputSchema", "outputSchema"):
            assert entry[key] == original[key]
        assert entry["annotations"] == dict(readOnlyHint=True, destructiveHint=False,
                                             idempotentHint=True, openWorldHint=False)
        cap = c.call("office_get_capabilities")
        assert cap["plugins"] == [INFO] and cap["tools"] == sorted(TOOLS)
        assert cap["features"]["workflow"] and cap["features"]["signing"] and cap["signing_levels"] == ["L1"]
        meta = c.call("file_read_meta", {"path": DOC})
        expected = {k: meta[k] for k in ("ok", "document_id", "content_hash", "revision")}
        expected["block_count"] = 26
        for selector in ({"path": DOC}, {"document_id": meta["document_id"]},
                         {"path": BOOK, "document_id": meta["document_id"]}):
            assert c.call(NAME, selector) == expected
        assert expected["revision"] == 1 and expected["content_hash"] == "sha256:" + GOLDEN[DOC]
    assert (root / DOC).read_bytes() == raw


def namespaces(binary, root):
    install(root, manifest())
    names = {prefix + "spoof": "reserved_namespace" for prefix in
             ("office_", "doc_", "sheet_", "slides_", "file_", "workflow_", "signing_", "search_")}
    names.update({"validate_form": "core_collision", "doc_get": "core_collision",
                  "plugin.badlocal.doc_spoof": "reserved_namespace",
                  "plugin.different.count": "invalid_tool_name", "plugin.a.b.c": "invalid_tool_name"})
    for i, name in enumerate(names):
        plugin_id = "badlocal" if name.startswith("plugin.badlocal") else f"bad{i}"
        d = manifest(plugin_id)
        d["tools"][0]["name"] = name
        install(root, d)
    with tempfile.TemporaryFile("w+") as log:
        with client(binary, root, stderr=log) as c:
            assert set(definitions(c)) == set(TOOLS) | {NAME}
            assert c.call("office_get_capabilities")["plugins"] == [INFO]
            assert c.call("doc_get", {"path": DOC})["blocks"]
        rejected = errors(log)
    assert len(rejected) == len(names)
    assert {e["tool"]: e["reason"] for e in rejected} == names
    assert all(e["event"] == "plugin_rejected" and e["plugin_id"] and e["message"] for e in rejected)


def invalid(binary, root):
    install(root, manifest())
    cases = [
        ("miss_in", "inputSchema", None, "missing_input_schema"),
        ("miss_out", "outputSchema", None, "missing_output_schema"),
        ("bad_in", "inputSchema", {"type": "object", "required": 9}, "invalid_schema"),
        ("bad_out", "outputSchema", {"type": "integer"}, "invalid_schema"),
        ("reference", "inputSchema", {"type": "object", "properties": {
            "path": {"$ref": "https://example.invalid/schema"}}}, "invalid_schema"),
        ("destructive", "destructive", True, "confirmation_unavailable"),
        ("write", "read_only", False, "unsupported_access"),
        ("executor", "implementation", "external_program", "unknown_implementation"),
        ("command", "command", "external_program", "invalid_tool"),
    ]
    for plugin_id, field, value, _ in cases:
        d = manifest(plugin_id)
        bad = dict(d["tools"][0], name=f"plugin.{plugin_id}.broken")
        if value is None:
            del bad[field]
        else:
            bad[field] = value
        d["tools"].append(bad)
        install(root, d)
    folder = root / ".office-plugins"
    (folder / "malformed.json").write_text("{", encoding="utf-8")
    (folder / "oversized.json").write_bytes(b" " * (256 * 1024 + 1))
    with tempfile.TemporaryFile("w+") as log:
        with client(binary, root, stderr=log) as c:
            assert set(definitions(c)) == set(TOOLS) | {NAME}
            c.call("plugin.miss_in.count_blocks", {"path": DOC}, "unsupported")
            assert c.call(NAME, {"path": DOC})["block_count"] == 26
        rejected = {r["manifest"]: r for r in errors(log)}
    assert len(rejected) == len(cases) + 2
    for plugin_id, _, _, code in cases:
        r = rejected[plugin_id + ".json"]
        assert (r["plugin_id"], r["tool"], r["reason"]) == (plugin_id, f"plugin.{plugin_id}.broken", code)
    assert rejected["malformed.json"]["reason"] == "invalid_json"
    assert rejected["oversized.json"]["reason"] == "manifest_too_large"


def duplicates(binary, root):
    install(root, manifest())
    d = manifest("dupe")
    install(root, d, "a.json")
    install(root, d, "z.json")
    d = manifest("repeat")
    d["tools"] *= 2
    install(root, d)
    with tempfile.TemporaryFile("w+") as log:
        with client(binary, root, stderr=log) as c:
            assert c.call("office_get_capabilities")["plugins"] == [INFO]
            assert set(definitions(c)) == set(TOOLS) | {NAME}
        assert [(r["manifest"], r["reason"]) for r in errors(log)] == [
            ("a.json", "duplicate_plugin"), ("z.json", "duplicate_plugin"), ("repeat.json", "duplicate_tool")
        ]


def canonical_hash(value):
    raw = json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode()
    return hashlib.sha256(raw).hexdigest()


def empty(binary, root):
    # Batch 19 extended workflow discovery. Keep the batch 11 capabilities and document metadata checks for the other fields.
    for make_folder in (False, True):
        if make_folder:
            (root / ".office-plugins").mkdir()
        with client(binary, root) as c:
            listing = c.request("tools/list", {})
            assert len(listing["tools"]) == 34
            assert canonical_hash(listing) == "3162739c238f7e5147176b873b744e4b30be51746a5986f834b95279fb427cac"
            cap = c.call("office_get_capabilities")
            assert cap.pop("actor")["kind"] == "human"
            assert cap.pop("workflow_graphs") == ["approval", "finalize", "signing", "approval_to_signing"]
            assert canonical_hash(cap) == "ce0f1a28db64142ee51e6cec00992a23ea96c2b761059e2540cb7ff23435ee02"
            meta = c.call("file_read_meta", {"path": DOC})
            assert canonical_hash(meta) == "be450f445532e2dfc3a09d86b290cf810b7a6705df710d1c812e212a408e7c9b"
            c.call(NAME, {"path": DOC}, "unsupported")


def restart(binary, root):
    install(root, manifest(), "z.json")
    def state(c):
        return c.request("tools/list", {}), c.call("office_get_capabilities")

    with client(binary, root) as c:
        first = state(c)
    with client(binary, root) as c:
        assert state(c) == first
        install(root, manifest("custom_stats"), "a.json")
        assert state(c) == first
    with client(binary, root) as c:
        assert [p["plugin_id"] for p in state(c)[1]["plugins"]] == ["custom_stats", "document_stats"]
        assert c.call("plugin.custom_stats.count_blocks", {"path": DOC}) == c.call(NAME, {"path": DOC})


def auditing(binary, root):
    # Use only the nested copy so the ID lookup has exactly one match.
    (root / DOC).unlink()
    h = Harness(binary, root)
    install(root, manifest())
    args = {"path": "team/" + DOC}
    with h.stack:
        result = h.call(A, NAME, args)
        h.call(A, NAME, {"path": BOOK}, "unsupported")
        h.call(A, NAME, {"path": "unavailable.jmd"}, "not_found")
        h.call(A, NAME, {"actor": "user:spoof"}, "validation_failed")
        h.call(OUTSIDER, NAME, args, "permission_denied")
        assert h.call(A, "file_read_meta", args)["revision"] == result["revision"] == 1
    rows = audit(root)
    assert [(r["actor"]["id"], r["ok"], r["status"]) for r in rows] == [
        (A, True, "success"), (A, False, "unsupported"), (A, False, "not_found"),
        (A, False, "validation_failed"), (OUTSIDER, False, "permission_denied"),
    ]
    assert all(r["plugin_actor"] == "plugin:document_stats" and r["tool"] == NAME and r["timestamp"]
               and r["actor"]["kind"] == "human" and not r["confirmed"] for r in rows)
    assert rows[0]["before_content_hash"] == rows[0]["after_content_hash"] == result["content_hash"]
    assert rows[0]["document_id"] == result["document_id"] and rows[0]["before_revision"] == rows[0]["after_revision"] == 1
    assert rows[-1]["document_id"] is None
    assert all(len(r["arguments"]["sha256"]) == 64 for r in rows)
    assert "user:spoof" not in json.dumps(rows) and h.doc.read_bytes() == h.raw


def failures(binary, root):
    install(root, manifest())
    bad = manifest("narrow")
    bad["tools"][0]["outputSchema"]["properties"]["block_count"] = {"const": 0}
    install(root, bad)
    with tempfile.TemporaryFile("w+") as log:
        with client(binary, root, stderr=log) as c:
            error = c.call("plugin.narrow.count_blocks", {"path": DOC}, "validation_failed")["error"]
            assert error["details"]["issues"][0]["location"] == "/outputSchema" and not error["retryable"]
            with sqlite3.connect(root / ".office-state.sqlite3") as db:
                db.execute("CREATE TRIGGER stop_audit BEFORE INSERT ON audit BEGIN SELECT RAISE(ABORT, 'journal unavailable'); END")
            error = c.call(NAME, {"path": DOC}, "validation_failed")["error"]
            assert "journal unavailable" in error["message"]
            with sqlite3.connect(root / ".office-state.sqlite3") as db:
                db.execute("DROP TRIGGER stop_audit")
            assert c.call(NAME, {"path": DOC})["block_count"] == 26
        fallback, = errors(log)
    assert fallback["event"] == "plugin_audit_unavailable"
    assert fallback["entry"]["tool"] == NAME and not fallback["entry"]["ok"] and fallback["entry"]["actor"]["id"]
    assert [r["status"] for r in audit(root)] == ["validation_failed", "success"]


if __name__ == "__main__":
    scenario, binary = sys.argv[1:]
    with tempfile.TemporaryDirectory() as folder:
        workspace = Path(folder)
        for filename in (DOC, BOOK):
            shutil.copy2(FIXTURES / filename, workspace)
        globals()[scenario](binary, workspace)
