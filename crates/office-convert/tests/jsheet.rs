use office_convert::{
    convert::{Comparison, Conversion, Report, convert_xlsx, to_jsheet},
    ir::{self, Warning},
    read_xlsx,
};
use office_core::{
    Document, LayoutSheet, SaveMode, Sheet, SheetFile, load, operations::Evaluator, save,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    process::Command,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn layout(book: &SheetFile, index: usize) -> &LayoutSheet {
    let Sheet::Layout(s) = &book.sheets[index] else {
        panic!("expected layout")
    };
    s
}

fn roundtrip(book: SheetFile) -> SheetFile {
    let doc = Document::Sheet(book);
    let bytes = save(&doc, SaveMode::SingleText).unwrap();
    let restored = load(&bytes).unwrap();
    assert!(doc == restored, "core save/load changed the model");
    assert!(office_core::validate(&restored).is_empty());
    assert!(
        save(&restored, SaveMode::SingleText).unwrap() == bytes,
        "second save changed bytes"
    );
    let Document::Sheet(book) = restored else {
        panic!("expected jsheet")
    };
    book
}

fn expected_scalar(value: &ir::Value) -> Value {
    match value {
        ir::Value::Empty => Value::Null,
        ir::Value::String(s) => json!(s),
        ir::Value::Number(n) => json!(n),
        ir::Value::Boolean(b) => json!(b),
        ir::Value::Error(code) => json!({"x-xlsx:error":code}),
    }
}

fn check_borders(source: &ir::Sheet, sheet: &LayoutSheet, warnings: &[Warning]) {
    let bordered: Vec<_> = source
        .cells
        .iter()
        .filter(|c| !c.style.borders.is_empty())
        .collect();
    assert_eq!(sheet.borders.len(), bordered.len());
    for (cell, saved) in bordered.into_iter().zip(&sheet.borders) {
        assert_eq!(saved.range, cell.reference);
        let mut edges = BTreeMap::new();
        match saved.preset.as_deref().unwrap() {
            "all-thin" | "outer-thick-inner-thin" => {
                let line = if saved.preset.as_deref() == Some("all-thin") {
                    "thin"
                } else {
                    "thick"
                };
                for side in ["top", "bottom", "left", "right"] {
                    edges.insert(side, line);
                }
            }
            "none" => {}
            other => panic!("unexpected preset {other}"),
        }
        for side in ["top", "bottom", "left", "right"] {
            if let Some(line) = saved.extra.get(side) {
                edges.insert(side, line.as_str().unwrap());
            }
        }
        if let Some(unmapped) = saved.extra.get("x-xlsx:unmapped_edges") {
            for (side, line) in unmapped.as_object().unwrap() {
                let location = format!("{}!{}/{side}", source.name, cell.reference);
                assert!(
                    warnings
                        .iter()
                        .any(|w| w.code == "unsupported_border" && w.location == location)
                );
                edges.insert(side, line.as_str().unwrap());
            }
        }
        let expected: BTreeMap<_, _> = cell
            .style
            .borders
            .iter()
            .filter(|(_, line)| line.as_str() != "none")
            .map(|(s, l)| (s.as_str(), l.as_str()))
            .collect();
        assert_eq!(edges, expected, "{}!{}", source.name, cell.reference);
    }
}

/// Check every physical cell, including styled blanks and merge followers.
fn check_fixture(path: &Path) -> (SheetFile, Report) {
    let bytes = fs::read(path).unwrap();
    let ir = read_xlsx(Cursor::new(&bytes)).unwrap();
    let Conversion { sheet_file, report } = convert_xlsx(Cursor::new(&bytes)).unwrap();
    let book = roundtrip(sheet_file);
    assert_eq!(
        book.meta.source.as_ref().unwrap(),
        json!({
            "sha256":format!("{:x}", Sha256::digest(&bytes)),
            "converter_version":concat!("office-convert/", env!("CARGO_PKG_VERSION"))
        })
        .as_object()
        .unwrap()
    );
    assert_eq!(book.sheets.len(), ir.sheets.len());
    let mut evaluator = Evaluator::new(&book);
    for (i, source) in ir.sheets.iter().enumerate() {
        let s = layout(&book, i);
        assert_eq!(s.name, source.name);
        assert_eq!(
            (s.grid.rows, s.grid.columns),
            (source.max_row, source.max_column)
        );
        assert_eq!(s.cells.len(), source.cells.len());
        assert_eq!(
            s.merges.iter().map(|r| &r.range).collect::<Vec<_>>(),
            source.merges.iter().collect::<Vec<_>>()
        );
        let dimensions = s.dimensions.as_ref().unwrap();
        assert_eq!(
            json!(dimensions),
            json!({
                "column_width_unit":"excel_character", "row_height_unit":"pt",
                "default_column_width":source.default_column_width, "base_column_width":source.base_column_width,
                "default_row_height":source.default_row_height, "column_widths":source.columns, "row_heights":source.rows,
            })
        );
        let page = s.grid.page.as_ref().unwrap();
        assert_eq!(page.size.as_deref(), Some("A4"));
        assert_eq!(
            page.orientation.as_deref(),
            Some(source.page.orientation.as_str())
        );
        let print = s.print.as_ref().unwrap();
        assert_eq!(print.fit_to_page, Some(source.page.fit_to_page));
        assert_eq!(
            print.extra["x-xlsx:margins_inches"],
            json!(source.page.margins)
        );
        if !source.page.print_areas.is_empty() {
            assert_eq!(
                print.extra["x-xlsx:print_areas"],
                json!(source.page.print_areas)
            );
        }
        check_borders(source, s, &report.warnings);
        for (original, cell) in source.cells.iter().zip(&s.cells) {
            assert_eq!(cell.reference, original.reference);
            assert_eq!(
                cell.format.as_deref(),
                Some(original.number_format.as_ref())
            );
            if let Some(formula) = &original.formula {
                let check = report
                    .cells
                    .iter()
                    .find(|c| c.sheet == s.name && c.reference == cell.reference)
                    .unwrap();
                assert_eq!(check.formula, *formula);
                assert_eq!(cell.value, format!("={formula}"));
                assert!(!cell.extra.contains_key("x-xlsx:formula"));
                assert_eq!(
                    cell.cached_value,
                    original.cached_value.as_ref().map(expected_scalar)
                );
                assert_eq!(check.cached_value, cell.cached_value);
                if check.evaluated {
                    let calculated = evaluator.layout_cell(s, cell).unwrap();
                    assert_eq!(Some(calculated), check.calculated_value);
                } else {
                    assert_eq!(check.comparison, Comparison::NotCompared);
                    assert!(!check.reasons.is_empty());
                }
            } else {
                assert_eq!(cell.value, expected_scalar(&original.value));
                assert!(cell.cached_value.is_none());
                assert!(!cell.extra.contains_key("x-xlsx:formula"));
            }
        }
    }
    (book, report)
}

#[test]
fn conv2_archive_migrates_losslessly_and_then_saves_byte_identically() {
    let archive = include_bytes!("fixtures/conv2-jsheets.zip");
    let mut zip = ZipArchive::new(Cursor::new(archive)).unwrap();
    assert_eq!(zip.len(), 15);
    for i in 0..zip.len() {
        let mut member = zip.by_index(i).unwrap();
        let mut input = Vec::new();
        member.read_to_end(&mut input).unwrap();
        let mut expected: Value = serde_json::from_slice(&input).unwrap();
        assert_eq!(expected["format_version"], "1.0");
        expected["format_version"] = json!("1.1");
        let doc = load(&input).unwrap();
        let Document::Sheet(book) = &doc else {
            panic!()
        };
        for (index, sheet) in expected["sheets"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .enumerate()
        {
            let sheet = sheet.as_object_mut().unwrap();
            let dimensions = sheet.remove("x-xlsx:dimensions").unwrap();
            let model = layout(book, index);
            assert_eq!(json!(model.dimensions), dimensions);
            sheet.insert("dimensions".into(), dimensions);
            for (cell, loaded) in sheet["cells"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .zip(&model.cells)
            {
                let cell = cell.as_object_mut().unwrap();
                if let Some(old) = cell.remove("x-xlsx:formula") {
                    let expression = format!("={}", old.as_str().unwrap().trim_start_matches('='));
                    let cache = cell.insert("value".into(), json!(expression)).unwrap();
                    if !cache.is_null() {
                        cell.insert("cached_value".into(), cache);
                    }
                }
                assert_eq!(loaded.value, cell["value"]);
                assert_eq!(loaded.cached_value.as_ref(), cell.get("cached_value"));
            }
        }
        let first = save(&doc, SaveMode::SingleText).unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&first).unwrap(),
            expected,
            "{}",
            member.name()
        );
        assert!(
            save(&load(&first).unwrap(), SaveMode::SingleText).unwrap() == first,
            "{}",
            member.name()
        );
    }
}

#[test]
fn six_originals_and_six_cached_forms_match_ir_and_manifest() {
    let manifest: BTreeMap<String, BTreeMap<String, Value>> =
        serde_json::from_slice(&fs::read(fixtures().join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest.len(), 6);
    assert_eq!(manifest.values().map(BTreeMap::len).sum::<usize>(), 22);
    for (file, expected) in &manifest {
        for cached in [false, true] {
            let path = fixtures()
                .join(if cached { "cached" } else { "" })
                .join(file);
            let (_, report) = check_fixture(&path);
            let n = &report.summary;
            assert_eq!(
                (
                    n.total,
                    n.matched,
                    n.mismatched,
                    n.unevaluated,
                    n.needs_review
                ),
                (
                    expected.len(),
                    if cached { expected.len() } else { 0 },
                    0,
                    0,
                    0
                ),
                "{path:?}"
            );
            assert_eq!(report.cells.len(), expected.len());
            for check in &report.cells {
                let r = check.reference.as_str();
                assert!(check.evaluated && !check.needs_review, "{file}!{r}");
                assert!(
                    Evaluator::values_equal(check.calculated_value.as_ref().unwrap(), &expected[r])
                        .unwrap(),
                    "{file}!{r}"
                );
                if cached {
                    assert!(
                        Evaluator::values_equal(check.cached_value.as_ref().unwrap(), &expected[r])
                            .unwrap()
                    );
                    assert_eq!(check.comparison, Comparison::Matched);
                } else {
                    assert_eq!(check.comparison, Comparison::NotCompared);
                    assert!(
                        check.cached_value.is_none()
                            && check.reasons.iter().any(|r| r.code == "missing_cache")
                    );
                }
            }
        }
    }
}

#[test]
fn three_otaru_public_forms_preserve_physical_structure() {
    for (form, cells, merges, columns, rows) in [
        ("construction", 2106, 116, 16384, 60),
        ("goods", 5590, 165, 388, 500),
        ("services", 7230, 118, 388, 500),
    ] {
        let path = fixtures()
            .join("public")
            .join(format!("otaru_invoice_{form}_invoice.xlsx"));
        let (book, report) = check_fixture(&path);
        let s = layout(&book, 0);
        let dims = s.dimensions.as_ref().unwrap();
        assert_eq!(
            (
                book.sheets.len(),
                s.cells.len(),
                s.merges.len(),
                report.summary.total
            ),
            (1, cells, merges, 0)
        );
        assert_eq!(dims.column_widths.len(), columns);
        assert_eq!(dims.row_heights.len(), rows);
        let diagonals: Vec<_> = s
            .borders
            .iter()
            .filter(|b| {
                b.extra
                    .get("x-xlsx:unmapped_edges")
                    .is_some_and(|edges| edges.get("diagonal").is_some())
            })
            .collect();
        assert_eq!(diagonals.len(), if form == "goods" { 18 } else { 0 });
        assert_eq!(
            report
                .warnings
                .iter()
                .filter(|w| w.code == "unsupported_border")
                .count(),
            diagonals.len()
        );
        assert!(
            diagonals
                .iter()
                .all(|b| b.extra["x-xlsx:diagonal_direction"] == "up")
        );
    }
}

#[test]
fn hidden_layout_print_images_and_merge_follower_edges_roundtrip() {
    let mut ir =
        read_xlsx(fs::File::open(fixtures().join("sample_grid_form.xlsx")).unwrap()).unwrap();
    let s = &mut ir.sheets[0];
    s.visibility = "veryHidden".into();
    s.hidden_columns.insert(2);
    s.default_rows_hidden = true;
    s.hidden_rows.insert(8);
    s.visible_rows.insert(9);
    s.columns.clear();
    s.rows.insert(9, 21.5);
    s.base_column_width = Some(8);
    s.default_column_width = None;
    s.default_row_height = None;
    s.page.paper_size = 999;
    s.page.orientation = "default".into();
    s.page.fit_to_width = 0;
    s.page.fit_to_height = 3;
    s.page.row_breaks = vec![11];
    s.page.column_breaks = vec![4];
    s.page.print_areas = vec!["A1:C11".into(), "E1:E2".into()];
    s.merges = vec!["A1:B2".into()];
    s.images.push(ir::Image {
        part: "xl/media/image1.png".into(),
        sha256: "ab".repeat(32),
        anchor: ir::Anchor {
            kind: "twoCellAnchor".into(),
            from: Some(ir::Marker {
                cell: "B4".into(),
                column_offset: 300,
                row_offset: 500,
            }),
            to: Some(ir::Marker {
                cell: "E10".into(),
                column_offset: 20,
                row_offset: 40,
            }),
            ..Default::default()
        },
    });
    for (cell, reference, edges) in [
        (0, "A1", vec![("top", "medium"), ("left", "thin")]),
        (1, "B1", vec![("right", "double")]),
        (2, "A2", vec![("bottom", "thick")]),
        (3, "B2", vec![("bottom", "dashed")]),
    ] {
        let c = &mut s.cells[cell];
        c.reference = reference.into();
        std::rc::Rc::make_mut(&mut c.style).borders = edges
            .into_iter()
            .map(|(k, v)| (k.into(), v.into()))
            .collect();
    }
    s.cells.truncate(4);
    let Conversion { sheet_file, report } = to_jsheet(&ir, [1; 32]).unwrap();
    let book = roundtrip(sheet_file);
    let s = layout(&book, 0);
    assert_eq!(s.extra["x-xlsx:images"], json!(ir.sheets[0].images));
    assert_eq!(
        s.extra["x-xlsx:visibility"],
        json!({"sheet":"veryHidden","hidden_columns":[2],"hidden_rows":[8],"default_rows_hidden":true,"visible_rows":[9]})
    );
    let dims = s.dimensions.as_ref().unwrap();
    assert!(dims.default_column_width.is_none());
    assert!(dims.default_row_height.is_none());
    assert_eq!(dims.base_column_width, Some(8));
    assert_eq!(json!(dims.row_heights[&9]), 21.5);
    assert!(
        s.cells
            .iter()
            .all(|c| !c.extra.contains_key("x-xlsx:dimensions"))
    );
    assert!(s.grid.page.as_ref().unwrap().size.is_none());
    let print = &s.print.as_ref().unwrap().extra;
    for (key, expected) in [
        ("paper_size", json!(999)),
        ("orientation", json!("default")),
        ("row_breaks", json!([11])),
        ("column_breaks", json!([4])),
        ("print_areas", json!(["A1:C11", "E1:E2"])),
        ("fit_pages", json!({"width":0,"height":3})),
    ] {
        assert_eq!(print[&format!("x-xlsx:{key}")], expected);
        assert!(
            report
                .warnings
                .iter()
                .any(|w| w.code == "print_setting_extension" && w.location.ends_with(key))
        );
    }
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.code == "visibility_extension")
    );
    check_borders(&ir.sheets[0], s, &report.warnings);
}

