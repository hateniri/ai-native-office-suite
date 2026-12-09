"""Run the shipped CLI and verify its bundle from the serialized intermediates."""
from collections import Counter
from csv import DictReader
from decimal import Decimal
from hashlib import sha256
from html.parser import HTMLParser
import json
from pathlib import Path
import shutil
import subprocess
import sys
from zipfile import ZipFile
from xml.etree import ElementTree as ET


FIXTURES = Path(__file__).parent / "fixtures"
CORPUS = FIXTURES.parents[3] / "corpus"
sys.path.insert(0, str(CORPUS))
from border_census import cell_ref, reconcile, rectangle, relationships, scan_book


FORMAT_CODES = ("unmapped_font_attributes", "unmapped_column_style", "unmapped_row_style")


class OfflineHTML(HTMLParser):
    def __init__(self, path):
        super().__init__()
        self.ids = set()
        self.links = set()
        self.text = []
        self.feed(path.read_text(encoding="utf-8"))
        self.close()
        assert self.links <= self.ids

    def handle_starttag(self, tag, attributes):
        assert tag not in {"script", "link", "img", "iframe", "object", "base"}
        for key, value in attributes:
            if key == "href":
                assert value.startswith("#"), value
                self.links.add(value[1:])
            if key == "id":
                assert value not in self.ids
                self.ids.add(value)

    def handle_data(self, data):
        self.text.append(data)


def read_json(path):
    return json.loads(path.read_bytes())


def generate(source, output):
    subprocess.run([EXE, source, output], check=True, capture_output=True)
    return read_json(output / "report.json")


