"""Verify the real localhost server with curl on a disposable copy of the weekly report."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[3]
FIXTURE = ROOT / "tests/fixtures/weekly-report.jmd"
EXPECTED = "sha256:18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110"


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


def verify(file, url):
    assert 'id="document"' in curl(url).decode()
    print("GET / 200")
    api = url + "api/document"
    initial = json.loads(curl(api))
    assert initial["header"]["title"] == "開発チーム週次報告"
    assert initial["content_hash"] == EXPECTED
    print("GET /api/document 200", initial["header"]["title"], initial["content_hash"])
    raw = file.read_bytes()
    saved = json.loads(curl(api, {"base_revision": initial["revision"], "edits": []}))
    assert saved["content_hash"] == EXPECTED and file.read_bytes() == raw
    print("POST unchanged 200", len(raw), "bytes, byte-identical, raw SHA-256", hashlib.sha256(raw).hexdigest())
    heading = initial["blocks"][0]
    edit = {"block_id": heading["id"], "inline_path": [0], "text": "点検アプリの進捗（確認済み）"}
    changed = json.loads(curl(api, {"base_revision": saved["revision"], "edits": [edit]}))
    assert changed["content_hash"] != EXPECTED and changed["blocks"][0]["content"][0]["text"] == edit["text"]
    print("POST one heading 200", changed["content_hash"])
    before = file.read_bytes()
    again = json.loads(curl(api, {"base_revision": changed["revision"], "edits": []}))
    assert before == file.read_bytes() and again["content_hash"] == changed["content_hash"]
    print("POST unchanged after edit 200, byte-identical")
    inspected = subprocess.check_output(["cargo", "run", "--quiet", "--locked", "-p", "office-inspect",
                                         "--", str(file)], cwd=ROOT, text=True)
    assert "content_hash: " + changed["content_hash"] in inspected and "blocks: 26" in inspected
    print(inspected.strip())


def main():
    with tempfile.TemporaryDirectory(prefix="office-web-") as tmp:
        file = Path(tmp) / FIXTURE.name
        shutil.copyfile(FIXTURE, file)
        proc = subprocess.Popen(["cargo", "run", "--locked", "-p", "office-web", "--", str(file), "0"],
                                cwd=ROOT, stdout=subprocess.PIPE, text=True)
        try:
            url = proc.stdout.readline().strip()
            if not url:
                raise RuntimeError(f"office-web did not start (exit={proc.wait(timeout=15)})")
            if not url.startswith("http://127.0.0.1:"):
                raise RuntimeError(f"unexpected listening address: {url!r}")
            print("office-web", url)
            verify(file, url)
        finally:
            proc.terminate()
            proc.wait(timeout=15)


if __name__ == "__main__":
    main()
