use office_convert::{
    ir, read_xlsx,
    semantic::{FieldKind, Proposal, ProposalProvider, Schema, extract_schema, xlsx_to_template},
};
use office_core::{Document, SaveMode, Sheet, load, save};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    process::Command,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn manifest() -> BTreeMap<String, Value> {
    serde_json::from_str(include_str!("fixtures/semantic_manifest.json")).unwrap()
}

fn bindings(sheet: &Value) -> [Value; 3] {
    let fields = sheet["fields"].as_array().unwrap();
    ["transaction_date", "transaction_amount", "counterparty"].map(|key| {
        let binding = &sheet["search_metadata"][key];
        match binding["status"].as_str().unwrap() {
            "mapped" => fields
                .iter()
                .find(|f| f["id"] == binding["field_id"])
                .unwrap()["range"]
                .clone(),
            "not_applicable" | "missing_candidate" => Value::Null,
            status => panic!("unexpected binding {status}"),
        }
    })
}

#[test]
fn original_and_cached_fields_match_the_hand_authored_addresses() {
    let forms = manifest();
    assert_eq!(forms.len(), 6);
    for (form, expected) in forms {
        for dir in ["", "cached"] {
            let path = fixtures().join(dir).join(format!("sample_{form}.xlsx"));
            let ir = read_xlsx(fs::File::open(&path).unwrap()).unwrap();
            let baseline = extract_schema(&ir).unwrap();
            let sheet = &baseline.sheets[0];
            let mut ids = BTreeSet::new();
            let mut fields = BTreeMap::<String, Vec<&str>>::new();
            let mut rates = BTreeMap::new();
            for f in &sheet.fields {
                assert!(ids.insert(&f.id), "{path:?}: duplicate {}", f.id);
                assert_eq!(f.confidence, f.evidence.rule.confidence());
                assert!(!f.evidence.source.is_empty());
                let kind = json!(f.kind).as_str().unwrap().to_owned();
                fields.entry(kind).or_default().push(&f.range);
                if let Some(rate) = f.tax_rate_percent {
                    rates.insert(&f.range, rate);
                }
                if let Some(d) = &f.detail {
                    assert_eq!(d.header, expected["header"]);
                    assert_eq!(d.data, expected["data"]);
                    let columns: Vec<_> = d
                        .columns
                        .iter()
                        .map(|c| json!([c.role, c.header, c.data]))
                        .collect();
                    assert_eq!(json!(columns), expected["columns"], "{path:?}");
                }
            }
            assert_eq!(json!(fields), expected["fields"], "{path:?}");
            assert_eq!(
                json!(rates),
                expected.get("rates").cloned().unwrap_or(json!({}))
            );
            let sheet = json!(sheet);
            assert_eq!(json!(bindings(&sheet)), expected["search"], "{path:?}");
            for (i, key) in ["transaction_date", "transaction_amount", "counterparty"]
                .iter()
                .enumerate()
            {
                if expected["search"][i].is_null() {
                    let status = if form == "purchase_order" {
                        "missing_candidate"
                    } else {
                        "not_applicable"
                    };
                    assert_eq!(sheet["search_metadata"][key]["status"], status, "{path:?}");
                }
            }
        }
    }
}

