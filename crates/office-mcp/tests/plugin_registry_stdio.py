"""Manage a workspace registry over authenticated connections to the real stdio binary."""

from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
from copy import deepcopy
from pathlib import Path
import hashlib
import json
import sqlite3
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
from plugin_stdio import INFO, NAME, canonical_hash, definitions, install, manifest
from stdio import ROOT, TOOLS, audit, client
from workflow_stdio import A, AGENT, OWNER, SERVICE, Harness

REGISTER = "office/plugins/register"
REMOVE = "office/plugins/unregister"
DB = ".office-plugin-registry.sqlite3"


def declaration(plugin="review", local="outline", write=False):
    schema = {"type": "object", "properties": {}, "additionalProperties": False}
    if write:
        schema.update(
            properties={"base_revision": {"type": "integer", "minimum": 1}}, required=["base_revision"]
        )
    return {
        "plugin_id": plugin,
        "version": "1.0",
        "tools": [
            {
                "name": f"plugin.{plugin}.{local}",
                "description": "合成の定義",
                "read_only": not write,
                "destructive": False,
                "inputSchema": schema,
                "outputSchema": {"type": "object"},
                "contract": {
                    "errors": "mcp",
                    "audit": "host",
                    "confirmation": "none",
                    "base_revision": "required" if write else "none",
                },
            }
        ],
    }


def stage(h, data, name="candidate.json"):
    folder = h.root / ".office-plugin-inbox"
    folder.mkdir(exist_ok=True)
    (folder / name).write_text(json.dumps(data, ensure_ascii=False), encoding="utf-8")
    return {"manifest": name}


def request(c, method, args, error=None, reason=None):
    reply = c.request(method, args)
    assert reply["ok"] is (error is None), reply
    if error:
        e = reply["error"]
        assert (
            e["code"] == error
            and e["message"]
            and type(e["retryable"]) is bool
            and isinstance(e["details"], dict)
        ), reply
        if reason:
            assert e["details"]["reason"] == reason, reply
    return reply


def view(c):
    return definitions(c), c.call("office_get_capabilities")


def preview(c, plugin_id):
    args = {"plugin_id": plugin_id}
    result = request(c, REMOVE, args, "confirmation_required")
    assert result["diff"]["before"] and result["diff"]["after"] == [] and result["summary"]
    assert 0 < result["expires_in"] <= 600
    return {**args, "confirmation_token": result["confirmation_token"]}


def publication(h):
    author, observer = h.session(OWNER), h.session(AGENT)
    d = declaration()
    d["tools"] += declaration(local="mark", write=True)["tools"]
    args = stage(h, d)
    assert "plugins" not in view(observer)[1]
    reply = request(author, REGISTER, args)
    names = sorted(t["name"] for t in d["tools"])
    assert reply == {"ok": True, "plugin_id": "review", "version": "1.0", "tools": names}
    tools, cap = view(observer)
    assert len(tools) == 36 and cap["tools"] == sorted(TOOLS)
    assert cap["plugins"] == [
        {"plugin_id": "review", "version": "1.0", "tools": names, "definition_only": names}
    ]
    for item in d["tools"]:
        name = item["name"]
        for key in ("description", "name", "inputSchema", "outputSchema"):
            assert tools[name][key] == item[key]
        assert tools[name]["annotations"]["readOnlyHint"] == item["read_only"]
        result = author.call(name, {} if item["read_only"] else {"base_revision": 1}, "unsupported")
        assert result["error"]["details"] == {"plugin_id": "review", "tool": name, "implemented": False}
    (h.root / ".office-plugin-inbox/candidate.json").unlink()
    author.interrupt()
    with client(h.binary, h.root, token=h.tokens[A]) as again:
        assert view(again)[0] == tools and view(again)[1]["plugins"] == cap["plugins"]
        assert h.doc.read_bytes() == h.raw
    rows = audit(h.root)
    assert [r["status"] for r in rows] == ["unsupported"] * 2
    assert all(r["actor"]["id"] == OWNER and r["plugin_actor"] == "plugin:review" and not r["ok"] for r in rows)
    print("published", len(tools), "core", len(cap["tools"]), "definition_only", names, "audited", len(rows))


