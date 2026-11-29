"""Verify new documents, declared invoice fields and rendered text through the shipped CLIs."""
import concurrent.futures
import json
from pathlib import Path
import shutil
import sqlite3
import stat
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
from stdio import ROOT, FIXTURES, client, inspect

TEMPLATE = "invoice-template.jsheet"
LETTER = "letter-template.jmd"
RULE = {"rule_set": "invoice-jp"}
FIELDS = {"発行者名": "青葉文具株式会社", "受領者名": "みどり商店", "登録番号": "T1234567890123", "取引年月日": "2026-11-29", "端数処理": "切り捨て"}
ROWS = [{"品目": item, "数量": 1, "単価": price, "税率区分": rate} for item, price, rate in [
    ("封筒", 109, "10%"), ("便箋", 109, "10%"), ("りんご", 100, "8%（軽減）"), ("お茶", 95, "8%（軽減）")]]


def generate_args(template):
    return {"template_id": template, "base_revision": 1, "title": "十一月ご請求書",
            "data": {"fields": FIELDS, "tables": {"明細": {"mode": "replace", "rows": ROWS}}},
            "idempotency_key": "november-invoice"}


def pdf_text(path):
    pdf = path.with_suffix(".pdf")
    subprocess.run(["cargo", "run", "--quiet", "--locked", "-p", "office-pdf", "--", path, pdf], cwd=ROOT, check=True)
    reader = ROOT / "crates/office-pdf/tests/read_pdf.py"
    return ["".join(p.split()) for p in json.loads(subprocess.check_output(["python3", reader, pdf]))]


def worksheet(binary, root):
    template = root / TEMPLATE
    original = template.read_bytes()
    with client(binary, root) as c:
        meta = c.call("file_read_meta", {"path": TEMPLATE})
        args = generate_args(meta["document_id"])
        new = c.call("generate_from_template", args)
        p = root / new["path"]
        assert new["revision"] == 1 and new["document_id"] != meta["document_id"]
        assert p.name == new["document_id"] + ".jsheet" and inspect(p) == new["content_hash"]
        a = {"document_id": new["document_id"]}
        raw = p.read_bytes()
        audit_before = audits(root)
        report = c.call("validate_form", {**a, **RULE})
        assert report["issues"] == [] and report["total"] == 413
        assert report["totals"] == [{"rate": 10, "gross": 218, "tax": 19}, {"rate": 8, "gross": 195, "tax": 14}]
        rows = c.call("sheet_get_table", {**a, "sheet": "明細", "values": "computed"})
        amount = rows["columns"][4]["id"]
        assert [r["cells"][amount] for r in rows["rows"]] == [109, 109, 100, 95]
        r = {**a, "sheet": "請求書", "range": "B8:B13"}
        stored = c.call("sheet_get_range", r)["cells"]
        assert stored[0]["value"].startswith("= SUMIF(") and stored[-1]["value"].startswith("= COUNTIF(")
        cells = c.call("sheet_get_range", {**r, "values": "computed"})["cells"]
        actual = {v["ref"]: v["value"] for v in cells}
        assert actual == {"B8": 218, "B9": 19, "B10": 195, "B11": 14, "B12": 413, "B13": 2}
        pages = pdf_text(p)
        layout = "".join(pages[1:])
        for ref, num in actual.items():
            assert ref + str(num) in layout, (ref, layout)
        assert "御請求書" in layout and FIELDS["発行者名"] in layout
        assert p.read_bytes() == raw and template.read_bytes() == original
        assert audits(root) == audit_before
        assert c.call("generate_from_template", args) == new
    with client(binary, root) as c:
        assert c.call("generate_from_template", args) == new
        assert len(list(root.glob("*.jsheet"))) == 2
        assert c.call("file_read_meta", {"path": TEMPLATE}) == meta
    records = audits(root)
    applied, = [v for v in records if v["status"] == "applied"]
    assert applied["document_id"] == new["document_id"] and applied["template_id"] == meta["document_id"]
    assert applied["before_revision"] == 0 and applied["after_revision"] == 1
    assert applied["before_content_hash"] is None and applied["after_content_hash"] == inspect(p)
    assert applied["arguments"]["field_count"] == 5 and applied["arguments"]["row_count"] == 4
    assert all(r["timestamp"] for r in records)
    summaries = [{k:v for k,v in r.items() if k != "timestamp"} for r in records]
    assert not any(s in json.dumps(summaries, ensure_ascii=False) for s in [args["title"], *FIELDS.values(), "封筒"])
    print("generated", new, "invoice", report["totals"], "grand total", report["total"],
          "layout", actual, "PDF", len(pages), p.with_suffix(".pdf").stat().st_size, "bytes")


