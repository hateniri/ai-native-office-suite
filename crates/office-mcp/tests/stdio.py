"""Exercise the shipped MCP executable as a JSON-RPC stdio client."""
import concurrent.futures
import contextlib
import json
from pathlib import Path
import shutil
import sqlite3
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[3]
FIXTURES = ROOT / "tests/fixtures"
TOOLS = dict.fromkeys("""
    office_get_capabilities file_list file_read_meta doc_get_outline doc_get
    sheet_list_sheets sheet_get_table sheet_get_range slides_get search_in_document
    doc_insert_block doc_update_block doc_replace_text doc_move_block doc_delete_block
    doc_update_meta sheet_append_rows sheet_update_rows sheet_set_cell sheet_delete_rows
""".split())
DOC, BOOK, DECK = "weekly-report.jmd", "invoice.jsheet", "proposal.jslide"
GOLDEN = {
    DOC: "18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110",
    BOOK: "9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff",
    DECK: "bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b",
}


class Client:
    def __init__(self, binary, root):
        self.p = subprocess.Popen([binary, "--workspace", root], stdin=subprocess.PIPE,
                                  stdout=subprocess.PIPE, encoding="utf-8")
        self.i = 0
        hello = self.request("initialize", {"protocolVersion": "2025-11-25", "capabilities": {},
                             "clientInfo": {"name": "office-integration", "version": "1"}})
        assert hello["protocolVersion"] == "2025-11-25"
        assert hello["serverInfo"]["name"] == "office-mcp" and "tools" in hello["capabilities"]
        self.send({"method": "notifications/initialized"})

    def send(self, message):
        self.p.stdin.write(json.dumps({"jsonrpc": "2.0", **message}, ensure_ascii=False) + "\n")
        self.p.stdin.flush()

    def request(self, method, params):
        self.i += 1
        self.send({"id": self.i, "method": method, "params": params})
        response = json.loads(self.p.stdout.readline())
        assert response.get("id") == self.i and "result" in response, response
        return response["result"]

    def call(self, name, args=None, error=None):
        result = self.request("tools/call", {"name": name, "arguments": args or {}})
        v = result["structuredContent"]
        assert json.loads(result["content"][0]["text"]) == v
        assert v["ok"] is (error is None) and result["isError"] is (error is not None), (name, v)
        if error:
            assert v["error"]["code"] == error, v
        return v

    def close(self):
        self.p.stdin.close()
        assert self.p.wait(timeout=15) == 0


@contextlib.contextmanager
def client(binary, root):
    c = Client(binary, root)
    try:
        yield c
    finally:
        c.close()


def inspect(path):
    # cargo test -p office-mcp works without previously installing office-inspect.
    data = subprocess.check_output(["cargo", "run", "--quiet", "--locked", "-p", "office-inspect",
                                    "--", path], cwd=ROOT, text=True)
    return next(s.removeprefix("content_hash: ") for s in data.splitlines()
                if s.startswith("content_hash: "))


def check_save(path, result, revision):
    assert result["revision"] == revision
    assert result["content_hash"] == inspect(path), result


def audit(root):
    with sqlite3.connect(root / ".office-state.sqlite3") as db:
        return [json.loads(r[0]) for r in db.execute("SELECT entry FROM audit ORDER BY seq")]