// Keep the relationships and metadata of the sample workbook.
fn workbook_with_parts(parts: &[(&str, &str)]) -> Vec<u8> {
    let mut source =
        ZipArchive::new(fs::File::open(fixtures().join("sample_invoice.xlsx")).unwrap()).unwrap();
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..source.len() {
        let file = source.by_index(i).unwrap();
        if let Some((_, xml)) = parts.iter().find(|(name, _)| *name == file.name()) {
            zip.start_file(file.name(), SimpleFileOptions::default())
                .unwrap();
            zip.write_all(xml.as_bytes()).unwrap();
        } else {
            zip.raw_copy_file(file).unwrap();
        }
    }
    zip.finish().unwrap().into_inner()
}

fn workbook_with_rows(rows: &str) -> Vec<u8> {
    let sheet = format!(
        r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>{rows}</sheetData></worksheet>"#
    );
    workbook_with_parts(&[("xl/worksheets/sheet1.xml", &sheet)])
}

#[test]
fn sparse_style_ranges_and_original_font_spelling_survive_resave() {
    let sheet = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
      <sheetData><row r="1"><c r="A1" s="1"/><c r="B1" s="2"/><c r="C1"/><c r="D1" s="1"/><c r="F1" s="2"/></row>
      <row r="2"><c r="A2" s="3"/></row><row r="3"><c r="A3" s="4"/></row></sheetData>
      <mergeCells><mergeCell ref="A1:B1"/></mergeCells></worksheet>"#;
    let styles = r#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
      <fonts><font/><font><name val="カ&#x3099;"/></font><font><name val="A_x000D_B"/></font></fonts>
      <borders><border/><border><right style="thin"/></border></borders>
      <cellXfs><xf/><xf fontId="1"/><xf fontId="1" borderId="1" numFmtId="14"/>
      <xf><alignment indent="0"/></xf><xf fontId="2"/></cellXfs></styleSheet>"#;
    let bytes = workbook_with_parts(&[
        ("xl/worksheets/sheet1.xml", sheet),
        ("xl/styles.xml", styles),
    ]);
    let converted = convert_xlsx(Cursor::new(bytes)).unwrap();
    let book = roundtrip(converted.sheet_file);
    let font = |s: &str| json!({"name":{"utf8_bytes":s.as_bytes()}, "size":null, "bold":false, "italic":false});
    assert_eq!(
        layout(&book, 0).extra["x-xlsx:cell_styles"],
        json!([
            {"ranges":["A1:B1","D1","F1"], "font":font("カ\u{3099}")},
            {"ranges":["A2"], "alignment":{"horizontal":null, "wrap_text":false, "indent":0}},
            {"ranges":["A3"], "font":font("A\rB")},
        ])
    );
}

