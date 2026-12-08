"""Cross-reader acceptance checks. Only Python's standard library is required."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
from xml.etree import ElementTree as ET
from zipfile import ZipFile, ZIP_DEFLATED

FIXTURES = Path(__file__).resolve().parent / "fixtures"
S = "http://purl.oclc.org/ooxml/spreadsheetml/main"
R = "http://purl.oclc.org/ooxml/officeDocument/relationships"
PKG = "http://schemas.openxmlformats.org/package/2006/relationships"
CT = "http://schemas.openxmlformats.org/package/2006/content-types"
MIME = "application/vnd.openxmlformats-officedocument."
BOOK = "forms/book.xml"
SHEET = "data/grid.xml"
STYLES = "formats/detail.xml"
STRINGS = "text/strings.xml"


def output(path):
    p = subprocess.run([BINARY, path], capture_output=True)
    assert p.returncode == 0, (path, p.stderr)
    return p.stdout


def failure(path):
    p = subprocess.run([BINARY, path], capture_output=True)
    assert p.returncode == 1 and not p.stdout and b"panicked" not in p.stderr, p
    return json.loads(p.stderr)


def typed(kind, v):
    return dict(type=kind, value=v)


EMPTY = dict(type="empty")


def source_sheet(path):
    # The original six openpyxl fixtures each contain one worksheet with inline strings.
    # This reader does not use LayoutIR or any code from the Rust parser.
    with ZipFile(path) as z:
        xml = ET.fromstring(z.read("xl/worksheets/sheet1.xml"))
    cells, formulas, columns = {}, {}, {}
    for c in xml.findall("./{*}sheetData/{*}row/{*}c"):
        ref = c.attrib["r"]
        f = c.find("{*}f")
        v = c.find("{*}v")
        inline = c.find("{*}is")
        if f is not None:
            formulas[ref] = f.text
        elif inline is not None:
            cells[ref] = typed("string", "".join(inline.itertext()))
        elif v is not None:
            assert c.get("t", "n") == "n", ref
            cells[ref] = typed("number", float(v.text))
    for c in xml.findall("./{*}cols/{*}col"):
        for i in range(int(c.attrib["min"]), int(c.attrib["max"]) + 1):
            columns[str(i)] = float(c.attrib["width"])
    merges = sorted(m.attrib["ref"] for m in xml.findall("./{*}mergeCells/{*}mergeCell"))
    return cells, formulas, columns, merges


def forms(tmp):
    manifest = json.loads((FIXTURES / "manifest.json").read_text())
    structure = json.loads((FIXTURES / "structure_manifest.json").read_text())
    assert set(manifest) == set(structure) == {p.name for p in FIXTURES.glob("*.xlsx")}
    assert len(manifest) == 6
    totals = [0] * 4
    for name, meta in structure.items():
        cells, formulas, widths, merges = source_sheet(FIXTURES / name)
        assert len(cells) + len(formulas) == meta["cells_with_values"], name
        assert len(formulas) == meta["formulas"] and len(merges) == meta["merges"]
        assert formulas.keys() == manifest[name].keys()
        for cached in (False, True):
            path = (FIXTURES / "cached" if cached else FIXTURES) / name
            data = output(path)
            assert data == output(path), ("nondeterministic CLI", path)
            [sheet] = json.loads(data)["sheets"]
            assert sheet["name"] == meta["sheet"] and sheet["visibility"] == "visible"
            by_ref = {c["ref"]: c for c in sheet["cells"]}
            assert len(by_ref) == len(sheet["cells"]), "duplicate physical cells"
            assert {r: c["value"] for r, c in by_ref.items() if c["value"] != EMPTY} == cells, path
            assert {r: c["formula"] for r, c in by_ref.items() if c["formula"] is not None} == formulas, path
            assert sorted(sheet["merges"]) == merges and sheet["columns"] == widths, path
            assert {r: c["cached_value"] for r, c in by_ref.items() if c["cached_value"] is not None} == (
                {r: typed("number", v) for r, v in manifest[name].items()} if cached else {}
            ), path
            assert sheet["page"]["paper_size"] == 9 and sheet["page"]["orientation"] == meta["orientation"]
            if not cached and name == "sample_grid_form.xlsx":
                assert len(widths) == 32 and set(widths.values()) == {2.2}
                assert by_ref["G2"]["number_format"] == '[$-ja-JP]ggge"年"m"月"d"日"'
        totals = [a + b for a, b in zip(totals, (len(cells), len(formulas), len(merges), len(widths)))]
    assert totals[1] == 22
    print("6 original/cached pairs: values {}, formulas/caches {}, merges {}, column widths {}".format(*totals))


def rels(entries):
    elements = []
    for ident, kind, target, mode in entries:
        uri = kind if kind.startswith("http://") else f"{R}/{kind}"
        elements.append(f'<Relationship Id="{ident}" Type="{uri}" Target="{target}" {mode}/>')
    return f'<Relationships xmlns="{PKG}">{"".join(elements)}</Relationships>'


def worksheet(body):
    return f'<q:worksheet xmlns:q="{S}" xmlns="{S}" xmlns:link="{R}">{body}</q:worksheet>'


def book_xml(sheets=None, other="", props=""):
    if sheets is None:
        sheets = '<sheet name="表" sheetId="1" p:id="s"/>'
    return f'<workbook xmlns="{S}" xmlns:p="{R}">{props}<sheets>{sheets}</sheets>{other}</workbook>'


def parts(body="", *, book=None, sheets=None, more_types=None, more_rels=()):
    types = {BOOK: MIME + "spreadsheetml.sheet.main+xml", SHEET: MIME + "spreadsheetml.worksheet+xml"}
    types.update(more_types or {})
    content_types = "".join(f'<ct:Override PartName="/{p}" ContentType="{t}"/>' for p, t in types.items())
    return {
        "[Content_Types].xml": f'<ct:Types xmlns:ct="{CT}"><ct:Default Extension="xml" ContentType="application/xml"/>{content_types}</ct:Types>',
        "_rels/.rels": rels([("start", "officeDocument", "/" + BOOK, "")]),
        BOOK: book if book is not None else book_xml(sheets),
        "forms/_rels/book.xml.rels": rels([("s", "worksheet", "../data/./grid.xml", ""), *more_rels]),
        SHEET: worksheet(body),
    }


def archive(path, files):
    with ZipFile(path, "w", compression=ZIP_DEFLATED, compresslevel=1) as z:
        for part, content in files.items():
            z.writestr(part, content)
    return path


def strict_workbook(tmp):
    styles = f'''<styleSheet xmlns="{S}">
    <numFmts><numFmt numFmtId="176" formatCode="yyyy/mm/dd"/></numFmts>
    <fonts><font/><font><name val="明朝"/><sz val="13.5"/><b/><i/></font></fonts>
    <fills><fill/><fill><patternFill patternType="solid"><fgColor rgb="FF88AA00"/></patternFill></fill></fills>
    <borders><border/><border><top style="thin"/><left style="medium"/></border>
    <border><right style="double"/></border><border><bottom style="dashed"/></border></borders>
    <cellStyleXfs><xf/><xf fontId="1" fillId="1"><alignment horizontal="right" wrapText="1"/></xf></cellStyleXfs>
    <cellXfs><xf/><xf xfId="1" borderId="1" numFmtId="176"/><xf borderId="2"/><xf borderId="3"/>
    <xf numFmtId="14"/></cellXfs></styleSheet>'''
    sst = f'''<z:sst xmlns:z="{S}"><z:si><z:r><z:t xml:space="preserve"> &#65;&amp;</z:t></z:r>
    <z:rPh sb="0" eb="1"><z:t>かな</z:t></z:rPh><z:r><z:t>&#x65E5;_x000D__x005F_x000D__xD83D__xDE00_ </z:t></z:r></z:si>
    <z:si><z:r><z:t>_x00</z:t></z:r><z:r><z:t>0D_</z:t></z:r></z:si></z:sst>'''
    formula = 'LOG10(C3)+$A3+C$2+$A$1+SUM(C3:D4)+&quot;A1&quot;+\'A1\'!B2+A1!B2+SUM(A:C)+SUM(2:4)+Table1[A1]'
    body = f'''<dimension ref="A1:XFD1048576"/><sheetPr><pageSetUpPr fitToPage="1"/></sheetPr>
    <sheetFormatPr defaultColWidth="9.5" defaultRowHeight="15"/><cols><col min="2" max="3" width="2.2" hidden="true"/></cols>
    <sheetData><row hidden="1" ht="22.5"><c t="s" s="1"><v>0</v></c><c s="2"/><c t="inlineStr"><is>
    <r><t>本</t></r><rPh><t>もと</t></rPh><r><t><![CDATA[ 文]]></t></r></is></c><c t="b"><v>1</v></c>
    <c t="d" s="1"><v>1904-01-02T12:00:00</v></c><c t="d"><v>1904-02-29</v></c>
    <c t="str"><v>text</v></c><c s="4"><v>45200</v></c><c><f t="shared" si="3"/><v>7</v></c></row>
    <row><c s="3"/><c s="3"/><c r="E2" t="e"><v>#N/A</v></c><c t="e"><v>#DIV/0!</v></c>
    <c t="e"><f>A1</f><v>#REF!</v></c><c t="str"><f>"a"</f><v>a</v></c></row>
    <row r="4"><c r="H4"><f t="shared" si="3" ref="H1:I4">{formula}</f><v>5</v></c>
    <c><f t="array" ref="I4:I5">_xlfn.XLOOKUP(A1,B1,C1)</f></c></row>
    <row><c><f t="shared" si="4">LOG10(A1)+"A1"+'A1'!A1</f></c></row>
    <row><c/><c><f t="shared" si="4"/></c></row></sheetData>
    <mergeCells><mergeCell ref="A1:B2"/></mergeCells>
    <pageMargins left=".4" right=".5" top=".6" bottom=".7" header=".1" footer=".2"/>
    <pageSetup paperSize="9" orientation="landscape" fitToWidth="2" fitToHeight="3"/>
    <rowBreaks><brk id="12"/></rowBreaks><colBreaks><brk id="5"/></colBreaks>
    <extLst><row xmlns="urn:unrelated"><c r="XFD1048576"/></row></extLst>'''
    names = '<definedNames><definedName name="_xlnm.Print_Area" localSheetId="0">\'A,B\'!$A$1:$C$4,\'A,B\'!$E$1:$E$5</definedName></definedNames>'
    sheets = '<sheet name="A,B" sheetId="7" state="veryHidden" p:id="s"/><sheet name="控" sheetId="9" state="hidden" p:id="s2"/>'
    files = parts(body, book=book_xml(sheets, names, '<workbookPr date1904="1"/>'),
                  more_types={STYLES: MIME + "spreadsheetml.styles+xml", STRINGS: MIME + "spreadsheetml.sharedStrings+xml"},
                  more_rels=[("st", "styles", "/" + STYLES, ""), ("ss", "sharedStrings", "../" + STRINGS, ""),
                             ("s2", "worksheet", "../data/other.xml", "")])
    other = worksheet('''<sheetFormatPr zeroHeight="1"/><cols><col min="1" max="1" style="2"/></cols>
    <sheetData><row hidden="0"><c t="b"><f>TRUE()</f><v>1</v></c></row>
    <row><c t="s"><v>1</v></c><c t="inlineStr"><is><r><t>_x00</t></r><r><t>0D_</t></r>
    <r><t>_x00<![CDATA[0D_]]></t></r></is></c></row>
    <row s="1" customFormat="0"><c/></row><row s="1"><c/></row>
    <row s="1" customFormat="1"><c/><c s="3"/></row></sheetData>''')
    files.update({STYLES: styles, STRINGS: sst, "data/other.xml": other})
    return archive(tmp / "strict.xlsx", files)


def layout_workbook(tmp):
    styles = f'''<styleSheet xmlns="{S}">
    <numFmts><numFmt numFmtId="14" formatCode="dd.mm.yyyy"/>
    <numFmt numFmtId="200" formatCode="0&quot; &amp; _x5186_&quot;"/></numFmts>
    <cellStyleXfs><xf/><xf numFmtId="200"/></cellStyleXfs>
    <cellXfs><xf/><xf xfId="1" numFmtId="14" applyNumberFormat="0"/>
    <xf xfId="1" numFmtId="56" applyNumberFormat="1"/><xf numFmtId="14"/><xf numFmtId="58"/>
    <xf xfId="1"/></cellXfs></styleSheet>'''
    sheets = '''<sheet name="O'Brien,!表" sheetId="7" p:id="s"/><sheet name="控" sheetId="20" p:id="s2"/>'''
    names = '''<definedNames><definedName name="_xlnm.Print_Titles" localSheetId="1">控!$1:$1</definedName>
    <definedName name="_xlnm.Print_Area">控!$B$2:$D$4</definedName>
    <definedName name="_xlnm.Print_Area" localSheetId="0">'O''Brien,!表'!$A$3:$C$3,'O''Brien,!表'!$F:$G,
    OFFSET('O''Brien,!表'!$A$3,0,0,2,IF("a,b!"="a,b!",3,1)),$9:$10</definedName></definedNames>'''
    body = '''<sheetFormatPr baseColWidth="8" defaultColWidth="9.25" defaultRowHeight="15.75" zeroHeight="1"/>
    <cols><col min="2" max="3" width="3.125" hidden="true" style="2"/>
    <col min="4" max="4" width="0" hidden="false"/><col min="16384" max="16384" hidden="1"/></cols>
    <sheetData><row r="3" hidden="false" ht="0"><c s="1"><v>123</v></c><c/>
    <c r="D3" t="d"><v>2024-03-01T12:15:00Z</v></c><c s="5"><v>10</v></c></row>
    <row ht="22.25" hidden="true" s="3" customFormat="1"><c/><c s="4"/></row>
    <row r="8" s="1" customFormat="0"><c r="B8"/></row></sheetData>
    <mergeCells><mergeCell ref="E7:F8"/><mergeCell ref="A3:C3"/></mergeCells>
    <rowBreaks><brk id="4" man="1"/><brk id="9" man="0"/></rowBreaks>
    <colBreaks><brk id="2" man="1"/><brk id="5" man="1"/></colBreaks>'''
    second = "data/copy.xml"
    files = parts(body, book=book_xml(sheets, names), more_types={
        STYLES: MIME + "spreadsheetml.styles+xml", second: MIME + "spreadsheetml.worksheet+xml"},
        more_rels=[("st", "styles", "/" + STYLES, ""), ("s2", "worksheet", "/" + second, "")])
    files.update({STYLES: styles, second: worksheet("<sheetData/>")})
    return archive(tmp / "layout.xlsx", files)


def spreadsheet(tmp):
    doc = json.loads(output(strict_workbook(tmp)))
    first, second = doc["sheets"]
    assert doc["page_defaults"]["paper_size"] == 1 and doc["page_defaults"]["fit_to_width"] == 1
    assert doc["date_1904"] and [first["visibility"], second["visibility"]] == ["veryHidden", "hidden"]
    assert (first["max_row"], first["max_column"], first["declared_dimension"]) == (6, 9, "A1:XFD1048576")
    assert first["hidden_columns"] == [2, 3] and first["hidden_rows"] == [1]
    assert first["rows"] == {"1": 22.5} and first["columns"] == {"2": 2.2, "3": 2.2}
    assert first["default_column_width"] == 9.5 and first["default_row_height"] == 15
    assert second["default_rows_hidden"] and second["visible_rows"] == [1]
    assert second["cells"][0]["cached_value"] == typed("boolean", True)
    controls = {cell["ref"]: cell for cell in second["cells"]}
    assert controls["A2"]["value"] == typed("string", "_x000D_")
    assert controls["B2"]["value"] == typed("string", "_x000D_\r")
    assert controls["A3"]["style"]["borders"] == controls["A4"]["style"]["borders"] == {"right": "double"}
    assert controls["A5"]["style"]["borders"] == {"top": "thin", "left": "medium"}
    assert controls["B5"]["style"]["borders"] == {"bottom": "dashed"}
    assert first["merges"] == ["A1:B2"]
    assert first["page"] == dict(orientation="landscape", paper_size=9, use_printer_defaults=True, fit_to_page=True, fit_to_width=2,
                                 fit_to_height=3, print_areas=["A1:C4", "E1:E5"], row_breaks=[12], column_breaks=[5],
                                 margins=dict(top=.6, bottom=.7, left=.4, right=.5, header=.1, footer=.2))
    c = {v["ref"]: v for v in first["cells"]}
    assert c["A1"]["value"] == typed("string", " A&日\r_x000D_😀 ")
    assert c["C1"]["value"] == typed("string", "本 文") and c["D1"]["value"] == typed("boolean", True)
    assert c["E1"]["value"] == typed("number", 1.5) and c["E1"]["number_format"] == "yyyy/mm/dd"
    assert c["F1"]["value"] == typed("number", 59) and c["F1"]["number_format"] == "yyyy-mm-dd"
    assert c["G1"]["value"] == typed("string", "text") and c["H1"]["number_format"] == "mm-dd-yy"
    assert c["E2"]["value"] == typed("error", "#N/A") and c["F2"]["value"] == typed("error", "#DIV/0!")
    assert c["G2"]["cached_value"] == typed("error", "#REF!") and c["H2"]["cached_value"] == typed("string", "a")
    assert c["A1"]["style"]["font"] == dict(name="明朝", size=13.5, bold=True, italic=True)
    assert c["A1"]["style"]["alignment"] == dict(horizontal="right", wrap_text=True)
    assert c["A1"]["style"]["fill"]["foreground"] == {"rgb": "FF88AA00"}
    assert c["A1"]["style"]["borders"] == {"top": "thin", "left": "medium"}
    assert c["B1"]["style"]["borders"] == {"right": "double"}
    assert c["A2"]["style"]["borders"] == c["B2"]["style"]["borders"] == {"bottom": "dashed"}
    assert c["I1"]["formula"] == 'LOG10(#REF!)+#REF!+D$2+$A$1+SUM(#REF!:E1)+"A1"+\'A1\'!#REF!+A1!#REF!+SUM(B:D)+SUM(#REF!:1)+Table1[A1]', c["I1"]
    assert c["B6"]["formula"] == 'LOG10(B2)+"A1"+\'A1\'!B2'
    assert c["I4"]["formula"] == "_xlfn.XLOOKUP(A1,B1,C1)" and c["I4"]["cached_value"] is None
    assert [(w["code"], w["location"]) for w in doc["warnings"]] == [
        ("array_formula", SHEET + "#I4"), ("unknown_function", SHEET + "#I4")]


def cell_style_precedence(tmp):
    styles = f'''<styleSheet xmlns="{S}"><borders>
    <border/><border><top style="thin"/></border><border><right style="double"/></border>
    <border><bottom style="dashed"/></border></borders>
    <cellXfs><xf/><xf borderId="1" numFmtId="2"/><xf borderId="2" numFmtId="9"/>
    <xf borderId="3" numFmtId="3"/></cellXfs></styleSheet>'''
    body = '''<cols><col min="2" max="4" style="2"/></cols><sheetData>
    <row r="1" s="1" customFormat="1"><c r="A1"/><c r="B1"/><c r="C1" s="0"/><c r="D1" s="3"/></row>
    <row r="2" s="1"><c r="A2"/><c r="B2"/></row>
    <row r="3" s="1" customFormat="0"><c r="A3"/><c r="B3"/></row>
    <row r="4"><c r="A4"/><c r="B4"/></row>
    <row r="5" customFormat="true"><c r="B5"/></row></sheetData>'''
    files = parts(body, more_types={STYLES: MIME + "spreadsheetml.styles+xml"},
                  more_rels=[("st", "styles", "/" + STYLES, "")])
    files[STYLES] = styles
    [sheet] = json.loads(output(archive(tmp / "cell-style-precedence.xlsx", files)))["sheets"]

    default = ("General", {})
    row = ("0.00", {"top": "thin"})
    column = ("0%", {"right": "double"})
    explicit = ("#,##0", {"bottom": "dashed"})
    expected = {
        "A1": row, "B1": row, "C1": default, "D1": explicit,
        "A2": default, "B2": column,
        "A3": default, "B3": column,
        "A4": default, "B4": column,
        "B5": default,
    }
    actual = {c["ref"]: (c["number_format"], c["style"]["borders"]) for c in sheet["cells"]}
    assert actual.keys() == expected.keys()
    for ref, style in expected.items():
        assert actual[ref] == style, (ref, actual[ref], style)


def stamp_parts():
    import struct
    import zlib

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    def pixel(rgba):
        return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 1, 1, 8, 6, 0, 0, 0))
                + chunk(b"IDAT", zlib.compress(b"\x00" + rgba)) + chunk(b"IEND", b""))

    art, image = "sketch/stamps.xml", "assets/seal.png"
    mark = "assets/mark.png"
    files = parts('''<sheetData/><drawing link:id="d"/><conditionalFormatting sqref="A2:A5"/>
              <dataValidations><dataValidation sqref="C3"/></dataValidations>''',
                  more_rels=[("macro", "http://schemas.microsoft.com/office/2006/relationships/vbaProject",
                              "../macro/vbaProject.bin", "")],
                  more_types={BOOK: "application/vnd.ms-excel.sheet.macroEnabled.main+xml",
                              art: MIME + "drawing+xml", image: "image/png", mark: "image/png",
                              "macro/vbaProject.bin": "application/vnd.ms-office.vbaProject",
                              "data/p.xml": MIME + "spreadsheetml.pivotTable+xml",
                              "ext/book.xml": MIME + "spreadsheetml.externalLink+xml",
                              "stale.xml": MIME + "spreadsheetml.calcChain+xml"})
    files["data/_rels/grid.xml.rels"] = rels([("d", "drawing", "../" + art, ""),
                                               ("outside", "hyperlink", "https://example.invalid/", 'TargetMode="External"')])
    files["sketch/_rels/stamps.xml.rels"] = rels([("stamp", "image", "/" + image, ""),
                                                  ("mark", "image", "../" + mark, "")])
    picture = '<pic><blipFill><a:blip l:embed="stamp"/></blipFill></pic>'
    start = '<from><col>1</col><colOff>2</colOff><row>3</row><rowOff>4</rowOff></from>'
    end = '<to><row>9</row><col>4</col><rowOff>11</rowOff><colOff>12</colOff></to>'
    files[art] = f'''<wsDr xmlns="http://purl.oclc.org/ooxml/drawingml/spreadsheetDrawing"
       xmlns:a="http://purl.oclc.org/ooxml/drawingml/main" xmlns:l="{R}">
       <twoCellAnchor>{start}{end}{picture}</twoCellAnchor>
       <oneCellAnchor>{start}<ext cx="24000" cy="48000"/>{picture}</oneCellAnchor>
       <absoluteAnchor><pos x="1" y="2"/><ext cx="3" cy="4"/>{picture}</absoluteAnchor>
       <twoCellAnchor>{start}{end}<sp/></twoCellAnchor>
       <twoCellAnchor><from><col>26</col><colOff>0</colOff><row>0</row><rowOff>0</rowOff></from>
       <to><col>16383</col><colOff>42</colOff><row>1048575</row><rowOff>17</rowOff></to>
       {picture.replace('l:embed="stamp"', 'l:embed="mark"')}</twoCellAnchor></wsDr>'''
    files["stale.xml"] = f'<calcChain xmlns="{S}"><c r="XFD1000000" i="99"/></calcChain>'
    files.update({image: pixel(b"\xff\x00\x00\xff"), mark: pixel(b"\x00\x00\xff\xff"),
                  "macro/vbaProject.bin": b"dummy", "data/p.xml": "<pivotTableDefinition/>",
                  "ext/book.xml": "<externalLink/>", "notes/extra.xml": "<extra/>"})
    return files


def drawings(tmp):
    files = stamp_parts()
    path = archive(tmp / "stamps.xlsx", files)
    data = output(path)
    assert data == output(path)
    # ZIP central directory order does not affect the processing order.
    assert data == output(archive(tmp / "reversed.xlsx", dict(reversed(list(files.items())))))
    doc = json.loads(data)
    assert {w["code"] for w in doc["warnings"]} == {
        "vba_project", "drawing", "pivot_table", "conditional_formatting", "data_validation", "external_link", "unknown_part"}
    assert all(w["location"] and w["severity"] == "warning" for w in doc["warnings"])
    images = doc["sheets"][0]["images"]
    assert [im["part"] for im in images] == ["assets/seal.png"] * 3 + ["assets/mark.png"]
    assert all(im["sha256"] == hashlib.sha256(files[im["part"]]).hexdigest() for im in images)
    two, one, absolute, other = [im["anchor"] for im in images]
    assert two["kind"] == "twoCellAnchor" and two["from"] == dict(cell="B4", column_offset=2, row_offset=4)
    assert two["to"] == dict(cell="E10", column_offset=12, row_offset=11)
    assert one["from"] == two["from"] and one["extent"] == [24000, 48000]
    assert absolute["position"] == [1, 2] and absolute["extent"] == [3, 4]
    assert (other["from"]["cell"], other["to"]["cell"]) == ("AA1", "XFD1048576")


def font_defaults_workbook(tmp):
    styles = f'''<styleSheet xmlns="{S}">
    <numFmts><numFmt numFmtId="177" formatCode="0&quot;円&quot;"/></numFmts>
    <fonts><font/><font><name val="カ&#x3099;"/><color theme="4" tint="-0.125"/>
      <u val="doubleAccounting"/><strike/><family val="0"/><charset val="128"/><scheme val="major"/></font>
    <font><color auto="1"/><u val="none"/><strike val="0"/><family val="2"/><charset val="0"/><scheme val="none"/></font>
    <font><color indexed="23"/><u/></font><font><color rgb="FF102030"/><u val="double"/></font></fonts>
    <fills><fill/><fill><patternFill patternType="solid"><fgColor rgb="FFFFFF00"/></patternFill></fill></fills>
    <borders><border/><border diagonalUp="1"><diagonal style="thin"/></border></borders>
    <cellStyleXfs><xf/><xf fontId="1" fillId="1" borderId="1" numFmtId="177">
      <alignment indent="0" textRotation="45" shrinkToFit="1"/><protection locked="0" hidden="1"/></xf></cellStyleXfs>
    <cellXfs><xf/><xf xfId="1" fontId="2" applyFont="false" applyAlignment="0" applyProtection="0">
      <alignment textRotation="0"/><protection locked="1"/></xf>
    <xf fontId="2"/><xf fontId="3"/><xf fontId="4"/><xf xfId="1"/></cellXfs></styleSheet>'''
    body = '''<cols><col min="2" max="3" style="1"/><col min="4" max="4" style="5"/>
    <col min="6" max="6" style="2"/></cols><sheetData>
    <row s="2" customFormat="0"><c/><c/><c/><c s="0"/><c s="3"/><c/></row>
    <row s="2" customFormat="true"><c/><c s="1"/><c s="3"/><c s="4"/></row>
    <row s="2"><c r="B3"/></row><row customFormat="1"><c r="B4"/></row>
    <row s="0" customFormat="1"><c r="B5"/></row><row r="7" s="1" customFormat="1"/></sheetData>'''
    empty = "data/empty.xml"
    files = parts(body, sheets='<sheet name="表" sheetId="1" p:id="s"/><sheet name="空" sheetId="2" p:id="s2"/>',
                  more_types={STYLES: MIME + "spreadsheetml.styles+xml", empty: MIME + "spreadsheetml.worksheet+xml"},
                  more_rels=[("st", "styles", "/" + STYLES, ""), ("s2", "worksheet", "/" + empty, "")])
    files[STYLES] = styles
    files[empty] = worksheet('<cols><col min="16384" max="16384" style="1"/></cols>'
                             '<sheetData><row r="1048576" s="2" customFormat="1"/></sheetData>')
    return archive(tmp / "font-defaults.xlsx", files)


def appearance_workbook(tmp):
    styles = f'''<styleSheet xmlns="{S}">
    <fonts><font/><font><name val="_x660E_朝 &amp; Co"/><sz val="13.25"/><b/><i val="false"/></font>
    <font><name val="Sans"/><sz val="9"/><b val="0"/><i val="1"/></font></fonts>
    <fills><fill><patternFill patternType="none"/></fill>
    <fill><patternFill patternType="darkGrid"><fgColor theme="4" tint="-0.25"/><bgColor rgb="FF123456"/></patternFill></fill>
    <fill><patternFill patternType="solid"><fgColor indexed="13"/><bgColor auto="1"/></patternFill></fill>
    <fill><gradientFill/></fill><fill><gradientFill type="path"/></fill></fills>
    <cellStyleXfs><xf/><xf fontId="1" fillId="1"><alignment horizontal="left" vertical="distributed" indent="2" wrapText="1"/></xf></cellStyleXfs>
    <cellXfs><xf/><xf xfId="1" fontId="2" fillId="2" applyFont="0" applyFill="false" applyAlignment="0">
    <alignment horizontal="center" vertical="bottom" indent="8"/></xf>
    <xf xfId="1" fontId="2" fillId="2" applyFont="1" applyFill="true" applyAlignment="1">
    <alignment horizontal="right" vertical="top" indent="0" wrapText="false"/></xf>
    <xf xfId="1" fillId="3"><alignment vertical="center"/></xf>
    <xf fillId="4"><alignment horizontal="centerContinuous" wrapText="1"/></xf></cellXfs>
    <dxfs><dxf><fill><patternFill patternType="solid"><fgColor rgb="FFFF0000"/></patternFill></fill></dxf></dxfs>
    </styleSheet>'''
    body = '''<cols><col min="2" max="2" style="2"/></cols><sheetData>
    <row s="1" customFormat="1"><c/><c s="2"><v>5</v></c><c s="3"/><c s="4"/><c s="0"/></row>
    <row s="1" customFormat="0"><c/><c/></row></sheetData>
    <conditionalFormatting sqref="B1"><cfRule type="cellIs" priority="1" dxfId="0" operator="greaterThan">
    <formula>0</formula></cfRule></conditionalFormatting>'''
    files = parts(body, more_types={STYLES: MIME + "spreadsheetml.styles+xml"},
                  more_rels=[("style", "styles", "../" + STYLES, "")])
    files[STYLES] = styles
    return archive(tmp / "appearance.xlsx", files)


def warnings_workbook(tmp):
    names = '<definedNames><definedName name="_xlnm.Print_Area">Missing!$B$2</definedName></definedNames>'
    sheets = '<sheet name="表" sheetId="1" p:id="s"/><sheet name="図" sheetId="2" p:id="chart"/>'
    chart = "data/chart.xml"
    body = '''<sheetData><row><c t="vendorText" s="1"><v>A_x0026_B</v></c>
    <c><f t="shared" si="1" ref="B1:B2">_xlfn.FOO(A1)+_xlfn.FOO(A1)&amp;"_xlfn.QUOTED()"</f></c></row>
    <row><c r="B2"><f t="shared" si="1"/></c></row></sheetData>
    <dataValidations><dataValidation sqref="A1"/><dataValidation sqref="A1"/></dataValidations>'''
    files = parts(body, book=book_xml(sheets, names),
                  more_types={STYLES: MIME + "spreadsheetml.styles+xml", "unused.xml": MIME + "drawing+xml",
                              chart: MIME + "spreadsheetml.chartsheet+xml"},
                  more_rels=[("st", "styles", "/" + STYLES, ""), ("chart", "chartsheet", "/" + chart, "")])
    files[STYLES] = f'<styleSheet xmlns="{S}"><cellXfs><xf/><xf numFmtId="777"/></cellXfs></styleSheet>'
    files["unused.xml"] = '<wsDr xmlns="http://purl.oclc.org/ooxml/drawingml/spreadsheetDrawing"/>'
    files[chart] = f'<chartsheet xmlns="{S}"/>'
    return archive(tmp / "warnings.xlsx", files)


def field_parts(tmp):
    # Part names deliberately differ from Excel's defaults. Generic XML has
    # semantic meaning only when an internal customXml relationship says so.
    expected = {
        "parts/driver.bin": (MIME + "spreadsheetml.printerSettings", "printer_settings"),
        "parts/widget.xml": ("application/vnd.ms-excel.controlproperties+xml", "form_control"),
        "parts/shape.vml": (MIME + "vmlDrawing", "vml_drawing"),
        "parts/messages.xml": (MIME + "spreadsheetml.comments+xml", "cell_comments"),
        "parts/metadata.xml": (MIME + "customXmlProperties+xml", "custom_xml"),
        "parts/features.xml": ("application/vnd.ms-excel.featurepropertybag+xml", "feature_property_bag"),
        "parts/data.xml": ("application/xml", "custom_xml"),
        "parts/other.xml": ("application/xml", "unknown_part"),
    }
    files = parts(more_types={p: mime for p, (mime, _) in expected.items()},
                  more_rels=[("custom", "customXml", "../parts/data.xml", "")])
    files.update(dict.fromkeys(expected, "<root/>"))
    doc = json.loads(output(archive(tmp / "field-parts.xlsx", files)))
    assert [(w["location"], w["code"], w["severity"]) for w in doc["warnings"]] == [
        (path, code, "warning") for path, (_, code) in sorted(expected.items())]

    styles = ('<styleSheet xmlns="' + S + '"><borders><border/>'
              '<border diagonalDown="1"><diagonal style="double"/></border>'
              '<border diagonalUp="1" diagonalDown="1"><diagonal style="thin"/></border>'
              '</borders><cellXfs><xf/><xf borderId="1"/><xf borderId="2"/></cellXfs></styleSheet>')
    files = parts('<sheetData><row><c/><c s="1"/><c s="2"/></row></sheetData>',
                  more_rels=[("st", "styles", "/" + STYLES, "")],
                  more_types={STYLES: MIME + "spreadsheetml.styles+xml"})
    files[STYLES] = styles
    cells = json.loads(output(archive(tmp / "diagonals.xlsx", files)))["sheets"][0]["cells"]
    assert [c["style"].get("diagonal_direction") for c in cells] == [None, "down", "both"]


def errors(tmp):
    path = tmp / "broken.xlsx"
    encrypted = FIXTURES / "errors" / "encrypted_inspection.xlsx"
    assert "OLE2" in failure(encrypted)["message"]
    for content in (b"", b"PK\x03\x04truncated ZIP"):
        path.write_bytes(content)
        failure(path)
    for files, reason in [
        (parts(sheets=""), "no sheets"),
        (parts(sheets='<sheet name="表" p:id="missing"/>'), "missing relationship"),
        ({k: v for k, v in parts().items() if k != SHEET}, "missing internal sheet"),
        (parts() | {SHEET: "<q>"}, "root element"),
        (parts() | {SHEET: worksheet("<sheetData></bad>")}, "expected </sheetData>"),
        (parts() | {"unused.xml": "<unclosed>"}, "unclosed"),
        (parts() | {SHEET: '<!DOCTYPE worksheet>' + worksheet("")}, "DTD"),
        (parts() | {SHEET: '<!DOCTYPE worksheet SYSTEM "urn:unavailable">' + worksheet("")}, "DTD"),
        (parts() | {SHEET: worksheet("<sheetData>&undefined;</sheetData>")}, "undeclared"),
        (parts() | {SHEET: worksheet('<sheetData x="1" x="2"/>')}, "duplicate"),
        (parts() | {SHEET: worksheet("<unbound:c/>")}, "unbound"),
        (parts() | {SHEET: worksheet("<sheetData/>") + "<second/>"}, "multiple"),
        (parts() | {SHEET: worksheet("<sheetData>\x01</sheetData>")}, "character"),
        (parts() | {SHEET: worksheet("<sheetData>&#x110000;</sheetData>")}, "character"),
        (parts('<sheetData><row><c t="s"><v>7</v></c></row></sheetData>'), "shared string"),
        (parts('<sheetData><row><c><f t="shared" si="1"/></c></row></sheetData>'), "missing shared formula"),
        (parts('<sheetData><row><c r="XFE1"/></row></sheetData>'), "invalid column"),
        (parts('<cols><col min="1" max="4294967295"/></cols>'), "column interval"),
    ]:
        err = failure(archive(path, files))
        assert reason in err["message"], (reason, err)
    err = failure(archive(path, parts() | {SHEET: '<?xml version="1.0" encoding="Shift_JIS"?>' + worksheet("")}))
    assert [(w["code"], w["location"], w["severity"]) for w in err["warnings"]] == [
        ("unsupported_encoding", SHEET, "error")]
    # The 1900 date system reserves serial 60, even when t=d contains an ISO date.
    body = '<sheetData><row><c t="d"><v>1900-02-28</v></c><c t="d"><v>1900-03-01</v></c></row></sheetData>'
    cells = json.loads(output(archive(path, parts(body))))["sheets"][0]["cells"]
    assert [c["value"]["value"] for c in cells] == [59, 61]


def limit(tmp):
    path = archive(tmp / "over-limit.xlsx", parts())
    with ZipFile(path, "a", compression=ZIP_DEFLATED, compresslevel=1) as z:
        # A real compressed entry, written in chunks. Its expanded size is exactly
        # the limit before even counting the mandatory workbook parts.
        with z.open("unused.bin", "w") as file:
            block = bytes(1024 * 1024)
            remaining = int(MAX_EXPANDED)
            while remaining:
                n = min(len(block), remaining)
                file.write(block[:n])
                remaining -= n
    assert "expanded size limit" in failure(path)["message"]


def large(tmp):
    path = tmp / "large.xlsx"
    files = parts()
    del files[SHEET]
    archive(path, files)
    rows = 50_000
    with ZipFile(path, "a", compression=ZIP_DEFLATED, compresslevel=1) as z:
        with z.open(SHEET, "w") as sheet:
            sheet.write(f'<worksheet xmlns="{S}"><dimension ref="A1:XFD1048576"/><sheetData>'.encode())
            padding = b"<!--" + b"." * 2048 + b"-->"
            for i in range(1, rows + 1):
                sheet.write(b"<row>" + padding + f"<c><v>{i}</v></c></row>".encode())
            sheet.write(b"</sheetData></worksheet>")
    with ZipFile(path) as z:
        expanded = z.getinfo(SHEET).file_size
    budget = 80 * 1024 * 1024
    assert expanded > budget
    kwargs = {}
    if sys.platform.startswith("linux"):
        import resource
        def cap():
            resource.setrlimit(resource.RLIMIT_AS, (budget, budget))
        kwargs["preexec_fn"] = cap
    with (tmp / "ir.json").open("w+b") as result:
        p = subprocess.run([BINARY, path], stdout=result, stderr=subprocess.PIPE, **kwargs)
        assert p.returncode == 0, p.stderr
        result.seek(0)
        [sheet] = json.load(result)["sheets"]
    assert (sheet["max_row"], sheet["max_column"]) == (rows, 1)
    assert len(sheet["cells"]) == rows
    assert all(c["ref"] == f"A{i}" and c["value"] == typed("number", i)
               for i, c in enumerate(sheet["cells"], 1))
    print(f"{rows} rows, uncompressed worksheet {expanded} bytes")
    if kwargs:
        print(f"address-space cap {budget} bytes, child peak RSS {resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss} KiB")


if __name__ == "__main__":
    if sys.argv[1] == "write_differential_fixtures":
        strict_workbook(Path(sys.argv[2]))
        layout_workbook(Path(sys.argv[2]))
        appearance_workbook(Path(sys.argv[2]))
        font_defaults_workbook(Path(sys.argv[2]))
        archive(Path(sys.argv[2]) / "stamps.xlsx", stamp_parts())
        warnings_workbook(Path(sys.argv[2]))
        sys.exit(0)
    if sys.argv[1] == "write_strict_fixture":
        strict_workbook(Path(sys.argv[2]))
        sys.exit(0)
    BINARY, CASE, MAX_EXPANDED = sys.argv[1:]
    scratch = FIXTURES.parents[3] / "target" / "conv1-tests"
    scratch.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=scratch) as temp:
        dict(forms=forms, spreadsheet=spreadsheet, cell_style_precedence=cell_style_precedence,
             drawings=drawings, field_parts=field_parts,
             errors=errors, limit=limit, large=large)[CASE](Path(temp))