def discovery(binary, root):
    before = {n: (root / n).read_bytes() for n in GOLDEN}
    with client(binary, root) as c:
        state = root / ".office-state.sqlite3"
        index_before = state.read_bytes(), state.stat().st_mtime_ns
        tools = c.request("tools/list", {})["tools"]
        assert {t["name"] for t in tools} == TOOLS.keys()
        registry = json.loads((ROOT / "docs/schemas/mcp-tools.json").read_bytes())
        definitions = {t["name"]: t for t in registry["tools"] if t["x_implemented"]}
        for tool in tools:
            original = definitions[tool["name"]]
            for k in ("description", "inputSchema", "annotations"):
                assert tool[k] == original[k]
        cap = c.call("office_get_capabilities")
        assert set(cap["tools"]) == TOOLS.keys()
        assert cap["features"] == dict(workflow=False, signing=False, forms=False, sheet_evaluation=False)
        assert cap["limits"]["max_limit"] == 200 and cap["limits"]["max_batch"] == 1000
        page = c.call("file_list", {"limit": 1})
        rest = c.call("file_list", {"cursor": page["next_cursor"]})
        entries = page["entries"] + rest["entries"]
        assert [e["path"] for e in entries] == sorted(GOLDEN) and rest["next_cursor"] is None
        for e in entries:
            meta = c.call("file_read_meta", {"document_id": e["document_id"], "path": "../unused"})
            assert meta["revision"] == 1 and meta["content_hash"] == "sha256:" + GOLDEN[e["path"]]
            assert meta["content_hash"] == inspect(root / e["path"]) and meta["meta"]["title"]
        args = {"path": DOC}
        outline = c.call("doc_get_outline", args)["outline"]
        assert outline[0]["title"] == "点検アプリの進捗"
        second = outline[0]["children"][0]
        assert second["title"] == "次週の作業"
        whole = c.call("doc_get", args)["blocks"]
        selected = c.call("doc_get", {**args, "range": {"heading_id": second["id"]}, "format": "text"})
        assert "次週の作業" in selected["text"] and "点検アプリの進捗" not in selected["text"]
        assert c.call("doc_get", {**args, "range": {"block_id": whole[0]["id"]}})["blocks"] == whole[:1]
        sheets = c.call("sheet_list_sheets", {"path": BOOK})["sheets"]
        assert [s["kind"] for s in sheets] == ["table", "layout"]
        args = {"path": BOOK, "sheet": sheets[0]["id"]}
        table = c.call("sheet_get_table", {**args, "limit": 1})
        nxt = c.call("sheet_get_table", {**args, "cursor": table["next_cursor"]})
        assert table["rows"][0]["id"] != nxt["rows"][0]["id"] and len(table["columns"]) == 5
        prices = table["columns"][2]["id"]
        sorted_rows = c.call("sheet_get_table", {**args, "sort": [{"column": "単価", "direction": "asc"}]})["rows"]
        assert [r["cells"][prices] for r in sorted_rows] == [18400, 120000]
        filtered = c.call("sheet_get_table", {**args, "filter": {"品目": "交通費"}})
        assert filtered["rows"] == sorted_rows[:1]
        c.call("sheet_get_table", {**args, "values": "computed"}, "unsupported")
        cells = c.call("sheet_get_range", {"path": BOOK, "sheet": "請求書", "range": "a1:A3"})["cells"]
        assert [v["ref"] for v in cells] == ["A1", "A3"] and cells[1]["value"] == "= SUM(明細.金額)"
        slides = c.call("slides_get", {"path": DECK})["slides"]
        assert len(slides) == 2 and slides[0]["notes"] and slides[0]["notes_blocks"]
        assert c.call("slides_get", {"path": DECK, "slide_ids": [slides[1]["id"]]})["slides"] == slides[1:]
        for path, query in [(DOC, "てんけん"), (BOOK, "交通費"), (DECK, "改善案")]:
            assert c.call("search_in_document", {"path": path, "query": query})["hits"]
        assert not audit(root)
        assert (state.read_bytes(), state.stat().st_mtime_ns) == index_before
    assert {n: (root / n).read_bytes() for n in GOLDEN} == before