#[test]
fn new_border_lines_roundtrip_on_single_mixed_and_merged_cells() {
    let sheet = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
      <sheetData><row r="1"><c r="A1" s="1"/><c r="B1" s="2"/></row>
      <row r="2"><c r="A2" s="3"/><c r="B2" s="4"/></row></sheetData>
      <mergeCells count="1"><mergeCell ref="A1:B1"/></mergeCells></worksheet>"#;
    let styles = r#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
      <borders><border/>
        <border><left style="dashed"/><top style="hair"/><bottom style="dotted"/></border>
        <border><right style="dotted"/></border>
        <border diagonalUp="1"><left style="hair"/><right style="dashDot"/><top style="double"/>
          <bottom style="dashed"/><diagonal style="dotted"/></border>
        <border><left style="hair"/><right style="hair"/><top style="hair"/><bottom style="hair"/></border>
      </borders><cellXfs><xf/><xf borderId="1"/><xf borderId="2"/><xf borderId="3"/><xf borderId="4"/></cellXfs>
      </styleSheet>"#;
    let bytes = workbook_with_parts(&[
        ("xl/worksheets/sheet1.xml", sheet),
        ("xl/styles.xml", styles),
    ]);
    let converted = convert_xlsx(Cursor::new(bytes)).unwrap();
    let book = roundtrip(converted.sheet_file);
    let s = layout(&book, 0);
    assert_eq!(s.merges[0].range, "A1:B1");
    assert_eq!(
        json!(s.borders),
        json!([
            {"range":"A1","preset":"none","left":"dashed","top":"hair","bottom":"dotted"},
            {"range":"B1","preset":"none","right":"dotted"},
            {"range":"A2","preset":"none","left":"hair","top":"double","bottom":"dashed",
             "x-xlsx:unmapped_edges":{"right":"dashDot","diagonal":"dotted"},"x-xlsx:diagonal_direction":"up"},
            {"range":"B2","preset":"none","left":"hair","right":"hair","top":"hair","bottom":"hair"}
        ])
    );
    let warnings: Vec<_> = converted
        .report
        .warnings
        .iter()
        .filter(|w| w.code == "unsupported_border")
        .map(|w| w.location.as_str())
        .collect();
    assert_eq!(
        warnings,
        [
            format!("{}!A2/diagonal", s.name),
            format!("{}!A2/right", s.name)
        ]
    );
}

