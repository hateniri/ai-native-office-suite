use office_core::{Document, SaveMode, Sheet, content_hash, load, migrate, save, validate};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::{Cursor, Write};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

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
