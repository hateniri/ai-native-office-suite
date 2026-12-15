"""Open, edit and save disposable documents with the local office-web HTTP API."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[3]
# Canonical digests before and after the single edit, followed by inspect's counts.
SAMPLES = {
    "weekly-report.jmd": ("開発チーム週次報告",
        "c7a21cc7a9bec37de6639f963d4a074768a692630d7034c83ff8bb9467f2d435",
        "cff61022fbc7482aab34abeeab72bdb4790fda05805fb163c9d87d68aea7d14a", ["blocks: 26"]),
    "invoice.jsheet": ("十一月分 点検業務請求書",
        "9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff",
        "16ab070b0413099655b921c3cdf4ed2bc2e5a6cc60b793b60ecec553b4a766fc", ["sheets: 2"]),
    "proposal.jslide": ("点検アプリ導入提案",
        "bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b",
        "07d3cbc9a13cbb7aa7bfc93de790ec3422e0861d3a27cc61a0f08067defeb096", ["slides: 2", "blocks: 2"]),
    "empty-notes.jslide": ("点検アプリ導入提案",
        "bb5f6725596eba2f5bfe2e6fde5256afcdd21e6aa7a15d3c109a0149256dc291",
        "95a3020318aedeec2e934d867ad5377153abfb9f767ea14ebdae5b84c8ad79c4", ["slides: 2", "blocks: 1"]),
}


def curl(url, data=None):
    args = ["curl", "--noproxy", "*", "--silent", "--show-error", "--max-time", "15",
            "--write-out", "\n%{http_code}"]
    if data is not None:
        args += ["--header", "Content-Type: application/json", "--data-binary", "@-"]
    res = subprocess.run(args + [url], input=json.dumps(data).encode() if data is not None else None,
                         capture_output=True, check=True)
    body, status = res.stdout.rsplit(b"\n", 1)
    assert status == b"200", (status, body)
    return body


def build_stdio():
    out = subprocess.check_output(["cargo", "build", "--locked", "-p", "office-web", "--example",
                                   "http_stdio", "--message-format=json"], cwd=ROOT, text=True)
    for item in map(json.loads, out.splitlines()):
        if item.get("target", {}).get("name") == "http_stdio" and item.get("executable"):
            return item["executable"]
    raise RuntimeError("missing http_stdio executable")


def stdio(executable, file, path, data=None):
    body = b"" if data is None else json.dumps(data).encode()
    method = "GET" if data is None else "POST"
    head = (f"{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:3000\r\n"
            f"Content-Type: application/json\r\nContent-Length: {len(body)}\r\n\r\n")
    wire = subprocess.check_output([executable, file], input=head.encode() + body)
    headers, result = wire.split(b"\r\n\r\n", 1)
    assert headers.startswith(b"HTTP/1.1 200 OK\r\n"), wire
    assert f"Content-Length: {len(result)}".encode() in headers.split(b"\r\n")
    return result


def one_edit(view):
    if view["format"] == "jsheet":
        table = view["sheets"][0]
        column = table["columns"][1]["id"]
        assert table["rows"][0]["cells"][column] == {"kind": "number", "value": "3"}
        assert table["columns"][4]["formula"] == "= 数量 * 単価"
        assert view["sheets"][1]["cells"][1]["value"]["value"] == "= SUM(明細.金額)"
        return {"sheet_id": table["id"], "target": {"kind": "table", "row_id": table["rows"][0]["id"],
                "column_id": column}, "value": {"kind": "number", "value": "4"}}
    if view["format"] == "jslide":
        block = view["slides"][0]["blocks"][0]["items"][0]
        text = "初週は三つの現場で試します。"
    else:
        block = view["blocks"][0]
        text = "点検アプリの進捗（確認済み）"
    return {"block_id": block["id"], "inline_path": [0], "text": text}


def verify(file, request):
    title, original_hash, changed_hash, counts = SAMPLES[file.name]
    assert 'id="document"' in request("/").decode()
    for path in ("/app.js", "/history.js", "/sheets.js", "/grid.js", "/slides.js", "/signing.js", "/dom.js", "/style.css"):
        assert request(path), path
    print("GET / and bundled assets 200")
    api = "/api/document"
    initial = json.loads(request(api))
    assert initial["header"]["title"] == title and initial["format"] == file.suffix[1:]
    assert initial["content_hash"] == "sha256:" + original_hash
    print("GET /api/document 200", title, initial["content_hash"])
    raw = file.read_bytes()
    saved = json.loads(request(api, {"base_revision": initial["revision"], "edits": []}))
    assert saved == initial and file.read_bytes() == raw
    print("POST unchanged 200", len(raw), "bytes, byte-identical, raw SHA-256", hashlib.sha256(raw).hexdigest())
    edit = one_edit(initial)
    changed = json.loads(request(api, {"base_revision": saved["revision"], "edits": [edit]}))
    assert changed["content_hash"] == "sha256:" + changed_hash
    assert len(changed["inverse"]) == 1 and changed["inverse"][0]
    reopened = json.loads(request(api))
    assert reopened["inverse"] == []
    assert changed["revision"] != saved["revision"] and dict(changed, inverse=[]) == reopened
    if changed["format"] == "jsheet":
        table = changed["sheets"][0]
        assert table["rows"][0]["cells"][edit["target"]["column_id"]] == edit["value"]
    elif changed["format"] == "jslide":
        assert changed["slides"][0]["blocks"][0]["items"][0]["content"][0]["text"] == edit["text"]
    else:
        assert changed["blocks"][0]["content"][0]["text"] == edit["text"]
    before = file.read_bytes()
    again = json.loads(request(api, {"base_revision": changed["revision"], "edits": []}))
    assert before == file.read_bytes() and again == reopened
    print("POST one edit 200", changed["content_hash"])
    print("POST unchanged after edit 200", len(before), "bytes, byte-identical")
    inspected = subprocess.check_output(["cargo", "run", "--quiet", "--locked", "-p", "office-inspect",
                                         "--", str(file)], cwd=ROOT, text=True).splitlines()
    assert "content_hash: " + changed["content_hash"] in inspected
    assert all(expected in inspected for expected in counts)
    print("\n".join(inspected))


def verify_tcp(file):
    proc = subprocess.Popen(["cargo", "run", "--locked", "-p", "office-web", "--", str(file), "0"],
                            cwd=ROOT, stdout=subprocess.PIPE, text=True)
    try:
        url = proc.stdout.readline().strip()
        if not url:
            raise RuntimeError(f"office-web did not start (exit={proc.wait(timeout=15)})")
        if not url.startswith("http://127.0.0.1:"):
            raise RuntimeError(f"unexpected listening address: {url!r}")
        print("office-web", url)
        verify(file, lambda path, data=None: curl(url.rstrip("/") + path, data))
    finally:
        proc.terminate()
        proc.wait(timeout=15)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--stdio", action="store_true", help="run the same HTTP requests over standard I/O")
    args = parser.parse_args()
    executable = build_stdio() if args.stdio else None
    with tempfile.TemporaryDirectory(prefix="office-web-") as tmp:
        for name in SAMPLES:
            file = Path(tmp) / name
            fixtures = ROOT / "tests/fixtures"
            if name == "empty-notes.jslide":
                deck = json.loads((fixtures / "proposal.jslide").read_bytes())
                deck["slides"][0]["notes_blocks"] = []
                file.write_text(json.dumps(deck, ensure_ascii=False), encoding="utf-8")
            else:
                shutil.copyfile(fixtures / name, file)
            print(name, "stdio" if args.stdio else "TCP / curl", flush=True)
            if args.stdio:
                verify(file, lambda path, data=None: stdio(executable, file, path, data))
            else:
                verify_tcp(file)


if __name__ == "__main__":
    main()