// Mark printed text by address, independently of the rules. Every other cell,
// including uncategorized entries, must be empty or carry its original calculation.
fn check_blank_form(form: &str, bytes: &[u8], source: &ir::Sheet) {
    let fixed = match form {
        "invoice" => "A1 A2 E2 A8 B8 C8 D8 E8 F8 E13 E14 E15 E16",
        "estimate" => "A1 A2 D2 A6 B6 C6 D6 E6 D10 D11 D12",
        "purchase_order" => "A1 A2 E2 A5 B5 C5 D5 E5 F5 E9",
        "daily_report" => "A1 A2 C2 A4 B4 C4 D4 E4 A9 A10",
        "inspection" => "A1 A2 C2 A4 B4 C4 D4 E4 A10 A11",
        "grid_form" => "A1 A2 M2 A4 A6 A8 M8 A10 A12",
        _ => unreachable!(),
    };
    let document = load(bytes).unwrap();
    assert_eq!(save(&document, SaveMode::SingleText).unwrap(), bytes);
    let Document::Sheet(book) = document else {
        panic!()
    };
    let Sheet::Layout(sheet) = &book.sheets[0] else {
        panic!()
    };
    let printed: BTreeSet<_> = fixed.split_whitespace().collect();
    assert_eq!(sheet.cells.len(), source.cells.len());
    assert_eq!(
        sheet.merges.iter().map(|m| &m.range).collect::<Vec<_>>(),
        source.merges.iter().collect::<Vec<_>>()
    );
    for (cell, original) in sheet.cells.iter().zip(&source.cells) {
        let r = cell.reference.as_str();
        assert_eq!(r, original.reference);
        if let Some(f) = &original.formula {
            if let Some(fallback) = cell.extra.get("x-xlsx:formula") {
                assert_eq!(fallback, f, "{form}!{r}");
                assert!(cell.value.is_null(), "{form}!{r}: cached value");
            } else {
                assert_eq!(cell.value, format!("={f}"), "{form}!{r}");
            }
        } else {
            let expected = match (form, r) {
                ("invoice" | "estimate", "A3") => json!("御中"),
                ("invoice", "D6") => json!("登録番号"),
                ("invoice", "A18") => json!("備考"),
                _ if printed.contains(r) => {
                    let ir::Value::String(s) = &original.value else {
                        panic!("{form}!{r}")
                    };
                    json!(s)
                }
                _ => Value::Null,
            };
            assert_eq!(cell.value, expected, "{form}!{r}");
            assert!(cell.extra.is_empty(), "{form}!{r}");
        }
    }
}