def namespaces(h):
    c = h.session(OWNER)
    before = view(c)
    prefixes = ("office_", "doc_", "sheet_", "slides_", "file_", "workflow_", "signing_", "search_")
    count = 0
    for prefix in prefixes:
        for owner, name, code in (
            ("a", prefix + "custom", "reserved_namespace"),
            ("a", "plugin.a." + prefix + "custom", "reserved_namespace"),
            (prefix + "owner", "plugin." + prefix + "owner.test", "invalid_plugin_id"),
        ):
            d = declaration(owner)
            d["tools"][0]["name"] = name
            request(c, REGISTER, stage(h, d), "validation_failed", code)
            count += 1
    for owner, name, code in (
        ("", "plugin..x", "invalid_plugin_id"),
        ("方", "plugin.方.x", "invalid_plugin_id"),
        ("x" * 33, "plugin." + "x" * 33 + ".x", "invalid_plugin_id"),
        ("a", "plugin.b.outline", "invalid_tool_name"),
        ("a", "plugin.a.a.b", "invalid_tool_name"),
        ("a", "plugin.a.", "invalid_tool_name"),
        ("a", "plugin.a." + "y" * 33, "invalid_tool_name"),
        ("a", "plugin.a.空", "invalid_tool_name"),
        ("a", "plugin.a.ab/c", "invalid_tool_name"),
    ):
        d = declaration(owner)
        d["tools"][0]["name"] = name
        request(c, REGISTER, stage(h, d), "validation_failed", code)
        count += 1
    assert view(c) == before
    request(c, REGISTER, stage(h, declaration("A9-_" * 8, "b0-_" * 8)))
    print("rejected names", count, "accepted component lengths", 32, 32)


def contracts(h):
    c = h.session(OWNER)
    before = view(c)

    def reject(d, reason):
        request(c, REGISTER, stage(h, d), "validation_failed", reason)
        assert view(c) == before

    for key, value in (
        ("errors", "text"),
        ("audit", "optional"),
        ("confirmation", "two_step"),
        ("base_revision", "required"),
    ):
        d = declaration()
        d["tools"][0]["contract"][key] = value
        reject(
            d,
            {
                "errors": "invalid_contract",
                "audit": "invalid_contract",
                "confirmation": "invalid_confirmation",
                "base_revision": "invalid_base_revision",
            }[key],
        )
    d = declaration(write=True)
    tool = d["tools"][0]
    tool["destructive"] = True
    reject(d, "invalid_confirmation")
    tool["contract"]["confirmation"] = "two_step"
    reject(d, "confirmation_unavailable")
    for bad in ({}, {"type": "integer"}, {"type": "integer", "minimum": 0}, {"type": "string"}):
        d = declaration(write=True)
        d["tools"][0]["inputSchema"]["properties"]["base_revision"] = bad
        reject(d, "invalid_base_revision")
    d = declaration(write=True)
    d["tools"][0]["inputSchema"].pop("required")
    reject(d, "invalid_base_revision")
    d = declaration()
    d["tools"][0]["inputSchema"]["required"] = ["base_revision"]
    reject(d, "invalid_base_revision")
    d = declaration()
    del d["tools"][0]["contract"]
    reject(d, "missing_contract")
    d = declaration()
    d["tools"][0]["implementation"] = "external_program"
    reject(d, "unknown_implementation")