#[test]
fn recheck_distinguishes_precision_missing_caches_and_stale_dependencies() {
    let bytes = workbook_with_rows(
        r#"
        <row r="1"><c r="A1"><v>+05.75</v></c><c r="B1"><v>.1</v></c><c r="C1"><f>A1*B1</f><v>0.5750</v></c>
          <c r="D1"><f>ROUNDDOWN(C1,1)</f><v>0.5</v></c><c r="E1"><f>ROUNDDOWN(C1,1)</f><v>0.51</v></c></row>
        <row r="2"><c r="A2"><f>UNKNOWN()</f><v>500</v></c><c r="B2"><f>1/3</f><v>0.333</v></c>
          <c r="C2"><f>A3+1</f><v>502</v></c><c r="D2" t="str"><v> =1+1</v></c><c r="E2"><v>9007199254740993</v></c></row>
        <row r="3"><c r="A3"><f>A2+1</f><v>501</v></c><c r="B3"><f>ROUNDDOWN(B2,0)</f><v>0</v></c>
          <c r="C3"><f>1+2</f></c><c r="D3" t="str"><f>D2</f><v> =1+1</v></c><c r="E3"><f>E2+1</f><v>9007199254740993</v></c></row>
        <row r="4"><c r="A4"><f>SUM($A$1:$B$3)</f><v>506</v></c><c r="B4"><f>IF(true,4,B2)</f><v>4</v></c>
          <c r="C4"><f>UNKNOWN()</f></c><c r="D4" t="e"><v>#REF!</v></c><c r="E4"><f>1-0.000000000000000001</f><v>1</v></c></row>
        <row r="5"><c r="D5" t="str"><v>#REF!</v></c><c r="E5" t="str"><f>UNKNOWN()</f><v>=9+9</v></c>
          <c r="F5" t="b"><f>1=1</f><v>1</v></c><c r="G5"><f>=2+2</f><v>4</v></c></row>"#,
    );
    let converted = convert_xlsx(Cursor::new(bytes)).unwrap();
    let book = roundtrip(converted.sheet_file);
    let s = layout(&book, 0);
    let stored = |r: &str| s.cells.iter().find(|c| c.reference == r).unwrap();
    let check = |r: &str| {
        converted
            .report
            .cells
            .iter()
            .find(|c| c.reference == r)
            .unwrap()
    };
    assert_eq!(stored("G5").value, "=2+2");
    assert_eq!(check("G5").formula, "=2+2");
    for r in ["C1", "D1", "B4", "D3", "F5", "G5"] {
        assert_eq!(check(r).comparison, Comparison::Matched, "{r}");
        assert!(!check(r).needs_review);
    }
    for r in ["E1", "E3", "E4"] {
        assert_eq!(check(r).comparison, Comparison::Mismatched, "{r}");
    }
    assert_eq!(
        check("E3").calculated_value,
        Some(json!(9007199254740994u64))
    );
    for r in ["C2", "A3", "A4", "B3"] {
        assert!(!check(r).evaluated && check(r).needs_review, "{r}");
        assert!(
            check(r)
                .reasons
                .iter()
                .any(|v| v.code == "unevaluated_reference")
        );
        assert_eq!(check(r).comparison, Comparison::NotCompared);
        assert_eq!(stored(r).value, format!("={}", check(r).formula));
        assert_eq!(stored(r).cached_value, check(r).cached_value);
    }
    assert!(
        check("A2")
            .reasons
            .iter()
            .any(|v| v.message.contains("UNKNOWN"))
    );
    assert!(check("C3").evaluated && check("C3").comparison == Comparison::NotCompared);
    for r in ["C3", "C4"] {
        assert!(check(r).reasons.iter().any(|v| v.code == "missing_cache"));
    }
    assert_eq!(stored("C4").value, "=UNKNOWN()");
    assert!(stored("C4").cached_value.is_none());
    let mut evaluator = Evaluator::new(&book);
    for r in ["A2", "A3", "C2", "E5"] {
        assert!(evaluator.layout_cell(s, stored(r)).is_err(), "{r}");
    }
    assert_eq!(stored("D4").value, json!({"x-xlsx:error":"#REF!"}));
    assert_eq!(stored("D5").value, "#REF!");
    assert_eq!(stored("D2").value, json!([{"t":"text","text":" =1+1"}]));
    assert_eq!(
        stored("E5").cached_value,
        Some(json!([{"t":"text","text":"=9+9"}]))
    );
}