fn run_cli(input: &Path, output: &Path) -> (Vec<u8>, Vec<u8>) {
    let result = Command::new(env!("CARGO_BIN_EXE_xlsx2template"))
        .arg(input)
        .arg(output)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{input:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let schema = fs::read(output.join("schema.json")).unwrap();
    let sheet = fs::read(output.join("template.jsheet")).unwrap();
    let file: Value = serde_json::from_slice(&sheet).unwrap();
    assert_eq!(
        file["meta"]["source"]["schema_sha256"],
        format!("{:x}", Sha256::digest(&schema))
    );
    assert_eq!(
        file["meta"]["source"]["sha256"],
        format!("{:x}", Sha256::digest(fs::read(input).unwrap()))
    );
    (schema, sheet)
}

#[test]
fn paired_cli_bytes_are_repeatable_and_issued_values_are_gone() {
    for form in manifest().keys() {
        for dir in ["", "cached"] {
            let input = fixtures().join(dir).join(format!("sample_{form}.xlsx"));
            let output = tempfile::tempdir().unwrap();
            let pair = run_cli(&input, &output.path().join("one"));
            assert_eq!(pair, run_cli(&input, &output.path().join("two")));
            let source = read_xlsx(fs::File::open(&input).unwrap()).unwrap();
            assert_eq!(pair.0, extract_schema(&source).unwrap().to_bytes().unwrap());
            check_blank_form(form, &pair.1, &source.sheets[0]);
        }
    }
}

#[test]
fn three_otaru_invoices_map_the_writable_boxes_and_addressee() {
    for (form, title, amount, date, recipient, issuer, address) in [
        (
            "construction",
            "B4:AI5",
            "F8:AI10",
            "F29:M29",
            "B32",
            "P36:AD36",
            "P34:AH34",
        ),
        (
            "goods",
            "B2:BP8",
            "I11:BP16",
            "H48:AB50",
            "B52:AI54",
            "AC62:BI64",
            "AC56:BP58",
        ),
        (
            "services",
            "B2:BP8",
            "I11:BP16",
            "H48:AB50",
            "B52:AI54",
            "AC62:BI64",
            "AC56:BP58",
        ),
    ] {
        let input = fixtures()
            .join("public")
            .join(format!("otaru_invoice_{form}_invoice.xlsx"));
        let output = tempfile::tempdir().unwrap();
        let pair = run_cli(&input, &output.path().join("one"));
        assert_eq!(pair, run_cli(&input, &output.path().join("two")));
        let schema: Value = serde_json::from_slice(&pair.0).unwrap();
        let sheet = &schema["sheets"][0];
        let fields = sheet["fields"].as_array().unwrap();
        let field = |kind, range| {
            fields
                .iter()
                .find(|f| f["kind"] == kind && f["range"] == range)
                .unwrap_or_else(|| panic!("{form}: {kind} {range}"))
        };
        field("title", title);
        field("counterparty_name", recipient);
        field("issuer_name", issuer);
        field("issuer_address", address);
        let digits = field("total", amount)["parts"].as_array().unwrap();
        assert_eq!(digits.len(), 10);
        assert!(digits.iter().all(|d| d["role"] == "digit"));
        let parts = field("issue_date", date)["parts"].as_array().unwrap();
        let expected = if form == "construction" {
            ["F29:G29", "I29:J29", "L29:M29"]
        } else {
            ["H48:L50", "P48:T50", "X48:AB50"]
        };
        for (part, (role, range)) in parts
            .iter()
            .zip(["year", "month", "day"].into_iter().zip(expected))
        {
            assert_eq!(part, &json!({"role":role,"range":range}));
        }
        assert_eq!(parts.len(), 3);
        assert_eq!(
            bindings(sheet),
            [json!(date), json!(amount), json!(recipient)]
        );
        match form {
            "goods" => {
                assert_eq!(
                    field("line_items", "B17:BP35")["detail"]["data"],
                    "B21:BP35"
                );
                assert_eq!(field("tax", "AT39:BD41")["tax_rate_percent"], 10);
                assert_eq!(field("tax", "AT45:BD47")["tax_rate_percent"], 8);
                field("total", "AT48:BD50");
            }
            "services" => {
                assert_eq!(field("tax", "R32:AH34")["tax_rate_percent"], 8);
                assert_eq!(field("tax", "AI32:AY34")["tax_rate_percent"], 10);
            }
            _ => assert!(!fields.iter().any(|f| f["range"] == "AD15")),
        }
        assert!(!String::from_utf8_lossy(&pair.1).contains("小樽市長"));
    }
}

// Derive inputs in memory from a real order; the signed-off six workbooks stay intact.
fn amend_order(change: impl Fn(&str, String) -> String) -> Vec<u8> {
    let mut input =
        ZipArchive::new(fs::File::open(fixtures().join("sample_purchase_order.xlsx")).unwrap())
            .unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut part = input.by_index(index).unwrap();
        let name = part.name().to_string();
        if matches!(
            name.as_str(),
            "xl/workbook.xml" | "xl/worksheets/sheet1.xml" | "xl/styles.xml"
        ) {
            let mut xml = String::new();
            part.read_to_string(&mut xml).unwrap();
            output
                .start_file(&name, SimpleFileOptions::default())
                .unwrap();
            output.write_all(change(&name, xml).as_bytes()).unwrap();
        } else {
            output.raw_copy_file(part).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn order_with_recipient_binds_all_three_and_blanks_unmarked_inputs() {
    let recipient = r#"<row r="3"><c r="A3" t="str"><v>発注先</v></c><c r="B3" t="str"><v>顧客秘密支店</v></c>
        <c r="D3" t="str"><v>取引先住所</v></c><c r="E3" t="str"><v>未公開町77番</v></c></row>"#;
    let free_text = r#"<row r="12"><c r="A12" t="str"><v>秘匿自由欄</v></c>
        <c r="B12"><f>F9+987654321</f><v>987919221</v></c>
        <c r="C12" t="str"><f>"機密の数式定数"</f><v>機密のキャッシュ</v></c></row>"#;
    let bytes = amend_order(|name, xml| {
        match name {
        "xl/workbook.xml" => xml.replace("発注書", "顧客秘密支店"),
        "xl/styles.xml" => xml.replace(r#"<numFmts count="0"/>"#,
            r##"<numFmts count="1"><numFmt numFmtId="164" formatCode="#,##0&quot;書式に埋めた値&quot;"/></numFmts>"##)
            .replace(r#"numFmtId="3""#, r#"numFmtId="164""#),
        "xl/worksheets/sheet1.xml" => xml
            .replace("<row r=\"5\"", &format!("{recipient}<row r=\"5\""))
            .replace("</sheetData>", &format!("{free_text}</sheetData>")),
        _ => xml,
    }
    });
    let ir = read_xlsx(Cursor::new(&bytes)).unwrap();
    assert_eq!(ir.sheets[0].name, "顧客秘密支店");
    assert!(
        ir.sheets[0]
            .cells
            .iter()
            .any(|c| c.number_format.contains("書式に埋めた値"))
    );
    let template = xlsx_to_template(Cursor::new(bytes)).unwrap();
    let schema = template.schema.to_bytes().unwrap();
    let sheet = &json!(template.schema)["sheets"][0];
    assert_eq!(bindings(sheet), [json!("B2"), json!("F9"), json!("B3")]);
    assert!(
        sheet["fields"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["kind"] == "counterparty_address" && f["range"] == "E3")
    );
    let blank = save(&Document::Sheet(template.sheet_file), SaveMode::SingleText).unwrap();
    for secret in [
        "顧客秘密支店",
        "書式に埋めた値",
        "未公開町77番",
        "秘匿自由欄",
        "987654321",
        "987919221",
        "機密の数式定数",
        "機密のキャッシュ",
    ] {
        for output in [&schema, &blank] {
            assert!(
                !String::from_utf8_lossy(output).contains(secret),
                "{secret}"
            );
        }
    }
}

#[test]
fn stacked_labels_partial_rows_and_sheet_local_ids() {
    let rows = r#"<sheetData>
        <row r="1"><c r="A1" t="str"><v>発注書</v></c></row>
        <row r="2"><c r="A2" t="str"><v>発注日</v></c><c r="B2" t="str"><v>発注先</v></c></row>
        <row r="3"><c r="A3" t="str"><v>2026年12月3日</v></c><c r="B3" t="str"><v>見本商事</v></c></row>
        <row r="5"><c r="A5" t="str"><v>品名</v></c><c r="B5" t="str"><v>数量</v></c>
          <c r="C5" t="str"><v>単価</v></c><c r="D5" t="str"><v>金額</v></c></row>
        <row r="6"><c r="A6" t="str"><v>合計</v></c><c r="B6"><v>1</v></c><c r="C6"><v>42</v></c></row>
        <row r="7"><c r="A7" t="str"><v>未記入のある明細</v></c></row>
        <row r="8"><c r="A8" t="str"><v>合計</v></c><c r="D8"><f>SUM(D6:D7)</f></c></row>
        </sheetData>"#;
    let bytes = amend_order(|name, xml| {
        if name != "xl/worksheets/sheet1.xml" {
            return xml;
        }
        let (start, rest) = xml.split_once("<sheetData>").unwrap();
        let (_, end) = rest.split_once("</sheetData>").unwrap();
        format!("{start}{rows}{end}")
    });
    let mut book = read_xlsx(Cursor::new(&bytes)).unwrap();
    let invoice =
        read_xlsx(fs::File::open(fixtures().join("sample_invoice.xlsx")).unwrap()).unwrap();
    book.sheets.extend(invoice.sheets);
    let schema = extract_schema(&book).unwrap();
    let order = &json!(schema.sheets[0]);
    assert_eq!(bindings(order), [json!("A3"), json!("D8"), json!("B3")]);
    assert_eq!(
        bindings(&json!(schema.sheets[1])),
        [json!("B2"), json!("F16"), json!("A3:C3")]
    );
    let mut ids = BTreeSet::new();
    for sheet in &schema.sheets {
        assert!(sheet.fields.iter().all(|f| ids.insert(&f.id)));
    }
    let table = schema.sheets[0]
        .fields
        .iter()
        .find_map(|f| f.detail.as_ref())
        .unwrap();
    assert_eq!(table.data, "A6:D7");
    let template = xlsx_to_template(Cursor::new(bytes)).unwrap();
    let Sheet::Layout(blank) = &template.sheet_file.sheets[0] else {
        panic!()
    };
    assert!(
        blank
            .cells
            .iter()
            .find(|c| c.reference == "A6")
            .unwrap()
            .value
            .is_null()
    );
}

#[test]
fn formatted_date_fallback_and_mock_diffs_keep_the_baseline_independent() {
    let mut book =
        read_xlsx(fs::File::open(fixtures().join("sample_invoice.xlsx")).unwrap()).unwrap();
    for cell in &mut book.sheets[0].cells {
        match cell.reference.as_str() {
            "A2" => cell.value = ir::Value::Empty,
            "B2" => {
                cell.value = ir::Value::Number(46361.into());
                cell.number_format = "yyyy年m月d日".into();
            }
            _ => (),
        }
    }
    let baseline = extract_schema(&book).unwrap();
    let original = baseline.to_bytes().unwrap();
    assert!(
        baseline.sheets[0]
            .fields
            .iter()
            .any(|f| f.kind == FieldKind::IssueDate
                && f.range == "B2"
                && f.evidence.rule == office_convert::semantic::Rule::DateFormat)
    );
    struct Mock;
    impl ProposalProvider for Mock {
        fn propose(&self, _: &ir::Workbook, baseline: &Schema) -> Vec<Proposal> {
            let first = &baseline.sheets[0].fields[0];
            vec![
                Proposal::Add {
                    sheet_index: 0,
                    kind: FieldKind::CounterpartyAddress,
                    range: "B4".into(),
                },
                Proposal::Replace {
                    field_id: first.id.clone(),
                    kind: FieldKind::Title,
                    range: "A2".into(),
                },
            ]
        }
    }
    let proposals = baseline.proposals(&book, &Mock).unwrap();
    assert_eq!(
        proposals.schema_sha256,
        format!("{:x}", Sha256::digest(&original))
    );
    assert_eq!(json!(proposals.changes)[0]["operation"], "add");
    assert_eq!(
        json!(proposals.changes)[1]["field_id"],
        baseline.sheets[0].fields[0].id
    );
    assert_eq!(baseline.to_bytes().unwrap(), original);
    assert_eq!(extract_schema(&book).unwrap().to_bytes().unwrap(), original);
}

#[test]
fn cli_failure_or_retry_cannot_overwrite_a_pair() {
    let temp = tempfile::tempdir().unwrap();
    let src = temp.path().join("form.xlsx");
    let output = temp.path().join("form.template");
    fs::write(&src, b"not a workbook").unwrap();
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_xlsx2template"))
            .arg(&src)
            .output()
            .unwrap()
    };
    assert!(!run().status.success() && !output.exists());
    fs::copy(fixtures().join("sample_invoice.xlsx"), &src).unwrap();
    assert!(run().status.success());
    fs::write(output.join("schema.json"), b"existing").unwrap();
    let saved = fs::read(output.join("template.jsheet")).unwrap();
    assert!(!run().status.success());
    assert_eq!(fs::read(output.join("schema.json")).unwrap(), b"existing");
    assert_eq!(fs::read(output.join("template.jsheet")).unwrap(), saved);
}

/// Replace the sheet and styles of an in-memory fixture with just the cells
/// and merge topology under test. Style 1 is centered and ruled on both sides.
fn field_workbook(rows: &str, merges: &[&str]) -> Vec<u8> {
    let ns = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    let ranges: String = merges
        .iter()
        .map(|r| format!(r#"<mergeCell ref="{r}"/>"#))
        .collect();
    amend_order(|part, xml| match part {
        "xl/worksheets/sheet1.xml" => format!(
            r#"<worksheet xmlns="{ns}"><sheetData>{rows}</sheetData><mergeCells>{ranges}</mergeCells></worksheet>"#
        ),
        "xl/styles.xml" => format!(
            r#"<styleSheet xmlns="{ns}"><borders><border/><border><top style="thin"/><bottom style="thin"/></border></borders>
            <cellXfs><xf/><xf borderId="1"><alignment horizontal="center"/></xf></cellXfs></styleSheet>"#
        ),
        _ => xml,
    })
}

#[test]
fn qualified_titles_need_heading_geometry_and_preserve_only_fixed_text_in_templates() {
    let source = fixtures().join("field/mlit_bond_notice.xlsx");
    let book = read_xlsx(fs::File::open(source).unwrap()).unwrap();
    let schema = extract_schema(&book).unwrap();
    let sheet = &json!(schema)["sheets"][0];
    assert_eq!(sheet["form"], "notification");
    assert_eq!(sheet["fields"][0]["range"], "A2:AE2");
    assert_eq!(sheet["fields"][0]["evidence"]["rule"], "centered_title");
    assert_eq!(
        sheet["search_metadata"]["transaction_amount"]["status"],
        "not_applicable"
    );

    for (title, form) in [
        ("技術検定合格証明書 書換申請書", "application"),
        ("自主点検表（個タク）", "inspection"),
        ("車両事故等調査票", "survey"),
        ("還付金額計算書", "calculation"),
        ("事業開始申告書", "declaration"),
        ("未納税移入物品の概況書", "overview"),
        ("工事請負代金一部前払請求書", "invoice"),
        ("行政文書開示請求書", "unknown"),
    ] {
        let rows = format!(
            r#"<row r="1"><c r="A1" t="str"><v>別件の許可申請書</v></c></row>
            <row r="2"><c r="A2" s="1" t="str"><v>{title}</v></c></row>"#
        );
        let bytes = field_workbook(&rows, &["A2:G2"]);
        let template = xlsx_to_template(Cursor::new(bytes)).unwrap();
        let sheet = &json!(template.schema)["sheets"][0];
        assert_eq!(sheet["form"], form, "{title}");
        if form != "unknown" {
            assert_eq!(sheet["fields"][0]["range"], "A2:G2");
        }
        let blank = save(&Document::Sheet(template.sheet_file), SaveMode::SingleText).unwrap();
        let text = std::str::from_utf8(&blank).unwrap();
        assert!(!text.contains(title) && !text.contains("別件"));
    }
}

#[test]
fn coded_applicant_block_binds_writable_boxes_inside_its_vertical_span() {
    let rows = r#"<row r="1"><c r="A1" t="str"><v>申請書</v></c></row>
        <row r="3"><c r="A3" t="str"><v>申請者</v></c><c r="B3" t="str"><v>法人番号</v></c><c r="D3" t="str"><v>F02</v></c></row>
        <row r="4"><c r="B4" t="str"><v>住所又は居所</v></c><c r="D4" t="str"><v>F06</v></c></row>
        <row r="5"><c r="B5" t="str"><v>氏名又は名称</v></c><c r="D5" t="str"><v>F04</v></c><c r="E5" t="str"><v>入力済みの申請者名</v></c></row>
        <row r="6"><c r="A6" t="str"><v>事業場</v></c><c r="B6" t="str"><v>住所</v></c><c r="D6" t="str"><v>F39</v></c></row>"#;
    let bytes = field_workbook(
        rows,
        &[
            "A3:A5", "B3:C3", "E3:H3", "B4:C4", "E4:H4", "B5:C5", "E5:H5", "B6:C6", "E6:H6",
        ],
    );
    let template = xlsx_to_template(Cursor::new(bytes)).unwrap();
    let fields = &template.schema.sheets[0].fields;
    let found: Vec<_> = fields
        .iter()
        .skip(1)
        .map(|f| (f.kind, f.range.as_str(), f.evidence.source.as_str()))
        .collect();
    assert_eq!(
        found,
        [
            (FieldKind::ApplicantAddress, "E4:H4", "B4:C4"),
            (FieldKind::ApplicantName, "E5:H5", "B5:C5")
        ]
    );
    let blank = save(&Document::Sheet(template.sheet_file), SaveMode::SingleText).unwrap();
    assert!(
        !std::str::from_utf8(&blank)
            .unwrap()
            .contains("入力済みの申請者名")
    );
}

#[test]
fn invoice_yen_field_requires_one_amount_above_a_tax_breakdown() {
    let rows = r#"<row r="1"><c r="A1" t="str"><v>請求書</v></c></row>
        <row r="4"><c r="A4" t="str"><v>￥９８，７６５</v></c></row>
        <row r="6"><c r="A6" t="str"><v>税抜</v></c><c r="E6" t="str"><v>消費税額</v></c></row>"#;
    let bytes = field_workbook(rows, &["A4:H4"]);
    let template = xlsx_to_template(Cursor::new(bytes)).unwrap();
    let sheet = &json!(template.schema)["sheets"][0];
    assert_eq!(bindings(sheet)[1], "A4:H4");
    let Sheet::Layout(blank) = &template.sheet_file.sheets[0] else {
        panic!()
    };
    assert_eq!(
        blank
            .cells
            .iter()
            .find(|c| c.reference == "A4")
            .unwrap()
            .value,
        "￥"
    );
    for change in [
        rows.replace("税抜", "摘要"),
        rows.replace(
            r#"<row r="4">"#,
            r#"<row r="3"><c r="A3" t="str"><v>￥</v></c></row><row r="4">"#,
        ),
    ] {
        let bytes = field_workbook(&change, &["A3:H3", "A4:H4"]);
        let book = read_xlsx(Cursor::new(bytes)).unwrap();
        let sheet = &json!(extract_schema(&book).unwrap())["sheets"][0];
        assert_eq!(
            sheet["search_metadata"]["transaction_amount"]["status"],
            "missing_candidate"
        );
    }
}

#[test]
fn invoice_digit_row_ends_at_yen_and_vehicle_registration_is_not_an_invoice_id() {
    let rows = r#"<row r="1"><c r="A1" t="str"><v>請求書</v></c></row>
        <row r="4"><c r="A4" t="str"><v>請求金額</v></c><c r="B4" s="1"/><c r="C4" s="1" t="str"><v>２</v></c>
        <c r="E4" s="1"><v>3</v></c><c r="G4" t="str"><v>円</v></c></row>"#;
    let merges = ["C4:D4", "E4:F4"];
    let bytes = field_workbook(rows, &merges);
    let book = read_xlsx(Cursor::new(bytes)).unwrap();
    let schema = extract_schema(&book).unwrap();
    let total = schema.sheets[0]
        .fields
        .iter()
        .find(|f| f.kind == FieldKind::Total)
        .unwrap();
    assert_eq!(total.range, "B4:F4");
    assert_eq!(
        total.parts.iter().map(|p| &*p.range).collect::<Vec<_>>(),
        ["B4", "C4:D4", "E4:F4"]
    );
    let book = read_xlsx(Cursor::new(field_workbook(
        &rows.replace(">円<", ">備考<"),
        &merges,
    )))
    .unwrap();
    assert!(
        extract_schema(&book).unwrap().sheets[0]
            .fields
            .iter()
            .all(|f| f.parts.is_empty())
    );

    let title = r#"<row r="1"><c r="A1" s="1" t="str"><v>事故調査票</v></c></row>
        <row r="2"><c r="A2" t="str"><v>登録番号</v></c><c r="B2" t="str"><v>車両の番号</v></c></row>"#;
    let book = read_xlsx(Cursor::new(field_workbook(title, &["A1:F1"]))).unwrap();
    let schema = extract_schema(&book).unwrap();
    assert!(
        schema.sheets[0]
            .fields
            .iter()
            .all(|f| f.kind != FieldKind::IssuerRegistration)
    );
}

#[test]
fn certificate_application_uses_the_application_date_and_the_box_below_furigana() {
    let rows = r#"<row r="1"><c r="A1" s="1" t="str"><v>合格証明書再交付申請書</v></c></row>
        <row r="3"><c r="A3" t="str"><v>申請日</v></c><c r="B3" t="str"><v>令和</v></c><c r="C3"/><c r="D3" t="str"><v>年</v></c>
        <c r="E3"/><c r="F3" t="str"><v>月</v></c><c r="G3"/><c r="H3" t="str"><v>日</v></c></row>
        <row r="4"><c r="A4" t="str"><v>合格証明書の交付年月日</v></c><c r="B4" t="str"><v>平成</v></c><c r="C4"/><c r="D4" t="str"><v>年</v></c>
        <c r="E4"/><c r="F4" t="str"><v>月</v></c><c r="G4"/><c r="H4" t="str"><v>日</v></c></row>
        <row r="6"><c r="A6" t="str"><v>ふりがな</v></c></row><row r="7"><c r="A7" t="str"><v>氏名</v></c></row>
        <row r="9"><c r="A9" t="str"><v>住所</v></c><c r="B9" t="str"><v>（〒</v></c></row>
        <row r="10"><c r="A10" t="str"><v>電話番号</v></c></row>"#;
    let book = read_xlsx(Cursor::new(field_workbook(rows, &["A1:H1", "B7:F7"]))).unwrap();
    let schema = extract_schema(&book).unwrap();
    let found: Vec<_> = schema.sheets[0]
        .fields
        .iter()
        .map(|f| (f.kind, f.range.as_str()))
        .collect();
    assert_eq!(
        found,
        [
            (FieldKind::Title, "A1:H1"),
            (FieldKind::IssueDate, "C3:G3"),
            (FieldKind::ApplicantName, "B7:F7"),
        ]
    );
}