def collisions(h):
    c = h.session(OWNER)
    request(c, REGISTER, stage(h, declaration()))
    before = view(c)

    def reject(d, reason):
        request(c, REGISTER, stage(h, d), "validation_failed", reason)
        assert view(c) == before

    d = declaration()
    d["version"] = "2.0"
    reject(d, "duplicate_plugin")
    for name in ("doc_get", "validate_form", "file_delete"):
        d = declaration("two")
        d["tools"] += [{**d["tools"][0], "name": name}]
        reject(d, "core_collision")
    d = declaration("two")
    d["tools"] *= 2
    reject(d, "duplicate_tool")
    for field in ("plugin_id", "version", "tools"):
        d = declaration("two")
        del d[field]
        reject(d, "invalid_manifest")
    for field in ("description", "read_only", "destructive", "inputSchema", "outputSchema"):
        d = declaration("two")
        tool = deepcopy(d["tools"][0])
        tool["name"] = "plugin.two.next"
        del tool[field]
        d["tools"].append(tool)
        reject(
            d,
            {"inputSchema": "missing_input_schema", "outputSchema": "missing_output_schema"}.get(
                field, "invalid_tool"
            ),
        )
    install(h.root, manifest("review"))
    with (
        tempfile.TemporaryFile("w+") as log,
        client(h.binary, h.root, token=h.tokens[OWNER], stderr=log) as other,
    ):
        assert view(other) == before
        log.seek(0)
        assert any(json.loads(line)["reason"] == "duplicate_plugin" for line in log)


def authority(h):
    install(h.root, manifest())
    args = stage(h, declaration())
    for who in (AGENT, SERVICE):
        c = h.session(who)
        assert "plugins" not in view(c)[1]
        for method, body in (
            (REGISTER, args),
            (REGISTER, {"manifest": "missing.json", "actor": OWNER}),
            (REMOVE, {"plugin_id": "review"}),
        ):
            request(c, method, body, "permission_denied")
    owner = h.session(OWNER)
    assert view(owner)[1]["plugins"] == [INFO]
    assert h.session(AGENT).call("office_get_capabilities")["plugins"] == [INFO]
    request(owner, REGISTER, args)
    token = preview(owner, "review")
    before = view(owner)
    request(h.session(A), REMOVE, token, "confirmation_mismatch")
    for who in (AGENT, SERVICE):
        request(h.session(who), REMOVE, token, "permission_denied")
    assert view(owner) == before
    request(owner, REMOVE, token)
    request(owner, REGISTER, args)
    request(owner, REMOVE, token, "confirmation_mismatch")
    request(owner, REMOVE, preview(owner, "review"))
    request(owner, REMOVE, preview(owner, "document_stats"))
    with client(h.binary, h.root, token=h.tokens[A]) as new:
        assert "plugins" not in view(new)[1] and NAME not in definitions(new)
    # A human reuses a deployment filename for a different bundled plugin.
    install(h.root, manifest("replacement"), "document_stats.json")
    with client(h.binary, h.root, token=h.tokens[A]) as new:
        assert [p["plugin_id"] for p in view(new)[1]["plugins"]] == ["replacement"]
    install(h.root, manifest("renamed"), "document_stats.json")
    with client(h.binary, h.root, token=h.tokens[A]) as new:
        assert [p["plugin_id"] for p in view(new)[1]["plugins"]] == ["renamed"]
    print("denied agent/service registration and removal, confirmed removals persisted")


def empty(h):
    c = h.session(OWNER)
    # Batch 82 extends the schemas of four existing tools for registered templates.
    raw = subprocess.check_output([h.binary, "--print-registry"])
    assert raw == (ROOT / "docs/schemas/mcp-tools.json").read_bytes() and len(raw) == 94719
    assert hashlib.sha256(raw).hexdigest() == "2bdd09953f9866ac3244719d7ebd8ff5dcbfaa172314328381f71090fec7fa3e"

    def check():
        assert (
            canonical_hash(c.request("tools/list", {}))
            == "633b596e64a5d48660e3adec8049c6336ce214e689e0a6eed3bdae07ba4ae1b4"
        )
        assert (
            canonical_hash(c.call("office_get_capabilities"))
            == "18299a90a48b11851872075216c71096e1ce7573f7d5b45b71efdab4013922f1"
        )
        assert len(definitions(c)) == 34

    check()
    assert not (h.root / DB).exists()
    args = stage(h, declaration())
    check()
    request(c, REGISTER, args)
    request(c, REMOVE, preview(c, "review"))
    check()