#[test]
fn rectangle_and_text_checks_compare_typed_caches_and_propagate_only_used_values() {
    let bytes = workbook_with_rows(
        r#"
        <row r="1"><c r="A1"><v>9007199254740993.01</v></c><c r="B1" t="str"><v>　</v></c>
          <c r="C1" t="str"><v>ok</v></c><c r="D1"><v>10.1</v></c>
          <c r="F1"><f>SUM($B$4:A1)</f><v>9007199254740993.1</v></c>
          <c r="G1"><f>SUM(D1:D4)</f><v>999</v></c>
          <c r="H1"><f>SUMIF(C1:C4,"OK",D1:D3)</f><v>0</v></c>
          <c r="I1" t="e"><v>#VALUE!</v></c></row>
        <row r="2"><c r="A2" t="b"><v>1</v></c><c r="B2" t="str"><f>""</f><v></v></c>
          <c r="C2" t="str"><v>OK</v></c><c r="D2"><v>0.2</v></c>
          <c r="F2"><f>COUNTA(A1:B4)</f><v>6</v></c>
          <c r="G2"><f>COUNTA(D1:D4)</f><v>4</v></c>
          <c r="H2"><f>IF(A3="","",A3)</f><v>0</v></c>
          <c r="I2" t="str"><f>IF(A3=0,"y","n")</f><v>y</v></c></row>
        <row r="3"><c r="A3"/><c r="B3"><v>0.09</v></c><c r="C3" t="str"><v>NO</v></c>
          <c r="D3"><f>UNKNOWN()</f><v>999</v></c>
          <c r="F3"><f>SUMIF(C1:C4,"OK",D1:D4)</f><v>10.3</v></c>
          <c r="G3"><f>SUMIF(C1:C4,"",D1:D4)</f><v>2.5</v></c>
          <c r="H3"><f>COUNTIF(A1:B4,"")</f><v>3</v></c><c r="I3"><f>COUNTA(I1)</f><v>1</v></c></row>
        <row r="4"><c r="B4" t="str"><v>7</v></c><c r="D4"><v>2.5</v></c>
          <c r="F4"><f>COUNTIF(C1:C4,"ok")</f><v>3</v></c>
          <c r="G4"><f>COUNTIF(C1:C4,"O*")</f><v>2</v></c><c r="H4"><f>SUM(I1)</f><v>0</v></c>
          <c r="I4" t="str"><f>IF(C1&lt;&gt;"OK","n","y")</f><v>Y</v></c></row>"#,
    );
    let converted = convert_xlsx(Cursor::new(bytes)).unwrap();
    let cells = &converted.report.cells;
    let check = |r: &str| cells.iter().find(|c| c.reference == r).unwrap();
    for r in ["B2", "F1", "F2", "F3", "G3", "H3", "I2", "I3"] {
        assert_eq!(check(r).comparison, Comparison::Matched, "{r}");
    }
    for (r, calculated) in [("F4", json!(2)), ("H2", json!("")), ("I4", json!("y"))] {
        assert_eq!(check(r).comparison, Comparison::Mismatched, "{r}");
        assert_eq!(check(r).calculated_value.as_ref(), Some(&calculated));
    }
    for r in ["G1", "G2"] {
        assert!(check(r).needs_review && check(r).calculated_value.is_none());
        assert!(
            check(r)
                .reasons
                .iter()
                .any(|e| e.code == "unevaluated_reference" && e.location.ends_with("/D3"))
        );
    }
    for (r, reason) in [
        ("D3", "UNKNOWN"),
        ("G4", "COUNTIF"),
        ("H1", "SUMIF"),
        ("H4", "#VALUE!"),
    ] {
        assert!(
            !check(r).evaluated && check(r).comparison == Comparison::NotCompared,
            "{r}"
        );
        assert!(
            check(r).reasons.iter().any(|e| e.message.contains(reason)),
            "{r}"
        );
    }
}