def document_changes(binary, root):
    p = root / DOC
    a = {"path": DOC}
    secret = "非公開の試験文面"
    with client(binary, root) as c:
        orig = c.call("doc_get", a)["blocks"]
        put = {**a, "position": {"after_block_id": orig[0]["id"]},
               "block": {"type": "paragraph", "content": [{"t": "text", "text": secret}]},
               "base_revision": 1, "idempotency_key": "insert-once"}
        added = c.call("doc_insert_block", put)
        check_save(p, added, 2)
        assert c.call("doc_insert_block", put) == added
        bid = added["new_block_id"]
        changed = c.call("doc_update_block", {**a, "block_id": bid, "base_revision": 2,
                         "block": {"type": "paragraph", "content": [{"t": "text", "text": secret + "甲"}]}})
        check_save(p, changed, 3)
        changed = c.call("doc_replace_text", {**a, "find": "甲", "replace": "乙",
                         "base_revision": 3, "scope": {"block_id": bid}})
        assert changed["replaced_count"] == 1
        check_save(p, changed, 4)
        changed = c.call("doc_move_block", {**a, "block_id": bid, "new_position": {"index": 0}, "base_revision": 4})
        check_save(p, changed, 5)
        assert c.call("doc_get", a)["blocks"][0]["id"] == bid
        changed = c.call("doc_update_meta", {**a, "meta": {"title": "変更後", "ai_notes": secret}, "base_revision": 5})
        check_save(p, changed, 6)
        assert c.call("file_read_meta", a)["meta"]["title"] == "変更後"
        base = p.read_bytes()
        args = {**a, "block_id": bid, "base_revision": 6, "idempotency_key": "delete-once"}
        preview = c.call("doc_delete_block", args, "confirmation_required")
        assert preview["expires_in"] == 600 and preview["diff"]["block"]["id"] == bid and preview["summary"]
        assert c.call("doc_delete_block", args, "confirmation_required")["confirmation_token"] == preview["confirmation_token"]
        confirm = {**args, "confirmation_token": preview["confirmation_token"]}
        c.call("doc_delete_block", {**confirm, "block_id": orig[0]["id"]}, "confirmation_mismatch")
        c.call("doc_delete_block", {**confirm, "idempotency_key": "another"}, "confirmation_mismatch")
        with client(binary, root) as other_session:
            other_session.call("doc_delete_block", confirm, "confirmation_mismatch")
        assert p.read_bytes() == base
        deleted = c.call("doc_delete_block", confirm)
        check_save(p, deleted, 7)
        assert c.call("doc_get", a)["blocks"] == orig
        assert c.call("doc_delete_block", confirm) == deleted
    with client(binary, root) as restarted:
        assert restarted.call("doc_insert_block", put) == added
        assert restarted.call("doc_delete_block", confirm) == deleted
        assert restarted.call("file_read_meta", a)["revision"] == 7
        restarted.call("doc_insert_block", {**put, "position": {}}, "validation_failed")
    logs = audit(root)
    assert secret not in json.dumps(logs, ensure_ascii=False)
    assert preview["confirmation_token"] not in json.dumps(logs)
    applied = [r for r in logs if r["status"] == "applied"]
    assert len(applied) == 6 and applied[-1]["confirmed"] and applied[-1]["confirmed_by"] == applied[-1]["actor"]["id"]
    for rev, entry in enumerate(applied, 1):
        assert entry["before_revision"] == rev and entry["after_revision"] == rev + 1
        assert entry["before_content_hash"].startswith("sha256:") and entry["timestamp"]
        assert entry["actor"]["kind"] == "human" and entry["arguments"]["sha256"]
    with sqlite3.connect(root / ".office-state.sqlite3") as db:
        trash = [json.loads(s) for (s,) in db.execute("SELECT removed FROM trash")]
        assert len(trash) == 1 and trash[0]["block"]["content"][0]["text"] == secret + "乙"