def audits(root):
    with sqlite3.connect(root / ".office-state.sqlite3") as db:
        return [json.loads(v) for (v,) in db.execute("SELECT entry FROM audit ORDER BY seq")]


def letters_and_failures(binary, root):
    shutil.copy2(FIXTURES / "forms" / LETTER, root / LETTER)
    before = {p.name: p.read_bytes() for p in root.iterdir()}
    with client(binary, root) as c:
        letter = {"template_id": LETTER, "base_revision": 1, "title": "送付状", "idempotency_key": "letter-once",
                  "data": {"fields": {"件名": "文具のご請求", "宛名": "*青葉*", "金額": 413}}}
        for fields in [{"件名": "題"}, {"件名": ["誤型"]}]:
            v = c.call("generate_from_template", {**letter, "data": {"fields": fields}}, "validation_failed")
            assert "/data/fields/" in v["error"]["details"]["issues"][0]["location"]
        a = generate_args(TEMPLATE)
        errors = [
            {**a, "base_revision": 2},
            {**a, "data": {"fields": {}}},
            {**a, "data": {"fields": FIELDS, "tables": {"明細": {"mode": "replace", "rows": [ROWS[0], {"品目": "欠損"}]}}}},
            {**a, "data": {"fields": FIELDS, "tables": {"明細": {"mode": "append", "rows": [{**ROWS[1], "数量": "型違い"}]}}}},
            {**a, "data": {"fields": FIELDS, "tables": {"不存在": {"mode": "replace", "rows": []}}}},
        ]
        for i, request in enumerate(errors):
            v = c.call("generate_from_template", request, "revision_conflict" if i == 0 else "validation_failed")
            if i:
                assert v["error"]["details"]["issues"][0]["location"].startswith("/data/")
        assert {p.name:p.read_bytes() for p in root.glob("*.j*")} == before
        new = c.call("generate_from_template", letter)
        p = root / new["path"]
        assert inspect(p) == new["content_hash"] and new["revision"] == 1
        view = c.call("doc_get", {"document_id": new["document_id"], "format": "text"})
        assert "文具のご請求" in view["text"] and "413 円" in view["text"]
        assert "請求金額は413円です。" in "".join(pdf_text(p))
        assert c.call("validate_form", {"path": p.name, **RULE})["issues"][0]["code"] == "invoice_structure.missing"
        assert all((root/n).read_bytes() == orig for n,orig in before.items())
        print("letter", new, "validation failures", len(errors) + 2)