def check_pinned_candidates(files):
    with (CORPUS / "conv14-candidates.tsv").open(encoding="utf-8") as ledger:
        records = {r["input"]: r for r in DictReader(ledger, delimiter="\t")}
    for item in files:
        expected = records[item["input"]]
        candidates = item.get("repair_candidates", [])
        before = [r for r in candidates if r["code"] not in FORMAT_CODES]
        digest = sha256(json.dumps(before, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode())
        assert digest.hexdigest() == expected["conv13_candidates_sha256"], item["input"]
        assert len(before) == int(expected["conv13_candidates"])
        assert len(candidates) == int(expected["total"])
        assert item["classification"] == expected["classification"]
        for code in FORMAT_CODES:
            assert item.get("repair_counts", {}).get(code, 0) == int(expected[code])


def check_style_warnings(sheets, warnings):
    for code, key in [("unmapped_cell_style", "cell_styles"), ("unmapped_font_attributes", "font_attributes"),
                      ("unmapped_column_style", "column_styles"), ("unmapped_row_style", "row_styles")]:
        extension = "x-xlsx:" + key
        groups = [(s["name"], i, g) for s in sheets for i, g in enumerate(s.get(extension, []))]
        notices = [w for w in warnings if w["code"] == code]
        for (name, index, group), w in zip(groups, notices, strict=True):
            if "ranges" in group:
                ranges = group["ranges"]
                cells = sum(last - first + 1 for _, first, _, last in map(rectangle, ranges))
                assert f"{cells}セル（{len(ranges)}範囲）" in w["message"]
                location = ranges[0]
            else:
                label = (lambda col: cell_ref(1, col)[:-1]) if key == "column_styles" else str
                location = f"{label(group['first'])}:{label(group['last'])}"
            assert w["location"] == f"{name}!{location}"
            assert w["severity"] == "warning" and "名前付きスタイル" in w["message"]
            assert f"{extension}[{index}]" in w["message"]


def check_file(item, inputs, output):
    paths = item["artifacts"]
    book = read_json(output / paths["jsheet"])
    schema = read_json(output / paths["schema"])
    check = read_json(output / paths["checks"])
    source_hash = sha256((inputs / item["input"]).read_bytes()).hexdigest()
    assert source_hash == item["source_sha256"] == book["meta"]["source"]["sha256"] == check["source_sha256"]

    sheets = book["sheets"]
    cells = [c for sheet in sheets for c in sheet["cells"]]
    assert book["format_version"] == "1.1"
    assert all("x-xlsx:dimensions" not in s for s in sheets)
    assert all("x-xlsx:formula" not in c for c in cells)
    formulas = {(s["name"], c["ref"]): c for s in sheets for c in s["cells"]
                if isinstance(c["value"], str) and c["value"].lstrip().startswith("=")}
    assert item["structure"] == dict(
        cells=len(cells), merges=sum(len(s.get("merges", [])) for s in sheets),
        formulas=len(formulas),
        column_widths=sum(len(s["dimensions"]["column_widths"]) for s in sheets),
    )
    rows = check["cells"]
    assert len(rows) == len(formulas)
    for row in rows:
        cell = formulas[row["sheet"], row["reference"]]
        assert cell["value"] == "=" + row["formula"].removeprefix("=")
        assert ("cached_value" in cell) == ("cached_value" in row)
        assert cell.get("cached_value") == row.get("cached_value")
    counts = Counter(c["comparison"] for c in rows)
    review = [c for c in rows if c["needs_review"]]
    evaluated = sum(c["evaluated"] for c in rows)
    assert item["checks"] == dict(
        total=len(rows), evaluated=evaluated, unevaluated=len(rows) - evaluated,
        matched=counts["matched"], mismatched=counts["mismatched"],
        not_compared=counts["not_compared"], needs_review=len(review),
    )
    assert check["summary"] == {k: item["checks"][k] for k in check["summary"]}
    assert item["review_cells"] == review and all(c["reasons"] for c in review)
    warnings = check["warnings"]
    check_style_warnings(sheets, warnings)
    diag = item["diagnostics"]
    assert diag["errors"] == [w for w in warnings if w["severity"] == "error"]
    assert diag["other"] == [w for w in warnings if w["severity"] != "error"]
    assert diag["counts"] == dict.fromkeys(["info", "warning", "error"], 0) | Counter(w["severity"] for w in warnings)

    # Rebuild every decision from the saved checks and schema, without using
    # any report counts, classifications, filenames, or fixture expectations.
    expected = []
    for c in rows:
        if c["comparison"] != "matched":
            code = {"mismatched": "cache_mismatch", "not_compared": "uncompared_formula"}[c["comparison"]]
            expected.append((code if c["evaluated"] else "unevaluated_formula", f"{c['sheet']}!{c['reference']}"))
    for w in warnings:
        if w["severity"] == "error" or (w["severity"] == "warning" and w["code"] != "print_setting_extension"):
            expected.append((w["code"], w["location"]))
    assert item["sheets"] == [dict(s, name=sheets[s["sheet_index"]]["name"]) for s in schema["sheets"]]
    for s in schema["sheets"]:
        name = sheets[s["sheet_index"]]["name"]
        if s["form"] == "unknown":
            expected.append(("unknown_form", name))
        for field, binding in s["search_metadata"].items():
            if binding["status"] == "missing_candidate":
                expected.append(("missing_candidate", f"{name}/{field}"))
    repairs = item["repair_candidates"]
    assert [(r["code"], r["location"], r["reason"]) for r in repairs if r["code"] in FORMAT_CODES] == [
        (w["code"], w["location"], w["message"]) for w in warnings if w["code"] in FORMAT_CODES]
    assert Counter((r["code"], r["location"]) for r in repairs) == Counter(expected)
    assert all(r["reason"] for r in repairs)
    assert item["repair_counts"] == Counter(code for code, _ in expected)
    assert item["status"] == "success"
    assert item["classification"] == ("needs_repair" if expected else "ready")


def fixtures(dest):
    inputs = dest / "inputs"
    names = []
    for group, source in [("original", FIXTURES), ("cached", FIXTURES / "cached"), ("public", FIXTURES / "public")]:
        (inputs / group).mkdir(parents=True)
        for path in source.glob("*.xlsx"):
            names.append(f"{group}/{path.name}")
            shutil.copyfile(path, inputs / group / path.name)
    output = dest / "report"
    report = generate(inputs, output)
    repeat = dest / "repeat"
    generate(inputs, repeat)
    assert [f["input"] for f in report["files"]] == sorted(names) and len(names) == 15
    artifacts = {"report.json", "report.html"}
    for item in report["files"]:
        check_file(item, inputs, output)
        artifacts.update(item["artifacts"].values())
    assert len(artifacts) == 47
    for name in artifacts:
        assert (output / name).read_bytes() == (repeat / name).read_bytes(), name
    summary = report["summary"]
    assert (summary["total_files"], summary["succeeded"], summary["failed"]) == (15, 15, 0)
    assert summary["classifications"] == dict(ready=0, needs_repair=15, unconvertible=0)
    assert summary["checks"] == dict(total=44, evaluated=44, unevaluated=0, matched=22,
                                     mismatched=0, not_compared=22, needs_review=0)
    assert sum(f["repair_counts"]["unmapped_cell_style"] for f in report["files"]) == 115
    check_pinned_candidates(report["files"])
    assert summary["repair_candidates"] == sum(len(f["repair_candidates"]) for f in report["files"]) == 209
    html = OfflineHTML(output / "report.html")
    assert set(names) <= set(html.text)
    for text in ["候補なし", "対応あり", "対象外", "unsupported_border", "uncompared_formula", "unmapped_cell_style", *FORMAT_CODES]:
        assert text in html.text, text


def check_source_formula(cell, row, sample):
    # The pinned corpus has string and numeric formula caches. An empty <v/>
    # is a real empty string for t="str", and a missing cache for a number.
    assert row["evaluated"] and not row["needs_review"]
    value = cell.find("{*}v")
    kind = cell.get("t", "n")
    assert kind in ("str", "n")
    if value is None or (kind == "n" and value.text is None):
        assert row["comparison"] == "not_compared" and "cached_value" not in row
        assert [r["code"] for r in row["reasons"]] == ["missing_cache"]
        expected = Decimal(sample[cell.attrib["r"]])
    else:
        expected = (value.text or "") if kind == "str" else Decimal(value.text)
        assert type(row["cached_value"]) is type(expected) and row["cached_value"] == expected
        assert row["comparison"] == "matched" and not row["reasons"]
    assert type(row["calculated_value"]) is type(expected) and row["calculated_value"] == expected


def source_structure(path, checks, sample):
    counts = dict.fromkeys(["cells", "merges", "formulas", "column_widths"], 0)
    rows = {(c["sheet"], c["reference"]): c for c in checks}
    with ZipFile(path) as package:
        book_part, = [part for kind, part in relationships(package, "").values() if kind == "officeDocument"]
        rels = relationships(package, book_part)
        for entry in ET.fromstring(package.read(book_part)).findall("{*}sheets/{*}sheet"):
            rid = next(v for k, v in entry.attrib.items() if k.endswith("}id"))
            kind, part = rels[rid]
            assert kind == "worksheet"
            sheet = ET.fromstring(package.read(part))
            cells = sheet.findall("{*}sheetData/{*}row/{*}c")
            counts["cells"] += len(cells)
            for cell in cells:
                if cell.find("{*}f") is not None:
                    counts["formulas"] += 1
                    check_source_formula(cell, rows.pop((entry.attrib["name"], cell.attrib["r"])), sample)
            counts["merges"] += len(sheet.findall("{*}mergeCells/{*}mergeCell"))
            widths = set()
            for col in sheet.findall("{*}cols/{*}col[@width]"):
                widths.update(range(int(col.attrib["min"]), int(col.attrib["max"]) + 1))
            counts["column_widths"] += len(widths)
    assert not rows
    return counts


def check_public_fields(files):
    # Addresses read from the official worksheets, independent of our heuristics.
    sheets = {Path(f["input"]).stem: f["sheets"] for f in files if f["status"] == "success"}
    for name, target, parts in [
        ("yawatahama_advance", "O28:EX28", 0),
        ("yawatahama_construction", "O30:EX30", 0),
        ("tokorozawa_goods", "J18:AB18", 10),
    ]:
        sheet = sheets[name][0]
        binding = sheet["search_metadata"]["transaction_amount"]
        [amount] = [f for f in sheet["fields"] if f["id"] == binding["field_id"]]
        assert (amount["kind"], amount["range"], len(amount.get("parts", []))) == ("total", target, parts)
    for name, address, applicant in [
        ("nta_importer", "O16:BB17", "O20:AG21"),
        ("nta_tobacco_approval", "O17:BB18", "O21:AG22"),
    ]:
        fields = sheets[name][0]["fields"]
        assert [f["range"] for f in fields if f["kind"] == "applicant_address"] == [address]
        assert [f["range"] for f in fields if f["kind"] == "applicant_name"] == [applicant]
    for name in ["mlit_civil_amendment", "mlit_civil_reissue"]:
        form, example, choices = sheets[name]
        assert choices["form"] == "unknown"
        for sheet in [form, example]:
            fields = sheet["fields"]
            assert [f["range"] for f in fields if f["kind"] == "issue_date"] == ["K5:O5"]
            assert [f["range"] for f in fields if f["kind"] == "applicant_name"] == ["J8:P8"]
    for sheet in sheets["mlit_wheel_survey"]:
        assert sheet["form"] == "survey" and all(f["kind"] != "issuer_registration" for f in sheet["fields"])


def check_corpus_borders(data, item, output):
    # The CONV-6 census reads physical edges directly from the original OOXML.
    stats, edges = scan_book(data, item["input"])
    promoted = Counter()
    projected = []
    for edge in edges:
        if edge.first_supported in ("A", "B"):
            promoted[edge.line] += 1
            edge = edge._replace(mapping="override")
        elif edge.mapping == "unsupported":
            assert (item["input"], edge.side, edge.line, edge.direction) == (
                "public/otaru_invoice_goods_invoice.xlsx", "diagonal", "thin", "up")
        projected.append(edge)
    reconcile(item["input"], stats, projected, item, output)
    return promoted


def check_ledger_workbooks(files, inputs, output):
    with (CORPUS / "conv10-differences.tsv").open(encoding="utf-8") as ledger:
        names = [r["input"] for r in DictReader(ledger, delimiter="\t")]
    by_name = {f["input"]: f for f in files}
    pinned = [by_name[name] for name in names]
    assert len(pinned) == len(set(names)) == 33
    totals = Counter()
    classes = Counter(ready=0, needs_repair=0, unconvertible=0)
    repairs = Counter()
    promoted = Counter()
    structure = Counter()
    bindings = Counter()
    samples = read_json(FIXTURES / "manifest.json")
    sheet_count = field_count = 0
    for item in pinned:
        path = inputs / item["input"]
        classes[item["classification"]] += 1
        if item["status"] == "failed":
            continue
        promoted.update(check_corpus_borders(path.read_bytes(), item, output))
        details = json.loads((output / item["artifacts"]["checks"]).read_bytes(), parse_float=Decimal, parse_int=Decimal)
        assert source_structure(path, details["cells"], samples.get(path.name, {})) == item["structure"], item["input"]
        structure.update(item["structure"])
        for sheet in item["sheets"]:
            sheet_count += 1
            field_count += len(sheet["fields"])
            bindings.update(b["status"] for b in sheet["search_metadata"].values())
        totals.update(item["checks"])
        repairs.update(item["repair_counts"])
    assert structure == dict(cells=76451, merges=2557, formulas=316, column_widths=296136)
    assert totals == dict(total=316, evaluated=316, matched=294, mismatched=0,
                          not_compared=22, unevaluated=0, needs_review=0)
    assert (sheet_count, field_count) == (40, 162)
    assert bindings == dict(mapped=34, missing_candidate=2, not_applicable=84)
    assert classes == dict(ready=0, needs_repair=32, unconvertible=1)
    check_pinned_candidates(pinned)
    assert {f["input"] for f in pinned if set(f.get("repair_counts", {})).difference(FORMAT_CODES) == {"unmapped_cell_style"}} == {
        f"cached/sample_{form}.xlsx" for form in ("daily_report", "estimate", "grid_form", "inspection", "invoice")
    }
    assert promoted == {"hair": 8100, "dotted": 235, "dashed": 233}
    assert repairs["unsupported_border"] == 18
    assert repairs["unmapped_cell_style"] == 781
    assert [repairs[k] for k in FORMAT_CODES] == [125, 41, 34]
    assert sum(repairs.values()) == 1447 + 125 + 41 + 34
    check_public_fields(pinned)
    return promoted


def corpus(dest):
    inputs = dest / "inputs"
    output = dest / "report"
    repeat = dest / "repeat"
    with (CORPUS / "inputs.tsv").open(encoding="utf-8") as manifest:
        sources = {r["input"]: r["sha256"] for r in DictReader(manifest, delimiter="\t")}
    report = generate(inputs, output)
    inspect = Path(shutil.which(EXE)).with_name("office-inspect" + Path(EXE).suffix)
    assert [f["input"] for f in report["files"]] == sorted(sources)
    totals = Counter()
    classes = Counter(ready=0, needs_repair=0, unconvertible=0)
    repairs = Counter()
    for item in report["files"]:
        path = inputs / item["input"]
        data = path.read_bytes()
        assert sha256(data).hexdigest() == sources[item["input"]]
        classes[item["classification"]] += 1
        if path.suffix == ".xls":
            assert data.startswith(bytes.fromhex("d0 cf 11 e0 a1 b1 1a e1"))
            assert item["status"] == "failed" and item["classification"] == "unconvertible"
            [error] = item["diagnostics"]["errors"]
            assert (error["code"], error["location"]) == ("unsupported_format", item["input"])
            assert item["reason"] and "artifacts" not in item
            continue
        check_file(item, inputs, output)
        # office-inspect loads through office-core, then hashes its canonical re-save.
        saved = output / item["artifacts"]["jsheet"]
        inspected = subprocess.check_output([inspect, saved], text=True).splitlines()
        assert "content_hash: sha256:" + sha256(saved.read_bytes()).hexdigest() in inspected, path
        totals.update(item["checks"])
        repairs.update(item["repair_counts"])
    summary = report["summary"]
    assert summary["total_files"] == len(sources)
    assert summary["failed"] == classes["unconvertible"]
    assert summary["succeeded"] == classes["ready"] + classes["needs_repair"]
    assert totals == summary["checks"] and classes == summary["classifications"]
    assert sum(repairs.values()) == summary["repair_candidates"]
    promoted = check_ledger_workbooks(report["files"], inputs, output)
    html = OfflineHTML(output / "report.html")
    assert sources.keys() <= set(html.text)
    generate(inputs, repeat)
    def files(directory):
        return {p.relative_to(directory) for p in directory.rglob("*") if p.is_file()}
    paths = files(output)
    assert paths == files(repeat) and len(paths) == 2 + 3 * summary["succeeded"]
    for path in paths:
        assert (output / path).read_bytes() == (repeat / path).read_bytes(), path
    print(json.dumps({"summary": summary, "repair_counts": repairs, "promoted_edges": promoted,
                      "identical_files": len(paths)}, indent=2))


def modified_workbook(target, replacements):
    with ZipFile(FIXTURES / "cached/sample_grid_form.xlsx") as source, ZipFile(target, "w") as dest:
        for part in source.infolist():
            raw = source.read(part)
            if part.filename in replacements:
                changed = replacements[part.filename](raw)
                assert changed != raw
                raw = changed
            dest.writestr(part, raw)


def default_appearance(raw):
    styles = ET.fromstring(raw)
    for tag in ("font", "fill", "alignment"):
        for element in styles.findall(f".//{{*}}{tag}"):
            element.clear()
    return ET.tostring(styles, encoding="utf-8")


def no_column_style(raw):
    return raw.replace(b' style="0"', b'')


def underline_only(raw):
    styles = ET.fromstring(default_appearance(raw))
    for font in styles.findall("{*}fonts/{*}font"):
        ET.SubElement(font, font.tag.replace("}font", "}u"))
    return ET.tostring(styles, encoding="utf-8")


def mixed(dest):
    inputs = dest / "mixed-inputs"
    inputs.mkdir()
    (inputs / "a-empty.xlsx").touch()
    (inputs / "b-old.xls").write_bytes(b"unsupported format")
    shutil.copyfile(FIXTURES / "errors/encrypted_inspection.xlsx", inputs / "c-encrypted.xlsx")
    sheet_part = "xl/worksheets/sheet1.xml"
    modified_workbook(inputs / "d-encoding.xlsx", {sheet_part: lambda raw: raw.replace(b'encoding="UTF-8"', b'encoding="Shift_JIS"')})
    modified_workbook(inputs / "e-mismatch.xlsx", {sheet_part: lambda raw: raw.replace(b"<v>2000000</v>", b"<v>2000001</v>")})
    modified_workbook(inputs / "f-review.xlsx", {sheet_part: lambda raw: raw.replace(b"<v>500000</v>", b"<f>UNKNOWN()</f><v>500000</v>")})
    good = inputs / "z & sample.XLSX"
    modified_workbook(good, {"xl/styles.xml": default_appearance, sheet_part: no_column_style})

    output = dest / "mixed-report"
    output.mkdir()  # Pre-created empty directory is also a valid destination.
    batch = generate(inputs, output)
    files = batch["files"]
    assert [f["input"] for f in files] == sorted(p.name for p in inputs.iterdir())
    assert batch["summary"]["classifications"] == dict(ready=1, needs_repair=2, unconvertible=4)
    assert (batch["summary"]["succeeded"], batch["summary"]["failed"]) == (3, 4)
    assert batch["summary"]["repair_candidates"] == 15
    for f, code in zip(files[:4], ["conversion_failed", "unsupported_format", "conversion_failed", "unsupported_encoding"]):
        assert f["status"] == "failed" and f["classification"] == "unconvertible" and f["reason"]
        assert "artifacts" not in f and "checks" not in f
        errors = f["diagnostics"]["errors"]
        assert f["diagnostics"]["counts"]["error"] == len(errors) == 1
        assert errors[0]["severity"] == "error" and errors[0]["code"] == code
        assert errors[0]["location"] and errors[0]["message"]
    assert len(list((output / "files").iterdir())) == 3
    for f in files[4:]:
        check_file(f, inputs, output)
    styles = {"unmapped_cell_style": 3, "unmapped_font_attributes": 2, "unmapped_column_style": 1}
    assert files[4]["repair_counts"] == {"cache_mismatch": 1, **styles}
    assert files[5]["repair_counts"] == {"unevaluated_formula": 2, **styles}
    assert [c["reference"] for c in files[5]["review_cells"]] == ["G10"]
    assert files[6]["classification"] == "ready"
    assert "x-xlsx:cell_styles" not in read_json(output / files[6]["artifacts"]["jsheet"])["sheets"][0]
    html = OfflineHTML(output / "report.html")
    assert good.name in html.text and "エラー（error）" in html.text and "unsupported_encoding" in html.text
    assert "要確認セル" in html.text and "G10" in html.text
    assert subprocess.run([EXE, inputs, output], capture_output=True).returncode != 0
    assert read_json(output / "report.json") == batch

    subprocess.run([EXE, good], check=True, capture_output=True)  # Single input and default path.
    single = read_json(good.with_name(good.name + ".report") / "report.json")
    assert single["summary"]["total_files"] == 1 and single["files"][0]["classification"] == "ready"
    # An earlier output below the inputs must not become an unsupported input on replay.
    nested = inputs / "second run"
    assert generate(inputs, nested) == batch
    assert (nested / "report.html").read_bytes() == (output / "report.html").read_bytes()

    # Each CONV-14 reason alone must move this otherwise ready form to needs_repair.
    variants = dest / "format-only"
    variants.mkdir()
    row = b'<row r="1048576" s="0" customFormat="1"/></sheetData>'
    modified_workbook(variants / "column.xlsx", {"xl/styles.xml": default_appearance})
    modified_workbook(variants / "font.xlsx", {"xl/styles.xml": underline_only, sheet_part: no_column_style})
    modified_workbook(variants / "row.xlsx", {"xl/styles.xml": default_appearance,
                      sheet_part: lambda raw: no_column_style(raw).replace(b"</sheetData>", row)})
    output = dest / "format-only-report"
    isolated = generate(variants, output)
    for item, code in zip(isolated["files"], ["unmapped_column_style", "unmapped_font_attributes", "unmapped_row_style"], strict=True):
        check_file(item, variants, output)
        assert item["classification"] == "needs_repair" and item["repair_counts"] == {code: 1}
        assert item["structure"] == files[6]["structure"]


if __name__ == "__main__":
    EXE, SCENARIO, DESTINATION = sys.argv[1:]
    {"fixtures": fixtures, "mixed": mixed, "corpus": corpus}[SCENARIO](Path(DESTINATION))