def sheet_changes(binary, root):
    p = root / BOOK
    a = {"path": BOOK, "sheet": "明細"}
    with client(binary, root) as c:
        initial = c.call("sheet_get_table", a)
        key = initial["columns"][0]["id"]
        args = {**a, "base_revision": 1, "rows": [{"品目": "追試", "数量": 3}, {key: "追試二", "数量": 2}],
                "idempotency_key": "append-once"}
        appended = c.call("sheet_append_rows", args)
        assert len(appended["row_ids"]) == appended["appended_count"] == 2
        check_save(p, appended, 2)
        assert c.call("sheet_append_rows", args) == appended
        r1, r2 = appended["row_ids"]
        updates = [{"row_id": r1, "cells": {"数量": 12}}, {"row_id": r2, "cells": {"品目": "更新二"}}]
        before = p.read_bytes()
        c.call("sheet_update_rows", {**a, "updates": [updates[0], {"row_id": r2, "cells": {"数量": "bad"}}],
               "base_revision": 2}, "validation_failed")
        c.call("sheet_update_rows", {**a, "updates": [{"row_id": r1, "cells": {"金額": 123}}], "base_revision": 2}, "validation_failed")
        assert p.read_bytes() == before
        updated = c.call("sheet_update_rows", {**a, "updates": updates, "base_revision": 2})
        assert updated["updated_count"] == 2
        check_save(p, updated, 3)
        layout = {"path": BOOK, "sheet": "請求書"}
        changed = c.call("sheet_set_cell", {**layout, "ref": "a3", "value": 900719925474099312345678, "base_revision": 3})
        check_save(p, changed, 4)
        changed = c.call("sheet_set_cell", {**layout, "ref": "B2", "value": None, "base_revision": 4})
        check_save(p, changed, 5)
        after = c.call("sheet_get_range", {**layout, "range": "A1:B3"})["cells"]
        assert after[1]["value"] == 900719925474099312345678 and after[1]["format"] and after[2]["value"] is None
        delete = {**a, "row_ids": [r1, r2], "base_revision": 5}
        before = p.read_bytes()
        preview = c.call("sheet_delete_rows", delete, "confirmation_required")
        assert [v["row"]["id"] for v in preview["diff"]["rows"]] == [r1, r2]
        token = preview["confirmation_token"]
        c.call("sheet_delete_rows", {**delete, "confirmation_token": token, "row_ids": [r2]}, "confirmation_mismatch")
        c.call("doc_delete_block", {"path": DOC, "block_id": c.call("doc_get", {"path": DOC})["blocks"][0]["id"],
               "base_revision": 1, "confirmation_token": token}, "confirmation_mismatch")
        assert p.read_bytes() == before
        check_save(p, c.call("sheet_delete_rows", {**delete, "confirmation_token": token}), 6)
        assert c.call("sheet_get_table", a)["rows"] == initial["rows"]
        c.call("sheet_delete_rows", {**delete, "confirmation_token": token}, "confirmation_mismatch")


def conflicts(binary, root):
    p = root / DOC
    with client(binary, root) as first, client(binary, root) as second:
        args = {"path": DOC, "base_revision": 1}
        for c in (first, second):
            assert c.call("file_read_meta", {"path": DOC})["revision"] == 1
        def change(pair):
            c, title = pair
            return c.request("tools/call", {"name": "doc_update_meta",
                             "arguments": {**args, "meta": {"title": title}}})["structuredContent"]
        with concurrent.futures.ThreadPoolExecutor(2) as pool:
            results = list(pool.map(change, [(first, "第一案"), (second, "第二案")]))
        ok, = [v for v in results if v["ok"]]
        conflict, = [v["error"] for v in results if not v["ok"]]
        assert conflict["code"] == "revision_conflict" and conflict["retryable"]
        assert conflict["details"]["current_revision"] == 2
        check_save(p, ok, 2)
        external = p.read_bytes() + b"\n"
        p.write_bytes(external)
        stale = first.call("doc_update_meta", {"path": DOC, "base_revision": 2, "meta": {"title": "古い版"}}, "revision_conflict")
        assert stale["error"]["details"]["current_revision"] == 3 and p.read_bytes() == external
        assert second.call("file_read_meta", {"path": DOC})["revision"] == 3
    with client(binary, root) as restarted:
        assert restarted.call("file_read_meta", {"path": DOC})["revision"] == 3


def web_snapshots(binary, root):
    sys.path.insert(0, str(ROOT / "crates/office-web/tests"))
    sys.dont_write_bytecode = True
    import smoke
    exe = smoke.build_stdio()
    p = root / DOC
    with client(binary, root) as c:
        assert c.call("file_read_meta", {"path": DOC})["revision"] == 1
        view = json.loads(smoke.stdio(exe, p, "/api/document"))
        for title in ["Web初稿", "Web二稿"]:
            edit = {"block_id": view["blocks"][0]["id"], "inline_path": [0], "text": title}
            view = json.loads(smoke.stdio(exe, p, "/api/document", {"base_revision": view["revision"], "edits": [edit]}))
        before = p.read_bytes()
        stale = c.call("doc_update_meta", {"path": DOC, "base_revision": 1, "meta": {"title": "遅延"}}, "revision_conflict")
        assert stale["error"]["details"]["current_revision"] == 3 and p.read_bytes() == before
        updated = c.call("doc_update_meta", {"path": DOC, "base_revision": 3, "meta": {"title": "MCP変更"}})
        check_save(p, updated, 4)
        web = json.loads(smoke.stdio(exe, p, "/api/document"))
        assert web["header"]["title"] == "MCP変更" and web["content_hash"] == updated["content_hash"]
        assert web["revision"] != view["revision"]