def concurrent(h):
    owner, other = h.session(OWNER), h.session(A)
    args = stage(h, declaration())
    with ThreadPoolExecutor(max_workers=2) as pool:
        replies = list(pool.map(lambda c: c.request(REGISTER, args), [owner, other]))
    assert sorted(r["ok"] for r in replies) == [False, True]
    assert next(r for r in replies if not r["ok"])["error"]["details"]["reason"] == "duplicate_plugin"
    before = view(owner)
    token = preview(owner, "review")
    with closing(sqlite3.connect(h.root / DB)) as db:
        db.execute(
            "CREATE TRIGGER audit_failure BEFORE INSERT ON audit BEGIN SELECT RAISE(ABORT,'audit unavailable'); END"
        )
        request(owner, REMOVE, token, "validation_failed")
        request(other, REGISTER, stage(h, declaration("another")), "validation_failed")
        assert view(owner) == before
        db.execute("DROP TRIGGER audit_failure")
        # A failure after removing the manifest rolls the change back while
        # committing the refusal audit. The same confirmation remains usable.
        db.execute(
            "CREATE TRIGGER consume_failure BEFORE DELETE ON confirmations BEGIN SELECT RAISE(ABORT,'cannot consume'); END"
        )
        request(owner, REMOVE, token, "validation_failed")
        assert view(owner) == before
        db.execute("DROP TRIGGER consume_failure")
        request(owner, REMOVE, token)
        log = [json.loads(row[0]) for row in db.execute("SELECT entry FROM audit ORDER BY seq")]
        assert [r["ok"] for r in log] == [True, False, False, False, True]
        assert log[-1]["confirmed"] and log[-1]["actor"]["id"] == OWNER
        assert not any(h.tokens[actor] in json.dumps(log) for actor in h.tokens)
        assert token["confirmation_token"] not in json.dumps(log)
    assert "plugins" not in view(other)[1]
    print("simultaneous registration", [r["ok"] for r in replies], "committed audit rows", len(log))


def local_files(h):
    c = h.session(OWNER)
    before = view(c)
    args = stage(h, declaration())
    folder = h.root / ".office-plugin-inbox"
    for path in (
        "../candidate.json",
        str(folder / "candidate.json"),
        "file:///candidate.json",
        "https://example.invalid/candidate.json",
        "sub/candidate.json",
        ".hidden.json",
        "candidate.txt",
    ):
        request(c, REGISTER, {"manifest": path}, "validation_failed", "invalid_arguments")
    (folder / "alias.json").symlink_to(folder / "candidate.json")
    request(c, REGISTER, {"manifest": "alias.json"}, "validation_failed", "manifest_read_error")
    (folder / "big.json").write_bytes(b" " * (256 * 1024 + 1))
    request(c, REGISTER, {"manifest": "big.json"}, "validation_failed", "manifest_too_large")
    d = declaration()
    d["tools"][0]["inputSchema"]["properties"]["value"] = {"$ref": "https://example.invalid/schema"}
    request(c, REGISTER, stage(h, d), "validation_failed", "invalid_schema")
    moved = h.root / "saved-inbox"
    folder.rename(moved)
    folder.symlink_to(moved, target_is_directory=True)
    request(c, REGISTER, args, "validation_failed", "manifest_read_error")
    assert view(c) == before


if __name__ == "__main__":
    name, binary = sys.argv[1:]
    with tempfile.TemporaryDirectory() as root:
        h = Harness(binary, Path(root))
        with h.stack:
            globals()[name](h)
