"""Install the published delegation sample in office-web, then use it over real MCP."""
import contextlib
import datetime
import hashlib
import io
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import urllib.error
import urllib.request
import zipfile

sys.dont_write_bytecode = True
from stdio import ROOT, DOC, FIXTURES
from workflow_stdio import Harness, OWNER, A, OUTSIDER


@contextlib.contextmanager
def web(document):
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    binary = os.environ.get("OFFICE_WEB_BIN")
    if binary is None:
        subprocess.run(["cargo", "build", "--quiet", "--locked", "-p", "office-web"], cwd=ROOT, check=True)
        binary = target / "debug/office-web"
    proc = subprocess.Popen([binary, document, "0"], stdout=subprocess.PIPE, text=True)
    try:
        yield proc.stdout.readline().strip().rstrip("/")
    finally:
        proc.terminate()
        proc.wait()


def api(url, method="GET", data=None):
    req = urllib.request.Request(url, data=data, method=method,
                                 headers={"Content-Type": "application/octet-stream"})
    with urllib.request.urlopen(req) as response:
        return json.load(response)


def revision(raw, pack_id=None, instructions=None):
    with zipfile.ZipFile(io.BytesIO(raw)) as src:
        files = {p: src.read(p) for p in src.namelist()}
    manifest = json.loads(files["manifest.json"])
    manifest["version"] = "1.0.1"
    if pack_id is not None:
        manifest["pack_id"] = pack_id
    name = "templates/delegation.jmd"
    files[name] = files[name].replace("委任します。".encode(), "委任します（改訂）。".encode())
    field_file = "fields/delegation.json"
    fields = json.loads(files[field_file])
    recipient = fields["fields"][0]
    recipient.pop("master")
    recipient["fill"] = "document_number"
    files[field_file] = json.dumps(fields).encode()
    rule = "workflows/delegation.json"
    preset = json.loads(files[rule])
    preset["presets"][0]["deadline_after_hours"] = 96
    files[rule] = json.dumps(preset).encode()
    if instructions is not None:
        files["ai/delegation.txt"] = instructions
    for row in manifest["files"]:
        row["sha256"] = hashlib.sha256(files[row["path"]]).hexdigest()
    files["manifest.json"] = json.dumps(manifest).encode()
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as dst:
        for k, v in files.items():
            dst.writestr(k, v)
    return buf.getvalue()


def master_file(root):
    book = json.loads((FIXTURES / "invoice.jsheet").read_bytes())
    table = next(s for s in book["sheets"] if s["kind"] == "table")
    table["columns"] = table["columns"][:2]
    for col, prop in zip(table["columns"], ["name", "representative_name"]):
        col.update(name=prop, type="text")
    for row, name, representative in zip(table["rows"], ["自社", "取引先"], ["委任者本人", "先方代表"]):
        row["cells"] = {col["id"]: value for col,value in zip(table["columns"],[name,representative])}
    p = root / "master.jsheet"
    book["sheets"] = [table]
    book.pop("named_ranges", None)
    p.write_text(json.dumps(book, ensure_ascii=False))
    return p, {k: {"path": p.name, "sheet": table["name"], "row_id": table["rows"][i]["id"]}
               for i,k in enumerate(["company", "partner"])}