def limits(binary, root):
    p = root / DOC
    front = p.read_text().split("\n---\n")[0]
    p.write_text(front + "\n---\n\n# 長文\n\n" + "長い本文" * 7000 + "\n\n# 終章\n\n最後の行\n")
    before = p.read_bytes()
    with client(binary, root) as c:
        a = {"path": DOC}
        report = c.call("doc_get", a, "validation_failed")
        assert "doc_get_outline" in report["error"]["message"]
        outline = c.call("doc_get_outline", {**a, "limit": 1})
        last = c.call("doc_get_outline", {**a, "cursor": outline["next_cursor"]})["outline"][0]
        assert "最後の行" in c.call("doc_get", {**a, "range": {"heading_id": last["id"]}, "format": "text"})["text"]
        assert p.read_bytes() == before
        t = {"path": BOOK, "sheet": "明細"}
        base = (root / BOOK).read_bytes()
        c.call("sheet_append_rows", {**t, "base_revision": 1, "rows": [{}] * 1001}, "validation_failed")
        c.call("sheet_get_table", {**t, "limit": 201}, "validation_failed")
        assert (root / BOOK).read_bytes() == base
        appended = c.call("sheet_append_rows", {**t, "base_revision": 1, "rows": [{"品目": str(i)} for i in range(201)]})
        check_save(root / BOOK, appended, 2)
        default = c.call("sheet_get_table", t)
        assert len(default["rows"]) == 50
        assert len(c.call("sheet_get_table", {**t, "limit": 200})["rows"]) == 200
        c.call("sheet_get_table", {**t, "cursor": "broken"}, "validation_failed")
        c.call("sheet_get_table", {**t, "cursor": default["next_cursor"], "filter": {"品目": "1"}}, "validation_failed")
        c.call("sheet_update_rows", {**t, "base_revision": 2,
               "updates": [{"row_id": appended["row_ids"][0], "cells": {"数量": 8}}]})
        c.call("sheet_get_table", {**t, "cursor": default["next_cursor"]}, "validation_failed")


def boundaries(binary, root):
    p = root / DOC
    before = p.read_bytes()
    with tempfile.TemporaryDirectory() as outside:
        foreign = Path(outside) / DOC
        shutil.copy2(p, foreign)
        (root / "link.jmd").symlink_to(foreign)
        with client(binary, root) as c:
            for path in ("../" + DOC, str(foreign), "link.jmd", ".office-state.sqlite3"):
                c.call("file_read_meta", {"path": path}, "permission_denied")
            assert "link.jmd" not in [e["path"] for e in c.call("file_list")["entries"]]
            a = {"path": DOC}
            c.call("doc_update_meta", {**a, "meta": {"title": "bad"}}, "validation_failed")
            c.call("doc_update_meta", {**a, "base_revision": 1, "meta": {"title": "bad"}, "actor": "admin"}, "validation_failed")
            c.call("file_read_meta", {}, "validation_failed")
            c.call("doc_get", {"path": BOOK}, "unsupported")
            broken = root / "broken.jsheet"
            broken.write_text('{"format":"jsheet",\n"format_version":')
            err = c.call("file_read_meta", {"path": broken.name}, "validation_failed")
            issue, = err["error"]["details"]["issues"]
            assert issue["location"] and issue["line"] >= 1 and issue["reason"]
            c.call("sheet_set_cell", {"path": BOOK, "sheet": "請求書", "ref": "A1", "base_revision": 1}, "validation_failed")
            c.call("sheet_set_cell", {"path": BOOK, "sheet": "請求書", "ref": "Z999", "value": 1, "base_revision": 1}, "validation_failed")
            assert p.read_bytes() == foreign.read_bytes() == before


if __name__ == "__main__":
    cases = {f.__name__: f for f in (discovery, document_changes, sheet_changes, conflicts, web_snapshots, limits, boundaries)}
    with tempfile.TemporaryDirectory(prefix="office-mcp-") as tmp:
        root = Path(tmp)
        for name in GOLDEN:
            shutil.copy2(FIXTURES / name, root / name)
        cases[sys.argv[1]](sys.argv[2], root)
        print(sys.argv[1], "passed")