def existing_invoices(binary, root):
    for name in ("invoice-valid.jsheet", "invoice-missing.jsheet", "invoice-incorrect.jsheet"):
        shutil.copy2(FIXTURES / "forms" / name, root / name)
    shutil.copy2(FIXTURES / "invoice.jsheet", root / "invoice.jsheet")
    expected = {
        "invoice.jsheet": ["registration_number.missing", "issuer.missing", "recipient.missing", "transaction_date.missing",
                           "rounding.missing", "gross_10.missing", "tax_10.missing"],
        "invoice-valid.jsheet": [],
        "invoice-missing.jsheet": ["registration_number.missing", "issuer.missing", "rounding.missing"],
        "invoice-incorrect.jsheet": ["registration_number.invalid", "transaction_date.invalid", "reduced_mark.missing",
                                    "tax_10.mismatch", "gross_8.mismatch", "tax_8.mismatch"],
    }
    with client(binary, root) as c:
        for name, codes in expected.items():
            before = (root/name).read_bytes()
            result = c.call("validate_form", {"path": name, **RULE})
            assert [i["code"] for i in result["issues"]] == codes
            assert all(i["location"] and i["message"] for i in result["issues"])
            assert (root/name).read_bytes() == before and result["revision"] == 1
            print(name, len(codes), result["total"])
        assert not audits(root)
        c.call("validate_form", {"path": "invoice-valid.jsheet", "rule_set": "unknown"}, "unsupported")
        args = generate_args("invoice-valid.jsheet")
        entry = c.call("generate_from_template", {**args, "data":{"tables":{"明細":{"mode":"append","rows":[ROWS[0]]}}}})
        r = c.call("validate_form", {"document_id": entry["document_id"], **RULE})
        assert r["total"] == 522 and not r["issues"]


def concurrent_creation(binary, root):
    a = generate_args(TEMPLATE)
    with client(binary, root) as first, client(binary, root) as second:
        with concurrent.futures.ThreadPoolExecutor(2) as pool:
            results = list(pool.map(lambda c:c.call("generate_from_template", a), [first, second]))
        assert results[0] == results[1] and len(list(root.glob("*.jsheet"))) == 2
        first.call("generate_from_template", {**a, "title": "別件"}, "validation_failed")
        different = second.call("generate_from_template", {**a, "idempotency_key":"other"})
        assert different["document_id"] != results[0]["document_id"]
        assert len(list(root.glob("*.jsheet"))) == 3


def rounding_templates(binary, root):
    with client(binary, root) as c:
        for method, expected in [("切り捨て", [19, 14]), ("切り上げ", [20, 15]), ("四捨五入", [20, 14])]:
            args = generate_args(TEMPLATE)
            args["data"]["fields"] = {**FIELDS, "端数処理": method}
            args["idempotency_key"] = method
            new = c.call("generate_from_template", args)
            doc = {"document_id": new["document_id"]}
            report = c.call("validate_form", {**doc, **RULE})
            assert report["issues"] == [] and report["total"] == 413
            assert [v["tax"] for v in report["totals"]] == expected
            cells = c.call("sheet_get_range", {**doc, "sheet": "請求書", "range": "B9:B11", "values": "computed"})
            assert [v["value"] for v in cells["cells"] if v["ref"] in ("B9", "B11")] == expected


def document_modes(binary, root):
    template = root / TEMPLATE
    for mask, mode in [(0o022, 0o644), (0o077, 0o664), (0o022, 0o600), (0o022, 0o444)]:
        template.chmod(mode)
        with client(binary, root, umask=mask) as c:
            args = {**generate_args(TEMPLATE), "idempotency_key": f"mode-{mode:o}"}
            new = c.call("generate_from_template", args)
            path = root / new["path"]
            assert stat.S_IMODE(path.stat().st_mode) == mode
            edit = {"path": path.name, "sheet": "請求書", "ref": "A1", "value": "訂正請求書", "base_revision": 1}
            if mode == 0o444:
                c.call("sheet_set_cell", edit, "permission_denied")
            else:
                assert c.call("sheet_set_cell", edit)["revision"] == 2
            assert stat.S_IMODE(path.stat().st_mode) == stat.S_IMODE(template.stat().st_mode) == mode
            print(f"umask {mask:03o}, template {mode:04o}, generated and after update {path.stat().st_mode & 0o777:04o}")