def corrupt_registration(binary, root):
    sample = ROOT / "docs/examples/power-of-attorney.choba-pack"
    raw = sample.read_bytes()
    document = root / DOC
    shutil.copyfile(FIXTURES / DOC, document)
    h = Harness(binary, root)
    with h.stack, web(document) as base:
        listing = base + "/api/templates"
        upload = listing + "/packs/" + sample.name
        healthy = api(upload, "POST", raw)
        other_id = "01KBY300000000000000000001"
        other_bytes = revision(raw, other_id)
        other = api(upload, "POST", other_bytes)

        def form(pack):
            return {"template_id": pack["templates"][0]["template_id"], "data": {"fields": {
                "宛名": "先方", "日付": "2026-12-09", "委任事項": "受取り", "記名押印": "本人"}}}

        def generate(pack, key):
            return {**form(pack), "base_revision": pack["revision"], "title": "委任状",
                    "idempotency_key": key}

        original = h.call(OWNER, "generate_from_template", generate(other, "before"))
        start = {"document_id": original["document_id"], "base_revision": 1, "workflow": "approval",
                 "params": {"template_id": form(other)["template_id"], "preset_id": "review",
                            "roles": {"principal": A}}}
        catalog = {"kind": "templates"}
        corruptions = [
            (b"damaged", "registered.choba-pack", "ZIP マジックがありません。"),
            (other_bytes[:-22], "registered.choba-pack", "invalid Zip archive: Could not find EOCD"),
            (revision(raw, other_id, b"Check the date."), ".office-packs.sqlite3",
             "登録時の配布内容・リビジョンと一致しません。"),
            (revision(raw, other_id, b"print(1)"), "ai/delegation.txt", "AI 指示は自然言語の平文に限ります。"),
        ]
        for index, (archive, location, reason) in enumerate(corruptions):
            with sqlite3.connect(root / ".office-packs.sqlite3") as db:
                assert db.execute("UPDATE packs SET archive=? WHERE id=?", (archive, other_id)).rowcount == 1
            packs = api(listing)["packs"]
            assert h.call(OWNER, "file_list", catalog)["entries"] == packs
            broken, good = packs
            assert good == healthy and broken["pack_id"] == other_id
            assert broken["status"] == "corrupt" and broken["templates"] == []
            assert broken["reason"] == f"{location}: {reason}", broken
            first = h.call(OWNER, "file_list", {**catalog, "limit": 1})
            second = h.call(OWNER, "file_list", {**catalog, "limit": 1, "cursor": first["next_cursor"]})
            assert first["entries"] + second["entries"] == packs and second["next_cursor"] is None

            generated = h.call(OWNER, "generate_from_template", generate(good, f"healthy-{index}"))
            assert "受取り" in (root / generated["path"]).read_text()
            for tool, args in [
                ("generate_from_template", generate(other, f"after-{index}")),
                ("validate_form", {**form(other), "rule_set": "pack"}),
                ("workflow_start", start),
            ]:
                error = h.call(OWNER, tool, args, "validation_failed")["error"]
                issue, = error["details"]["issues"]
                assert (issue["location"], issue["reason"]) == (location, reason), error

        remove = listing + "/packs/" + other_id
        assert api(remove, "DELETE") == {}
        assert api(listing)["packs"] == h.call(OWNER, "file_list", catalog)["entries"] == [healthy]
        try:
            api(remove, "DELETE")
        except urllib.error.HTTPError as error:
            reason = json.load(error)["error"]
            assert error.code == 404 and other_id in reason and "登録されていません" in reason
        else:
            raise AssertionError("missing pack reported as removed")