#[test]
fn string_ordering_that_requires_excel_collation_is_reported_as_unevaluated() {
    let bytes = workbook_with_rows(
        r#"<row r="1">
          <c r="A1" t="b"><f>"{"&lt;"a"</f><v>1</v></c>
          <c r="B1" t="b"><f>"ア"&lt;"い"</f><v>1</v></c>
          <c r="C1" t="b"><f>"a"&gt;="_"</f><v>1</v></c>
          <c r="D1" t="b"><f>"a "&lt;="a "</f><v>1</v></c>
          <c r="E1" t="b"><f>"Ａ"&gt;"0"</f><v>1</v></c>
          <c r="F1" t="b"><f>A2&lt;"ア"</f><v>1</v></c>
          <c r="G1" t="b"><f>"ア"&gt;A2</f><v>1</v></c>
        </row><row r="2"><c r="A2"/></row>"#,
    );
    let converted = convert_xlsx(Cursor::new(bytes)).unwrap();
    let report = &converted.report;
    for cell in &report.cells {
        assert!(
            !cell.evaluated && cell.calculated_value.is_none(),
            "{}",
            cell.formula
        );
        assert_eq!(cell.cached_value, Some(json!(true)));
        assert_eq!(cell.comparison, Comparison::NotCompared);
        assert!(
            cell.reasons.iter().any(|reason| {
                reason.code == "unsupported"
                    && reason.location.ends_with(&format!("/{}", cell.reference))
                    && reason.message.contains("Excel の照合順")
            }),
            "{}",
            cell.formula
        );
    }
    assert_eq!(report.summary.unevaluated, 7);
}

