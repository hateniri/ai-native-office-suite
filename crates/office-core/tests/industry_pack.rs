use office_core::{
    Document, forms::generate_from_template, load, operations::block_text, validate,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    io::{Cursor, Read},
};
use zip::ZipArchive;

const EXAMPLE: &[u8] = include_bytes!("../../../docs/examples/power-of-attorney.choba-pack");
const DOCUMENT: &[u8] = include_bytes!("../../../tests/fixtures/package/image.jmd");
const SCHEMA: &str = include_str!("../../../docs/schemas/pack-manifest.json");

fn member(archive: &[u8], path: &str) -> Vec<u8> {
    let mut zip = ZipArchive::new(Cursor::new(archive)).unwrap();
    let mut bytes = Vec::new();
    zip.by_name(path).unwrap().read_to_end(&mut bytes).unwrap();
    bytes
}

fn manifest(archive: &[u8]) -> Value {
    serde_json::from_slice(&member(archive, "manifest.json")).unwrap()
}

fn schema() -> jsonschema::Validator {
    jsonschema::validator_for(&serde_json::from_str(SCHEMA).unwrap()).unwrap()
}

#[test]
fn appendix_manifest_accounts_for_every_payload_and_its_uncompressed_digest() {
    let manifest = manifest(EXAMPLE);
    schema().validate(&manifest).unwrap();
    let zip = ZipArchive::new(Cursor::new(EXAMPLE)).unwrap();
    assert_eq!(zip.len(), 6);
    let mut unlisted: BTreeSet<_> = zip.file_names().collect();
    assert!(unlisted.remove("manifest.json"));
    assert_eq!(unlisted.len(), 5);
    for file in manifest["files"].as_array().unwrap() {
        let path = file["path"].as_str().unwrap();
        assert!(unlisted.remove(path), "duplicate or missing member {path}");
        let digest = Sha256::digest(member(EXAMPLE, path));
        assert_eq!(file["sha256"], format!("{digest:x}"), "{path}");
    }
    assert!(unlisted.is_empty(), "{unlisted:?}");
}

#[test]
fn renaming_the_two_zip_fixtures_cannot_satisfy_the_other_manifest() {
    let schema = schema();
    assert!(load(DOCUMENT).is_ok());
    assert!(!schema.is_valid(&manifest(DOCUMENT)));
    assert!(load(EXAMPLE).is_err());
    let mut pack = manifest(EXAMPLE);
    for reserved in ["format", "format_version", "main", "main_file"] {
        pack[reserved] = json!("jmd");
        assert!(!schema.is_valid(&pack), "{reserved}");
        pack.as_object_mut().unwrap().remove(reserved);
    }
}

#[test]
fn manifest_schema_accepts_passive_extensions_and_rejects_invalid_inventory() {
    let schema = schema();
    let mut pack = manifest(EXAMPLE);
    pack["pack_version"] = json!("1.1");
    pack["edition_note"] = json!({"ja": "補足"});
    pack["files"][0]["caption"] = json!("書式");
    assert!(schema.is_valid(&pack));

    for (pointer, invalid) in [
        ("/kind", json!("document")),
        ("/pack_version", json!("2.0")),
        ("/license", json!(" ")),
        ("/files/0/sha256", json!("abc")),
        ("/files/0/path", json!("templates/../delegation.jmd")),
        ("/files/0/path", json!("templates/delegation.js")),
    ] {
        let mut changed = pack.clone();
        *changed.pointer_mut(pointer).unwrap() = invalid;
        assert!(!schema.is_valid(&changed), "{pointer}");
    }
    for pointer in [
        "/pack_version",
        "/pack_id",
        "/version",
        "/schema_version",
        "/files/0/path",
        "/files/0/sha256",
    ] {
        let mut changed = pack.clone();
        let value = changed.pointer_mut(pointer).unwrap();
        *value = json!(format!("{}\n", value.as_str().unwrap()));
        assert!(!schema.is_valid(&changed), "{pointer}");
    }
    pack.as_object_mut().unwrap().remove("kind");
    assert!(!schema.is_valid(&pack));
}

#[test]
fn delegation_fills_the_four_declared_fields_and_reopens_as_an_ordinary_document() {
    let definitions: Value =
        serde_json::from_slice(&member(EXAMPLE, "fields/delegation.json")).unwrap();
    let fields = definitions["fields"].as_array().unwrap();
    assert_eq!(fields.len(), 4);
    assert!(
        fields
            .iter()
            .all(|field| field["required"].as_bool() == Some(true))
    );
    let names: BTreeSet<_> = fields
        .iter()
        .map(|field| field["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        BTreeSet::from(["宛名", "日付", "委任事項", "記名押印"])
    );

    let source = member(EXAMPLE, "templates/delegation.jmd");
    let template = load(&source).unwrap();
    let data = json!({"fields": {
        "宛名": "青葉事務所", "日付": "2026-12-08",
        "委任事項": "資料の受け取り", "記名押印": "山田花子"
    }});
    let generated = generate_from_template(&source, &template, data, "委任状", "local").unwrap();
    assert_ne!(generated.id, template.id());
    let reopened = load(&generated.bytes).unwrap();
    assert!(validate(&reopened).is_empty());
    let Document::Doc(doc) = reopened else {
        panic!("expected a JMD document");
    };
    let paragraphs: Vec<_> = doc.blocks.iter().map(block_text).collect();
    assert_eq!(
        paragraphs,
        [
            "委任状",
            "青葉事務所 様",
            "私は、次の事項を委任します。",
            "委任事項　資料の受け取り",
            "日付　2026-12-08",
            "委任者　山田花子　印"
        ]
    );
}