def run(binary, root):
    sample = ROOT / "docs/examples/power-of-attorney.choba-pack"
    raw = sample.read_bytes()
    document = root / DOC
    shutil.copyfile(FIXTURES / DOC, document)
    master, selectors = master_file(root)
    master_bytes = master.read_bytes()
    h = Harness(binary, root)
    with h.stack, web(document) as base:
        listing = base + "/api/templates"
        upload = listing + "/packs/" + sample.name
        before = {p.name: p.read_bytes() for p in root.glob("*.j*")}
        pack = api(upload, "POST", raw)
        assert api(upload, "POST", raw) == pack
        assert {p.name:p.read_bytes() for p in root.glob("*.j*")} == before
        assert not (root / ".office-state.sqlite3").exists()
        assert api(listing)["packs"] == [pack]
        try:
            api(upload + ".zip", "POST", raw)
        except urllib.error.HTTPError as error:
            assert error.code == 422 and ".choba-pack" in json.load(error)["error"]
        else:
            raise AssertionError("renamed file accepted")
        catalog = {"kind": "templates"}
        assert h.call(OWNER, "file_list", catalog)["entries"] == [pack]
        t, = pack["templates"]
        assert t["ai_instructions"] and len(t["fields"]) == 4 and t["presets"][0]["id"] == "review"
        data = {"fields": {"委任事項": "資料の受取り", "日付": "2026-12-08"}}
        common = {"template_id": t["template_id"], "data": data, "masters": selectors}
        check = h.call(OWNER, "validate_form", {**common,"rule_set":"pack"})
        assert check["fields"]["宛名"] == "取引先" and check["fields"]["記名押印"] == "委任者本人"
        assert check["warnings"] == []
        warning = h.call(OWNER, "validate_form", {**common,"rule_set":"pack","data":{"fields":{"委任事項":"長"*121}}})
        assert warning["warnings"][0]["path"].endswith("委任事項")
        args = {**common, "base_revision":t["revision"], "title":"委任状", "idempotency_key":"first"}
        h.call(OWNER,"generate_from_template",{**args,"data":{"fields":{}}},"validation_failed")
        old = h.call(OWNER,"generate_from_template",args)
        assert h.call(OWNER,"generate_from_template",args) == old
        old_file = root / old["path"]
        old_bytes = old_file.read_bytes()
        assert "資料の受取り" in old_bytes.decode() and "{{field:" not in old_bytes.decode()
        params = {"template_id":t["template_id"],"preset_id":"review","roles":{"principal":A}}
        start = {"document_id":old["document_id"], "base_revision":1, "workflow":"approval",
                 "params":params, "idempotency_key":"review"}
        for bad in [OUTSIDER,"agent:remote","user:unknown"]:
            h.call(OWNER,"workflow_start",{**start,"params":{**params,"roles":{"principal":bad}}},"validation_failed")
        wf = h.call(OWNER,"workflow_start",start)
        state = h.status(wf)
        step, = state["steps"]
        assert state["pending"]["assignees"] == [A] and state["graph_version"] == "1"
        at = datetime.datetime.fromisoformat(state["created_at"].replace("Z","+00:00"))
        for value, hours in [(step["deadline"],48),(state["deadline"],72)]:
            assert datetime.datetime.fromisoformat(value.replace("Z","+00:00"))-at == datetime.timedelta(hours=hours)
        # Finalize through the ordinary approval flow, with a real PDF and checkpoint.
        final = h.call(OWNER,"workflow_start",{"document_id":old["document_id"], "base_revision":1,
                         "workflow":"finalize","params":{"steps":[{"assignees":[A]}]}})
        result = h.vote(A,final)["result"]
        pdf = root / result["path"]
        saved_pdf = pdf.read_bytes()
        assert saved_pdf.startswith(b"%PDF-") and result["pdf_hash"] == "sha256:"+hashlib.sha256(saved_pdf).hexdigest()
        new = api(upload,"POST",revision(raw))
        assert new["revision"] == 2
        assert h.call(OWNER,"generate_from_template",args) == old
        h.call(OWNER,"generate_from_template",{**args,"idempotency_key":"stale"},"revision_conflict")
        updated_args = {**args,"idempotency_key":"current","base_revision":2}
        h.call(OWNER,"generate_from_template",{**updated_args,"data":{"fields":{}}},"validation_failed")
        current = h.call(OWNER,"generate_from_template",updated_args)
        assert current["document_number"] == 1 and h.call(OWNER,"generate_from_template",updated_args) == current
        assert "1 様" in (root/current["path"]).read_text()
        assert "改訂" in (root/current["path"]).read_text() and old_file.read_bytes() == old_bytes
        assert h.status(wf) == state
        api(listing + "/packs/" + pack["pack_id"],"DELETE")
        assert api(listing)["packs"] == [] and h.call(OWNER,"file_list",catalog)["entries"] == []
        assert h.call(OWNER,"generate_from_template",args) == old
        h.call(OWNER,"generate_from_template",{**args,"idempotency_key":"removed"},"validation_failed")
        assert h.call(OWNER,"workflow_start",start)["workflow_id"] == wf["workflow_id"]
        assert h.vote(A,wf)["approved_hash"] == old["content_hash"]
        assert h.status(wf)["history"][:len(state["history"])] == state["history"]
        assert pdf.read_bytes() == saved_pdf and master.read_bytes() == master_bytes
        stored = h.call(OWNER,"validate_form",{"document_id":old["document_id"],"rule_set":"pack"})
        assert stored["fields"] == check["fields"]
        view = h.call(OWNER,"doc_get",{"document_id":old["document_id"],"format":"text"})
        assert "委任者本人" in view["text"]
        saved = h.call(OWNER,"doc_update_meta",{"path":old["path"],"base_revision":1,"meta":{"title":"保存し直した委任状"}})
        assert saved["revision"] == 2 and old_bytes != old_file.read_bytes()
        assert h.call(OWNER,"file_read_meta",{"path":old["path"]})["content_hash"] == saved["content_hash"]
        with sqlite3.connect(root/".office-state.sqlite3") as db:
            assert db.execute("SELECT count(*) FROM audit").fetchone()[0] > 0


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        {"delegation": run, "corruption": corrupt_registration}[sys.argv[1]](sys.argv[2], Path(tmp))