#[test]
fn case_folding_matches_sigma_and_reports_uncertain_excel_results() {
    let bytes = workbook_with_rows(
        r#"<row r="1"><c r="A1" t="str"><v>ΑΣ</v></c><c r="B1"><v>7</v></c>
          <c r="C1" t="b"><f>"ΑΣ"="ασ"</f><v>1</v></c>
          <c r="D1" t="b"><f>"ΟΔΟΣ"&lt;&gt;"οδοσ"</f><v>0</v></c>
          <c r="E1" t="b"><f>"Σ"="σ"</f><v>1</v></c>
          <c r="F1" t="b"><f>"ας"="ασ"</f><v>1</v></c>
          <c r="G1"><f>COUNTIF(A1:A4,"ασ")</f><v>1</v></c>
          <c r="H1"><f>SUMIF(A1:A4,"ας",B1:B4)</f><v>7</v></c></row>
        <row r="2"><c r="A2" t="str"><v>İ</v></c>
          <c r="C2" t="b"><f>"İ"="i"</f><v>1</v></c>
          <c r="D2" t="b"><f>"ß"="SS"</f><v>1</v></c>
          <c r="E2" t="b"><f>"ﬁ"="FI"</f><v>1</v></c>
          <c r="F2" t="b"><f>"a"&lt;&gt;"zև"</f><v>1</v></c>
          <c r="G2" t="b"><f>"ẞ"&lt;="Z"</f><v>1</v></c>
          <c r="H2" t="b"><f>"ﬁ"="ﬁ"</f><v>1</v></c></row>
        <row r="3"><c r="A3" t="str"><v>あ</v></c>
          <c r="C3"><f>COUNTIF(B1:B4,A2)</f><v>0</v></c>
          <c r="D3"><f>SUMIF(B2:B4,"aﬁ",B2:B4)</f><v>0</v></c>
          <c r="E3"><f>COUNTIF(A1:A4,"i")</f><v>0</v></c>
          <c r="F3"><f>SUMIF(A1:A4,"SS",B1:B4)</f><v>0</v></c></row>
        <row r="4"><c r="A4" t="str"><v>ß</v></c></row>"#,
    );
    let report = convert_xlsx(Cursor::new(bytes)).unwrap().report;
    let check = |r: &str| report.cells.iter().find(|c| c.reference == r).unwrap();
    for (r, value) in [
        ("C1", json!(true)),
        ("D1", json!(false)),
        ("E1", json!(true)),
        ("F1", json!(true)),
        ("G1", json!(1)),
        ("H1", json!(7)),
    ] {
        let c = check(r);
        assert_eq!(c.calculated_value, Some(value), "{}", c.formula);
        assert_eq!(c.comparison, Comparison::Matched);
    }
    for (r, codepoint) in [
        ("C2", "U+0130"),
        ("D2", "U+00DF"),
        ("E2", "U+FB01"),
        ("F2", "U+0587"),
        ("G2", "U+1E9E"),
        ("H2", "U+FB01"),
        ("C3", "U+0130"),
        ("D3", "U+FB01"),
        ("E3", "U+0130"),
        ("F3", "U+00DF"),
    ] {
        let c = check(r);
        assert!(
            !c.evaluated && c.calculated_value.is_none(),
            "{}",
            c.formula
        );
        assert_eq!(
            c.cached_value,
            Some(if r.ends_with('2') {
                json!(true)
            } else {
                json!(0)
            })
        );
        assert_eq!(c.comparison, Comparison::NotCompared);
        assert!(
            c.reasons.iter().any(|reason| reason.code == "unsupported"
                && reason.location.ends_with(&format!("/{r}"))
                && reason.message.contains(codepoint)
                && reason.message.contains("Excel")),
            "{}",
            c.formula
        );
    }
    assert_eq!(report.summary.unevaluated, 10);
}

