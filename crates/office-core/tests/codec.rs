use office_core::{
    Block, BlockKind, Document, Format, InlineKind, InlineValue, SaveMode, Sheet, content_hash,
    load, migrate, save, validate,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::{Cursor, Write};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

const REPORT: &[u8] = include_bytes!("../../../tests/fixtures/weekly-report.jmd");
const INVOICE: &[u8] = include_bytes!("../../../tests/fixtures/invoice.jsheet");
const PROPOSAL: &[u8] = include_bytes!("../../../tests/fixtures/proposal.jslide");

fn canonical(doc: &Document) -> Vec<u8> {
    save(doc, SaveMode::SingleText).unwrap()
}
fn round_trip(input: &[u8]) -> Document {
    let doc = load(input).unwrap();
    let first = canonical(&doc);
    let reopened = load(&first).unwrap();
    let second = canonical(&reopened);
    assert_eq!(
        String::from_utf8(first.clone()).unwrap(),
        String::from_utf8(second).unwrap()
    );
    assert!(!first.ends_with(b"\n\n") && first.ends_with(b"\n"));
    assert_eq!(
        content_hash(&reopened).unwrap().as_slice(),
        Sha256::digest(first).as_slice()
    );
    assert_eq!(
        content_hash(&load(input).unwrap()).unwrap(),
        content_hash(&reopened).unwrap()
    );
    reopened
}
fn json(input: &[u8]) -> Value {
    serde_json::from_slice(input).unwrap()
}
fn bytes(value: &Value) -> Vec<u8> {
    serde_json::to_vec_pretty(value).unwrap()
}
fn jmd(body: &str) -> String {
    let (front, _) = std::str::from_utf8(REPORT)
        .unwrap()
        .split_once("\n---\n")
        .unwrap();
    format!("{front}\n---\n\n{body}\n")
}
fn doc_blocks(doc: &Document) -> &[Block] {
    let Document::Doc(doc) = doc else { panic!() };
    &doc.blocks
}
fn known(block: &Block) -> &office_core::KnownBlock {
    let Block::Known(b) = block else {
        panic!("{block:?}")
    };
    b
}

#[test]
fn report_round_trips_through_editable_blocks() {
    let doc = round_trip(REPORT);
    assert_eq!(doc.format(), Format::Jmd);
    let b = doc_blocks(&doc);
    let kinds: Vec<_> = b.iter().map(|b| known(b).kind).collect();
    assert_eq!(
        kinds,
        [
            BlockKind::Heading,
            BlockKind::Paragraph,
            BlockKind::Callout,
            BlockKind::Heading,
            BlockKind::List,
            BlockKind::Table,
            BlockKind::Quote,
            BlockKind::Code,
            BlockKind::Embed,
            BlockKind::Footnote
        ]
    );
    assert_eq!(known(&b[0]).attrs["anchor"], "progress");
    assert_eq!(known(&b[1]).attrs["audience"], "社内 関係者");
    assert!(known(&b[1]).content.iter().any(|i|matches!(&i.kind,InlineKind::Known(InlineValue::Ruby{base,ruby}) if base=="点検"&&ruby=="てんけん")));
    assert!(validate(&doc).is_empty());
}

#[test]
fn invoice_round_trip_keeps_definition_order_and_formula_nulls() {
    let doc = round_trip(INVOICE);
    let text = String::from_utf8(canonical(&doc)).unwrap();
    assert!(
        text.starts_with("{\n  \"format\": \"jsheet\",\n  \"format_version\": \"1.0\",\n  \"id\":")
    );
    let Document::Sheet(ref file) = doc else {
        panic!()
    };
    let Sheet::Table(ref table) = file.sheets[0] else {
        panic!()
    };
    assert_eq!(table.columns[4].formula.as_deref(), Some("= 数量 * 単価"));
    assert!(table.rows[0].cells[&table.columns[4].id.to_string()].is_null());
    assert!(validate(&doc).is_empty());
}

#[test]
fn proposal_round_trip_keeps_notes_and_roles() {
    let doc = round_trip(PROPOSAL);
    let Document::Slides(ref deck) = doc else {
        panic!()
    };
    assert_eq!(deck.slides.len(), 2);
    assert_eq!(deck.slides[0].blocks[0].role, "body");
    assert!(!deck.slides[0].notes_blocks.is_empty());
    assert_eq!(json(&canonical(&doc))["slides"][1]["notes"], "");
    assert!(validate(&doc).is_empty());
}

#[test]
fn unknown_json_elements_survive_adjacent_edits_at_every_depth() {
    let mut v = json(PROPOSAL);
    let raw = json!({"id":"01J9Z3K7Q8M2N4P6R8T0V2X4ZZ","type":"plugin.keiri.summary","content":{"not":"a known inline list"},"attrs":["opaque"],"x-tax":null});
    v["meta"]["x-plugin:hint"] = json!({"items":[null,5]});
    v["size"]["x-unit"] = json!("論理");
    v["slides"][0]["blocks"][0]["items"]
        .as_array_mut()
        .unwrap()
        .insert(0, raw.clone());
    v["slides"][0]["blocks"][0]["items"][1]["content"][0]["x-extra"] = json!([1, 2]);
    v["slides"][0]["blocks"][0]["items"][1]["attrs"]["x-style"] = json!({"weight":9});
    let mut doc = round_trip(&bytes(&v));
    doc.meta_mut().title = "修正版".into();
    let result = json(&canonical(&doc));
    v["meta"]["title"] = json!("修正版");
    assert_eq!(result, v);
}

#[test]
fn unknown_sheet_fields_stay_in_their_objects() {
    let mut v = json(INVOICE);
    v["x-root"] = json!({"nested":["記録",false]});
    v["sheets"][0]["columns"][0]["x-tag"] = json!(null);
    v["sheets"][1]["grid"]["x-spacing"] = json!(1.5);
    v["sheets"][1]["cells"][1]["x-cell"] = json!([true, 1]);
    v["sheets"].as_array_mut().unwrap().push(json!({"kind":"plugin.chart","name":"グラフ","id":"01J9Z3K7Q8M2N4P6R8T0V2X4ZZ","data":{"series":[10,20]}}));
    assert_eq!(json(&canonical(&round_trip(&bytes(&v)))), v);
}

#[test]
fn unknown_markdown_directive_and_front_matter_survive_an_edit() {
    let raw = "::: plugin.keiri.summary z=9\n  未来の {記法|そのまま}\n\n<table>独自</table>\n:::";
    let input = jmd(&format!("# 集計\n\n{raw}\n\n<!-- note: 再確認 -->\n\n完了")).replace(
        "writing_mode: horizontal",
        "writing_mode: vertical\nx-future:\n  values: [3, null, 1]",
    );
    let mut doc = round_trip(input.as_bytes());
    let Document::Doc(d) = &mut doc else { panic!() };
    let Block::Known(first) = &mut d.blocks[0] else {
        panic!()
    };
    first.content = vec![office_core::Inline::text("修正後")];
    let result = String::from_utf8(canonical(&doc)).unwrap();
    assert!(result.contains("# 修正後"));
    assert!(result.contains(raw));
    let Document::Doc(d) = load(result.as_bytes()).unwrap() else {
        panic!()
    };
    assert!(matches!(&d.blocks[1],Block::Unknown{raw:r} if r["markdown"]==raw));
    assert!(matches!(&d.blocks[2],Block::Unknown{raw:r} if r["markdown"]=="<!-- note: 再確認 -->"));
    assert_eq!(
        d.header.meta.extra["x-future"]["values"],
        json!([3, null, 1])
    );
    assert_eq!(
        d.header.writing_mode,
        Some(office_core::WritingMode::Vertical)
    );
}

#[test]
fn markdown_escapes_and_code_are_not_read_as_extensions() {
    let input = jmd(
        "~~~text\n::: callout kind=warning\n{.literal}\n~~~\n\n\\{字|じ\\} と \x60{字|じ}\x60 と {字|じ}。\n\n::: callout kind=note\n{{field:total}} と {{ref:figure:集計}}\n:::",
    );
    let doc = round_trip(input.as_bytes());
    let b = doc_blocks(&doc);
    assert_eq!(b.len(), 3);
    assert_eq!(known(&b[0]).kind, BlockKind::Code);
    assert_eq!(
        known(&b[1])
            .content
            .iter()
            .filter(|i| matches!(i.kind, InlineKind::Known(InlineValue::Ruby { .. })))
            .count(),
        1
    );
    let inside = &known(&known(&b[2]).children[0]).content;
    assert!(
        inside
            .iter()
            .any(|i| matches!(i.kind, InlineKind::Known(InlineValue::Field { .. })))
    );
    assert!(
        inside
            .iter()
            .any(|i| matches!(i.kind, InlineKind::Known(InlineValue::Ref { .. })))
    );
}

#[test]
fn explicit_and_synthesized_ids_are_persistent_after_moving_blocks() {
    let input = jmd("第一段落\n{#01J9Z3K7Q8M2N4P6R8T0V2X4YA}\n\n第二段落");
    let mut doc = round_trip(input.as_bytes());
    let Document::Doc(d) = &mut doc else { panic!() };
    let ids: Vec<_> = d.blocks.iter().map(|b| b.id().unwrap()).collect();
    assert_eq!(ids[0].to_string(), "01J9Z3K7Q8M2N4P6R8T0V2X4YA");
    d.blocks.swap(0, 1);
    let saved = load(&canonical(&doc)).unwrap();
    assert_eq!(doc_blocks(&saved)[0].id(), Some(ids[1]));
    assert_eq!(doc_blocks(&saved)[1].id(), Some(ids[0]));
}

#[test]
fn encoding_normalizes_escaped_and_literal_unicode_and_warns() {
    let text = std::str::from_utf8(INVOICE)
        .unwrap()
        .replace("十一月分 点検業務請求書", "\\u304b\\u3099の請求書")
        .replace('\n', "\r\n");
    let doc = load(text.as_bytes()).unwrap();
    assert!(validate(&doc).iter().any(|i| i.code == "non_nfc"));
    assert_eq!(doc.meta().title, "がの請求書");
    let bytes = canonical(&doc);
    assert!(!bytes.contains(&b'\r'));
    assert!(validate(&load(&bytes).unwrap()).is_empty());
    let markdown = jmd("か\u{3099}く").replace('\n', "\r\n");
    let d = load(markdown.as_bytes()).unwrap();
    assert!(String::from_utf8(canonical(&d)).unwrap().contains("がく"));
    assert!(!d.warnings().is_empty());
}

#[test]
fn invalid_utf8_bom_and_control_characters_are_located() {
    assert_eq!(load(&[b'\n', 0xff]).unwrap_err().line, 2);
    assert!(
        load("\u{feff}{}".as_bytes())
            .unwrap_err()
            .message
            .contains("BOM")
    );
    assert!(load(jmd("a\0b").as_bytes()).is_err());
    let mut book = json(INVOICE);
    book["meta"]["title"] = json!("a\u{7}b");
    assert_eq!(load(&bytes(&book)).unwrap_err().location, "/meta/title");
}

#[test]
fn malformed_json_and_wrong_format_report_positions() {
    assert_eq!(load(b"{\n  \"format\": }\n").unwrap_err().line, 2);
    for (input, path) in [
        (b"{\n \"format\":\"jmd\"\n}".as_slice(), "/format"),
        (b"{\n\"format\":\"other\"}", "/format"),
    ] {
        let e = load(input).unwrap_err();
        assert_eq!((e.line, e.location.as_str()), (2, path));
        assert!(e.column > 1);
    }
    let wrong = jmd("本文").replace("format: jmd", "format: jslide");
    assert_eq!(load(wrong.as_bytes()).unwrap_err().line, 2);
}

#[test]
fn current_previous_and_unsupported_majors() {
    for version in ["0.7", "1.42"] {
        let mut v = json(INVOICE);
        v["format_version"] = json!(version);
        let doc = load(&bytes(&v)).unwrap();
        assert_eq!(doc.version().as_str(), version);
        assert_eq!(json(&canonical(&doc))["format_version"], "1.0");
        assert_eq!(migrate(doc, version).unwrap().version().as_str(), "1.0");
    }
    for version in ["-1.0", "2.0", "v1", "1.0.0"] {
        let input = format!("{{\n \"format\":\"jsheet\",\n \"format_version\":\"{version}\"\n}}");
        let e = load(input.as_bytes()).unwrap_err();
        assert_eq!((e.line, e.location.as_str()), (3, "/format_version"));
    }
}

#[test]
fn structure_rejects_bad_nested_id_and_absent_notes() {
    let mut v = json(PROPOSAL);
    v["slides"][0]["notes_blocks"][0]["id"] = json!("ABC");
    let input = String::from_utf8(bytes(&v)).unwrap();
    let e = load(input.as_bytes()).unwrap_err();
    assert_eq!(e.location, "/slides/0/notes_blocks/0/id");
    assert!(input.lines().nth(e.line - 1).unwrap().contains("ABC"));
    let mut v = json(PROPOSAL);
    v["slides"][1].as_object_mut().unwrap().remove("notes");
    let e = load(&bytes(&v)).unwrap_err();
    assert!(e.message.contains("notes"));
}

#[test]
fn semantic_errors_open_with_cell_and_block_locations() {
    let mut v = json(INVOICE);
    let first = v["sheets"][0]["columns"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let price = v["sheets"][0]["columns"][2]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let calc = v["sheets"][0]["columns"][4]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let cells = v["sheets"][0]["rows"][0]["cells"].as_object_mut().unwrap();
    cells.remove(&first);
    cells.insert("orphan".into(), json!(1));
    cells.insert(price, json!(1.5));
    cells.insert(calc, json!(99));
    v["sheets"][0]["rows"][1]["id"] = v["id"].clone();
    let doc = round_trip(&bytes(&v));
    let issues = validate(&doc);
    for (code, part) in [
        ("missing_cell", "/rows/0/cells/"),
        ("unknown_column", "/cells/orphan"),
        ("duplicate_id", "/rows/1"),
        ("cell_type", "/cells/"),
    ] {
        assert!(
            issues
                .iter()
                .any(|i| i.code == code && i.location.contains(part))
        );
    }
    assert_eq!(issues.iter().filter(|i| i.code == "cell_type").count(), 2);
    let mut v = json(PROPOSAL);
    v["slides"][0]["notes_blocks"][0]["id"] = v["slides"][0]["blocks"][0]["items"][0]["id"].clone();
    v["slides"][1]["layout"] = json!("消えた配置");
    let issues = validate(&load(&bytes(&v)).unwrap());
    assert!(
        issues
            .iter()
            .any(|i| i.code == "duplicate_id" && i.location.contains("notes_blocks"))
    );
    assert!(issues.iter().any(|i| i.code == "missing_layout"));
}

fn package(
    input: &[u8],
    name: &str,
    kind: &str,
    method: CompressionMethod,
    damage: bool,
) -> Vec<u8> {
    let digest = |bytes: &[u8]| format!("{:x}", Sha256::digest(bytes));
    let asset = "assets/01J9Z3K7Q8M2N4P6R8T0V2X4Z0.png";
    let manifest = json!({"format":kind,"format_version":"1.0","main":name,
        "files":[{"path":name,"sha256":digest(input)},{"path":asset,"sha256":digest(b"asset")}]});
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let opts = SimpleFileOptions::default().compression_method(method);
    for (path, data) in [
        (name, input),
        ("manifest.json", &bytes(&manifest)),
        (asset, if damage { b"other" } else { b"asset" }),
    ] {
        zip.start_file(path, opts).unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[test]
fn zip_stored_and_deflated_open_as_the_same_three_documents() {
    for (sample, name, kind) in [
        (REPORT, "document.jmd", "jmd"),
        (INVOICE, "sheet.jsheet", "jsheet"),
        (PROPOSAL, "slides.jslide", "jslide"),
    ] {
        for method in [CompressionMethod::Stored, CompressionMethod::Deflated] {
            let from_zip = load(&package(sample, name, kind, method, false)).unwrap();
            let single = load(sample).unwrap();
            assert_eq!(canonical(&single), canonical(&from_zip));
            assert_eq!(
                content_hash(&single).unwrap(),
                content_hash(&from_zip).unwrap()
            );
            assert!(save(&from_zip, SaveMode::Package).is_err());
        }
    }
}

#[test]
fn zip_checks_manifest_main_identity_and_all_member_hashes() {
    let bytes = package(
        INVOICE,
        "sheet.jsheet",
        "jsheet",
        CompressionMethod::Deflated,
        true,
    );
    assert!(load(&bytes).unwrap_err().location.starts_with("assets/"));
    let renamed = package(
        PROPOSAL,
        "sheet.jsheet",
        "jsheet",
        CompressionMethod::Stored,
        false,
    );
    assert!(load(&renamed).unwrap_err().message.contains("differs"));
    assert!(load(b"PK\x03\x04junk").is_err());
}
