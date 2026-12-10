"""Exercise publication and recovery through the shipped MCP in temporary workspaces."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
from pathlib import Path
import json
import shutil
import sqlite3
import sys
import tempfile

sys.dont_write_bytecode = True
from plugin_registry_stdio import DB, REGISTER, REMOVE, declaration, empty, preview, request, stage, view
from plugin_stdio import NAME, errors, install, manifest
from stdio import DOC, FIXTURES, GOLDEN, TOOLS, client
from workflow_stdio import A, AGENT, OWNER, SERVICE, Harness


def stored_rows(h):
    with closing(sqlite3.connect(h.root / DB)) as db:
        return db.execute("SELECT id,manifest,generation,source FROM plugins ORDER BY id").fetchall()


def replace_manifest(h, plugin_id, raw):
    with closing(sqlite3.connect(h.root / DB)) as db, db:
        assert db.execute("UPDATE plugins SET manifest=? WHERE id=?", (raw, plugin_id)).rowcount == 1


def confirm_args(c, plugin_id):
    reply = request(c, REMOVE, {"plugin_id": plugin_id}, "confirmation_required")
    assert reply["diff"]["plugin_id"] == plugin_id and reply["diff"]["after"] == []
    assert reply["summary"] and 0 < reply["expires_in"] <= 600
    return reply, {"plugin_id": plugin_id, "confirmation_token": reply["confirmation_token"]}


def registered(h):
    c = h.session(OWNER)
    request(c, REGISTER, stage(h, declaration("N-m_9", "Outline")))
    before = view(c)
    rows = stored_rows(h)
    assert set(before[0]) == set(TOOLS) | {"plugin.N-m_9.Outline"}
    assert before[1]["plugins"][0]["plugin_id"] == "N-m_9"
    attempted = request(c, REGISTER, stage(h, declaration("n-m_9", "outline")),
                        "validation_failed", "duplicate_plugin")
    assert attempted["error"]["details"]["plugin_id"] == "n-m_9"
    d = declaration("Other", "Outline")
    d["tools"] += declaration("Other", "outline")["tools"]
    attempted = request(c, REGISTER, stage(h, d), "validation_failed", "duplicate_tool")
    assert attempted["error"]["details"]["tool"] == "plugin.Other.outline"
    assert view(c) == before and stored_rows(h) == rows
    request(c, REMOVE, {"plugin_id": "n-m_9"}, "not_found")
    request(c, REMOVE, preview(c, "N-m_9"))
    request(c, REGISTER, stage(h, declaration("n-m_9")))
    assert set(view(c)[0]) == set(TOOLS) | {"plugin.n-m_9.outline"}


def concurrent(h):
    sessions = [h.session(OWNER), h.session(A)]
    ids = ["Race", "rACE"]
    args = [stage(h, declaration(i), i + ".json") for i in ids]
    with ThreadPoolExecutor(max_workers=2) as pool:
        replies = list(pool.map(lambda c, a: c.request(REGISTER, a), sessions, args))
    try:
        assert sorted(r["ok"] for r in replies) == [False, True]
        assert next(r for r in replies if not r["ok"])["error"]["details"]["reason"] == "duplicate_plugin"
        winner = next(r["plugin_id"] for r in replies if r["ok"])
        assert [row[0] for row in stored_rows(h)] == [winner]
        for c in sessions:
            tools, cap = view(c)
            assert set(tools) == set(TOOLS) | {f"plugin.{winner}.outline"}
            assert [p["plugin_id"] for p in cap["plugins"]] == [winner] and "plugins_quarantined" not in cap
    except Exception:
        print(json.dumps(dict(zip(ids, replies)), ensure_ascii=False), file=sys.stderr)
        raise


def both_sources(h):
    c = h.session(OWNER)
    request(c, REGISTER, stage(h, declaration("Gallery")))
    before, rows = view(c), stored_rows(h)
    install(h.root, manifest("gallery"))
    with tempfile.TemporaryFile("w+") as log, client(h.binary, h.root, token=h.tokens[OWNER], stderr=log) as other:
        assert view(other) == before and stored_rows(h) == rows
        assert [(e["plugin_id"], e["reason"]) for e in errors(log)] == [("gallery", "duplicate_plugin")]
    install(h.root, manifest("Chart"))
    with client(h.binary, h.root, token=h.tokens[A]) as other:
        before, rows = view(other), stored_rows(h)
        assert set(before[0]) == set(TOOLS) | {"plugin.Gallery.outline", "plugin.Chart.count_blocks"}
        request(other, REGISTER, stage(h, declaration("cHART")), "validation_failed", "duplicate_plugin")
        assert view(other) == before and stored_rows(h) == rows


def bundled_files(h):
    install(h.root, manifest("Seq"), "first.json")
    install(h.root, manifest("sEq"), "second.json")
    d = manifest("Local")
    d["tools"].append({**d["tools"][0], "name": "plugin.Local.Count_Blocks"})
    install(h.root, d)
    with tempfile.TemporaryFile("w+") as log, client(h.binary, h.root, token=h.tokens[OWNER], stderr=log) as c:
        assert set(view(c)[0]) == set(TOOLS)
        assert {e["plugin_id"]: e["reason"] for e in errors(log)} == {
            "Seq": "duplicate_plugin", "sEq": "duplicate_plugin", "Local": "duplicate_tool",
        }
    install(h.root, manifest("Meter"), "meter.json")
    c = h.session(OWNER)
    before = view(c)
    assert set(before[0]) == set(TOOLS) | {"plugin.Meter.count_blocks"}
    install(h.root, manifest("mETER"), "meter.json")
    with client(h.binary, h.root, token=h.tokens[OWNER]) as other:
        assert view(other) == before
        request(other, REMOVE, preview(other, "Meter"))
    with client(h.binary, h.root, token=h.tokens[OWNER]) as other:
        assert set(view(other)[0]) == set(TOOLS) and "plugins" not in view(other)[1]
        assert [(r[0], r[1], r[3]) for r in stored_rows(h)] == [("Meter", None, "meter.json")]


def quarantine(h):
    install(h.root, manifest())
    c = h.session(OWNER)
    healthy_tools, healthy_cap = view(c)
    assert set(healthy_tools) == set(TOOLS) | {NAME}
    d = declaration("Review", "zulu")
    d["tools"] += declaration("Review", "second")["tools"]
    request(c, REGISTER, stage(h, d))
    assert len(view(c)[0]) == 37
    prompt, old_token = confirm_args(c, "Review")
    assert prompt["diff"]["before"] == [tool["name"] for tool in d["tools"]]
    d["tools"][1]["inputSchema"] = {"type": "object", "required": 5}
    replace_manifest(h, "Review", json.dumps(d))
    rows = stored_rows(h)
    tools, cap = view(c)
    q, = cap.pop("plugins_quarantined")
    assert tools == healthy_tools and cap == healthy_cap
    assert (q["plugin_id"], q["tool"], q["reason"]) == ("Review", "plugin.Review.second", "invalid_schema")
    assert q["message"] and "conflicts_with" not in q
    args = {"path": "team/" + DOC}
    assert c.call("file_read_meta", args)["content_hash"] == "sha256:" + GOLDEN[DOC]
    assert c.call(NAME, args)["block_count"] == 26
    for tool in d["tools"]:
        c.call(tool["name"], {}, "unsupported")
    request(c, REGISTER, stage(h, declaration("REVIEW")), "validation_failed", "duplicate_plugin")
    request(c, REMOVE, old_token, "confirmation_mismatch")
    prompt, token = confirm_args(c, "Review")
    assert prompt["quarantine"] == q and prompt["diff"]["before"] == []
    for actor in (AGENT, SERVICE):
        other = h.session(actor)
        public, other_cap = view(other)
        assert public == healthy_tools and "plugins_quarantined" not in other_cap
        for a in ({"plugin_id": "Review"}, token):
            request(other, REMOVE, a, "permission_denied")
    with client(h.binary, h.root, token=h.tokens[A]) as other:
        assert view(other)[1]["plugins_quarantined"] == [q]
        request(other, REMOVE, token, "confirmation_mismatch")
    assert stored_rows(h) == rows
    request(c, REMOVE, token)
    assert view(c) == (healthy_tools, healthy_cap) and h.doc.read_bytes() == h.raw


def malformed(h):
    c = h.session(OWNER)
    baseline = view(c)
    case_only = declaration("Damaged", "outline")
    case_only["tools"] += declaration("Damaged", "Outline")["tools"]
    for raw, reason in [
        ("{", "invalid_json"),
        (bytes([255]), "invalid_json"),
        (json.dumps({**declaration("Damaged"), "tools": {}}), "invalid_manifest"),
        (json.dumps(declaration("Elsewhere")), "stored_id_mismatch"),
        (json.dumps(case_only), "duplicate_tool"),
    ]:
        request(c, REGISTER, stage(h, declaration("Damaged")))
        replace_manifest(h, "Damaged", raw)
        rows = stored_rows(h)
        with client(h.binary, h.root, token=h.tokens[OWNER]) as other:
            tools, cap = view(other)
            q, = cap.pop("plugins_quarantined")
            assert (tools, cap) == baseline and q["plugin_id"] == "Damaged" and q["reason"] == reason
            prompt, token = confirm_args(other, "Damaged")
            assert prompt["quarantine"] == q and prompt["diff"]["before"] == []
            assert stored_rows(h) == rows
            request(other, REMOVE, token)
        assert view(c) == baseline


def legacy(h):
    c = h.session(OWNER)
    baseline = view(c)
    request(c, REGISTER, stage(h, declaration("review")))
    with closing(sqlite3.connect(h.root / DB)) as db, db:
        for plugin_id in ("Review", "ReView", "REVIEW"):
            raw = "{" if plugin_id == "REVIEW" else json.dumps(declaration(plugin_id))
            db.execute("INSERT INTO plugins(id,manifest,generation) VALUES(?,?,?)", (plugin_id, raw, plugin_id))
    rows = stored_rows(h)
    tools, cap = view(c)
    assert set(tools) == set(TOOLS) | {"plugin.ReView.outline"}
    assert [p["plugin_id"] for p in cap["plugins"]] == ["ReView"]
    assert [(q["plugin_id"], q["reason"], q.get("conflicts_with")) for q in cap["plugins_quarantined"]] == [
        ("REVIEW", "invalid_json", None),
        ("Review", "duplicate_plugin", "ReView"),
        ("review", "duplicate_plugin", "ReView"),
    ]
    with client(h.binary, h.root, token=h.tokens[OWNER]) as other:
        assert view(other) == (tools, cap) and stored_rows(h) == rows
    request(c, REMOVE, {"plugin_id": "reVIEW"}, "not_found")
    prompt, first = confirm_args(c, "ReView")
    assert prompt["diff"]["becomes_public"] == "Review"
    prompt, shadow = confirm_args(c, "Review")
    assert prompt["quarantine"]["conflicts_with"] == "ReView" and prompt["diff"]["before"] == []
    request(c, REMOVE, {**shadow, "plugin_id": "ReView"}, "confirmation_mismatch")
    request(c, REMOVE, shadow)
    request(c, REMOVE, first, "confirmation_mismatch")
    _, stale = confirm_args(c, "review")
    prompt, first = confirm_args(c, "ReView")
    assert prompt["diff"]["becomes_public"] == "review"
    request(c, REMOVE, first)
    request(c, REMOVE, stale, "confirmation_mismatch")
    tools, cap = view(c)
    assert set(tools) == set(TOOLS) | {"plugin.review.outline"}
    assert [q["plugin_id"] for q in cap["plugins_quarantined"]] == ["REVIEW"]
    request(c, REMOVE, confirm_args(c, "REVIEW")[1])
    request(c, REMOVE, preview(c, "review"))
    assert view(c) == baseline


def empty_workspace(h):
    empty(h)  # Pins the public registry bytes, tools/list and capabilities before and after removal.
    c = h.session(OWNER)
    for name, digest in GOLDEN.items():
        if name != DOC:
            shutil.copyfile(FIXTURES / name, h.folder / name)
        assert c.call("file_read_meta", {"path": "team/" + name})["content_hash"] == "sha256:" + digest


if __name__ == "__main__":
    case, binary = sys.argv[1:]
    with tempfile.TemporaryDirectory() as root:
        h = Harness(binary, Path(root))
        with h.stack:
            globals()[case](h)