#[test]
fn cli_emits_deterministic_core_json_and_a_separate_report() {
    let exe = env!("CARGO_BIN_EXE_xlsx2jsheet");
    let path = fixtures().join("cached/sample_invoice.xlsx");
    for flags in [&[][..], &["--report"][..]] {
        let run = || Command::new(exe).args(flags).arg(&path).output().unwrap();
        let out = run();
        let repeat = run();
        assert!(out.status.success() && repeat.status.success());
        assert_eq!(out.stdout, repeat.stdout);
        assert_eq!(out.stderr, repeat.stderr);
        if flags.is_empty() {
            let doc = load(&out.stdout).unwrap();
            assert_eq!(save(&doc, SaveMode::SingleText).unwrap(), out.stdout);
            // Pin the 1.1 document with the source formula caches and style ranges.
            assert_eq!(
                format!("{:x}", Sha256::digest(&out.stdout)),
                "613e00f3cf77c2a12d6186467f62ab6d3ee14dc0626cecc43e6c46a7a1d7f86e"
            );
            let diagnostics: Value = serde_json::from_slice(&out.stderr).unwrap();
            assert_eq!(diagnostics["summary"]["needs_review"], 0);
            assert!(diagnostics["warnings"].is_array());
        } else {
            let value: Value = serde_json::from_slice(&out.stdout).unwrap();
            assert_eq!(
                value["summary"],
                json!({"total":8,"matched":8,"mismatched":0,"unevaluated":0,"needs_review":0})
            );
            assert!(out.stderr.is_empty());
        }
    }
    for p in [
        fixtures().join("errors/encrypted_inspection.xlsx"),
        fixtures().join("absent.xlsx"),
    ] {
        let out = Command::new(exe).arg(p).output().unwrap();
        assert!(!out.status.success() && out.stdout.is_empty() && !out.stderr.is_empty());
    }
}

#[test]
fn review_covers_qualified_ranges_and_keeps_other_sheets_independent() {
    let main_xml = r#"<row r="1"><c r="A1"><f>SUM('別''紙'!$B$1:$D$1)</f><v>99</v></c></row>
        <row r="2"><c r="A2"><f>SUM(B1:D1)</f><v>0</v></c></row>
        <row r="3"><c r="A3"><f>IF(true,7,'別''紙'!C1)</f><v>7</v></c></row>"#;
    let mut ir = read_xlsx(Cursor::new(workbook_with_rows(main_xml))).unwrap();
    let other_xml = r#"<row><c r="C1"><f>UNKNOWN()</f><v>99</v></c></row>"#;
    let mut other = read_xlsx(Cursor::new(workbook_with_rows(other_xml)))
        .unwrap()
        .sheets
        .remove(0);
    other.name = "別'紙".into();
    ir.sheets.push(other);
    ir.sheets.push(ir::Sheet {
        name: "空白".into(),
        visibility: "visible".into(),
        ..Default::default()
    });
    let Conversion { sheet_file, report } = to_jsheet(&ir, [7; 32]).unwrap();
    let book = roundtrip(sheet_file);
    let empty = layout(&book, 2);
    assert!(empty.cells.is_empty());
    assert_eq!((empty.grid.rows, empty.grid.columns), (1, 1));
    let checks = &report.cells;
    assert_eq!(checks[0].reference, "A1");
    assert!(checks[0].needs_review && checks[0].reasons.iter().any(|r| r.location == "別'紙!C1"));
    assert!(!checks[1].needs_review && !checks[1].evaluated);
    assert_eq!(checks[2].comparison, Comparison::Matched);
    assert!(!checks[2].needs_review);
}