def rich_invoice_template(template):
    book = json.loads(template.read_bytes())
    def field(name):
        return {"t": "field", "name": name}
    def paragraph(suffix, name):
        return {"type": "paragraph", "id": "01J9Z3K7Q8M2N4P6R8T0V2X5" + suffix, "content": [field(name)]}
    values = {
        "B2": [{"type": "quote", "id": "01J9Z3K7Q8M2N4P6R8T0V2X5A0", "children": [paragraph("A1", "発行者名")]}],
        "B3": [{"t": "link", "href": "#issuer", "content": [field("登録番号")]}],
        "B4": [field("受領者名")],
        "B5": [paragraph("A2", "取引年月日")],
        "B6": [field("端数処理")],
    }
    for cell in book["sheets"][1]["cells"]:
        if cell["ref"] in values:
            cell["value"] = values[cell["ref"]]
    template.write_text(json.dumps(book, ensure_ascii=False), encoding="utf-8")


def rich_invoice(binary, root):
    template = root / TEMPLATE
    rich_invoice_template(template)
    before = template.read_bytes()
    with client(binary, root) as c:
        empty = c.call("validate_form", {"path": TEMPLATE, **RULE})
        locations = {i["code"]: i["location"] for i in empty["issues"]}
        for code, cell in [("issuer", "B2"), ("registration_number", "B3"), ("recipient", "B4"),
                           ("transaction_date", "B5"), ("rounding", "B6")]:
            assert locations[code + ".missing"].endswith("/cells/" + cell), locations
            assert code + ".invalid" not in locations
        new = c.call("generate_from_template", generate_args(TEMPLATE))
        generated = root / new["path"]
        generated_bytes = generated.read_bytes()
        doc = {"document_id": new["document_id"]}
        result = c.call("validate_form", {**doc, **RULE})
        assert result["issues"] == [] and result["total"] == 413, result
        assert [g["tax"] for g in result["totals"]] == [19, 14]
        raw = c.call("sheet_get_range", {**doc, "sheet": "請求書", "range": "B2:B2"})["cells"][0]["value"]
        assert raw[0]["children"][0]["content"] == [{"t": "text", "text": FIELDS["発行者名"]}]
        assert template.read_bytes() == before and generated.read_bytes() == generated_bytes
        print("rich invoice", new["document_id"], "missing text fields before 5, issues after", len(result["issues"]),
              "taxes", [g["tax"] for g in result["totals"]], "total", result["total"])


def required_generation_key(binary, root):
    args = generate_args(TEMPLATE)
    missing = {k: v for k, v in args.items() if k != "idempotency_key"}
    with client(binary, root) as c:
        tools = c.request("tools/list", {})["tools"]
        assert [t["name"] for t in tools if "idempotency_key" in t["inputSchema"]["required"]] == ["generate_from_template"]
        tool = next(t for t in tools if t["name"] == "generate_from_template")
        assert tool["annotations"]["idempotentHint"] is True
        for request in (missing, missing, {**args, "idempotency_key": ""}, {**args, "idempotency_key": None}):
            error = c.call("generate_from_template", request, "validation_failed")["error"]
            assert "idempotency_key" in json.dumps(error)
            assert set(p.name for p in root.glob("*.jsheet")) == {TEMPLATE}
        first = c.call("generate_from_template", args)
    with client(binary, root) as c:
        assert c.call("generate_from_template", args) == first
        assert len(list(root.glob("*.jsheet"))) == 2
        c.call("generate_from_template", {**args, "title": "別の題名"}, "validation_failed")
        second = c.call("generate_from_template", {**args, "idempotency_key": "second-invoice"})
        assert first["document_id"] != second["document_id"]
        assert {p.name for p in root.glob("*.jsheet")} == {TEMPLATE, first["path"], second["path"]}
        print("generated documents: missing key 0, original and replay 1, different key 2",
              first["document_id"], second["document_id"])


if __name__ == "__main__":
    cases = {f.__name__: f for f in (worksheet, letters_and_failures, existing_invoices, concurrent_creation,
                                     rounding_templates, document_modes, rich_invoice, required_generation_key)}
    with tempfile.TemporaryDirectory(prefix="office-forms-") as tmp:
        root = Path(tmp)
        shutil.copy2(FIXTURES / "forms" / TEMPLATE, root / TEMPLATE)
        cases[sys.argv[1]](sys.argv[2], root)
