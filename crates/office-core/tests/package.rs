use office_core::{Document, SaveMode, content_hash, load, migrate, save, validate};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    io::{Cursor, Read, Write},
    sync::Arc,
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

const IMAGE_PACKAGE: &[u8] = include_bytes!("../../../tests/fixtures/package/image.jmd");
const PNG: &str = "assets/01J9Z3K7Q8M2N4P6R8T0V2X4Z0.png";
const ORPHAN: &str = "assets/01J9Z3K7Q8M2N4P6R8T0V2X4Z1.bin";
const META: &str = "meta/preview/info";
const REPORT: &[u8] = include_bytes!("../../../tests/fixtures/canonical/weekly-report.jmd");
const INVOICE: &[u8] = include_bytes!("../../../tests/fixtures/invoice.jsheet");
const DECK: &[u8] = include_bytes!("../../../tests/fixtures/proposal.jslide");

fn packed(doc: &Document) -> Vec<u8> {
    save(doc, SaveMode::Package).unwrap()
}

fn members(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..zip.len())
        .map(|i| {
            let mut file = zip.by_index(i).unwrap();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            (file.name().to_owned(), data)
        })
        .collect()
}

// Rebuilding the container recalculates ZIP CRCs independently of the manifest.
fn archive(files: BTreeMap<String, Vec<u8>>) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in files {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(&data).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[test]
fn independent_png_fixture_matches_two_writes_and_a_reopened_package_byte_for_byte() {
    let files = members(IMAGE_PACKAGE);
    let mut fresh = load(&files["document.jmd"]).unwrap();
    for path in [META, ORPHAN, PNG] {
        fresh
            .package_mut()
            .files
            .insert(path.into(), files[path].as_slice().into());
    }
    assert!(validate(&fresh).is_empty());
    let first = packed(&fresh);
    assert_eq!(first, packed(&fresh));
    assert_eq!(first, IMAGE_PACKAGE);
    let doc = load(IMAGE_PACKAGE).unwrap();
    let sidecars = &doc.package().unwrap().files;
    assert_eq!(sidecars, &fresh.package().unwrap().files);
    assert_eq!(&sidecars[PNG][..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(
        format!("{:x}", Sha256::digest(&sidecars[PNG])),
        "7f2538a6e81af23e034f8ca2efc2cb5f1d7d709f502fa30bdccfebe774e4ecab"
    );
    assert_eq!(sidecars[ORPHAN].as_ref(), b"\x00\xff\x01\x80");
    assert_eq!(sidecars[META].as_ref(), b"v1\x00\r\n");
    assert_eq!(packed(&doc), IMAGE_PACKAGE);

    let mut zip = ZipArchive::new(Cursor::new(first)).unwrap();
    for (i, path) in ["manifest.json", "document.jmd", PNG, ORPHAN, META]
        .into_iter()
        .enumerate()
    {
        let f = zip.by_index(i).unwrap();
        assert_eq!(f.name(), path);
        assert_eq!(f.compression(), CompressionMethod::Stored);
        assert_eq!(f.unix_mode(), Some(0o100644));
        let time = f.last_modified().unwrap();
        assert_eq!((time.datepart(), time.timepart()), (33, 0));
    }
    let hash = content_hash(&fresh).unwrap();
    fresh
        .package_mut()
        .files
        .insert(ORPHAN.into(), Arc::from(b"replacement".as_slice()));
    assert_eq!(content_hash(&fresh).unwrap(), hash);
    assert_eq!(members(&packed(&fresh))[ORPHAN], b"replacement");
    assert_eq!(
        doc.package().unwrap().files[ORPHAN].as_ref(),
        b"\x00\xff\x01\x80"
    );
}

#[test]
fn empty_packages_and_single_text_have_the_same_canonical_main_in_both_directions() {
    for (single, main) in [
        (REPORT, "document.jmd"),
        (INVOICE, "sheet.jsheet"),
        (DECK, "slides.jslide"),
    ] {
        let original = load(single).unwrap();
        let bytes = packed(&original);
        let files = members(&bytes);
        assert_eq!(files.len(), 2);
        assert_eq!(files[main], single);
        let reopened = load(&bytes).unwrap();
        assert!(reopened.package().unwrap().files.is_empty());
        assert_eq!(save(&reopened, SaveMode::SingleText).unwrap(), single);
        assert_eq!(packed(&load(&files[main]).unwrap()), bytes);
        assert_eq!(
            content_hash(&original).unwrap(),
            content_hash(&reopened).unwrap()
        );
    }
}

#[test]
fn altered_asset_with_valid_zip_crc_fails_manifest_digest() {
    let mut files = members(&packed(&load(IMAGE_PACKAGE).unwrap()));
    files.get_mut(PNG).unwrap()[0] ^= 1;
    let error = load(&archive(files)).unwrap_err();
    assert_eq!(error.location, PNG);
    assert!(error.message.contains("SHA-256"));
}

#[test]
fn packaged_json_edits_check_explicit_source_members_before_replacing_the_file() {
    let mut original: Value = serde_json::from_slice(DECK).unwrap();
    original["slides"][0]["notes_blocks"] = json!([]);
    let mut files = members(&packed(&load(DECK).unwrap()));
    let mut manifest: Value = serde_json::from_slice(&files["manifest.json"]).unwrap();
    let edit = serde_json::from_value(json!({
        "block_id": original["slides"][0]["blocks"][0]["items"][0]["id"],
        "inline_path": [0], "text": "編集した段落"
    }))
    .unwrap();
    for (attrs, with_quote) in [
        (json!({"style": "body"}), false),
        (json!({}), false),
        (json!({}), true),
    ] {
        let mut deck = original.clone();
        deck["slides"][0]["blocks"][0]["items"][0]["attrs"] = attrs.clone();
        if with_quote {
            deck["slides"][1]["notes_blocks"] = json!([{
                "id": "01J9Z3K7Q8M2N4P6R8T0V2X4Z9", "type": "quote", "attrs": {}
            }]);
        }
        let main = serde_json::to_vec(&deck).unwrap();
        manifest["files"][0]["sha256"] = json!(format!("{:x}", Sha256::digest(&main)));
        files.insert("slides.jslide".into(), main);
        files.insert(
            "manifest.json".into(),
            serde_json::to_vec(&manifest).unwrap(),
        );
        let bytes = archive(files.clone());
        assert!(office_core::edit_file(&bytes, &[]).unwrap().is_none());
        let result = office_core::edit_file(&bytes, std::slice::from_ref(&edit));
        if with_quote {
            assert!(
                result
                    .unwrap_err()
                    .0
                    .contains("/slides/1/notes_blocks/0/attrs")
            );
        } else {
            let written = members(&result.unwrap().unwrap());
            let saved: Value = serde_json::from_slice(&written["slides.jslide"]).unwrap();
            let mut expected = deck.clone();
            expected["slides"][0]
                .as_object_mut()
                .unwrap()
                .remove("notes_blocks");
            let paragraph = &mut expected["slides"][0]["blocks"][0]["items"][0];
            if attrs == json!({}) {
                paragraph.as_object_mut().unwrap().remove("attrs");
            }
            paragraph["content"][0]["text"] = json!("編集した段落");
            assert_eq!(saved, expected);
        }
    }
}

#[test]
fn missing_package_image_is_located_and_external_single_text_can_still_open() {
    let mut files = members(IMAGE_PACKAGE);
    let text = load(&files["document.jmd"]).unwrap();
    assert!(validate(&text).is_empty());
    assert!(save(&text, SaveMode::Package).unwrap_err().0.contains(PNG));
    files.remove(PNG);
    let mut manifest: Value = serde_json::from_slice(&files["manifest.json"]).unwrap();
    manifest["files"]
        .as_array_mut()
        .unwrap()
        .retain(|f| f["path"] != PNG);
    files.insert(
        "manifest.json".into(),
        serde_json::to_vec(&manifest).unwrap(),
    );
    let doc = load(&archive(files)).unwrap();
    let issues = validate(&doc);
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].code, "missing_asset");
    assert_eq!(issues[0].location, "/blocks/1/content/0/src");
    assert!(issues[0].message.contains(PNG));
    assert!(save(&doc, SaveMode::Package).is_err());
}

#[test]
fn checking_references_covers_slide_notes_attachments_and_rich_cells() {
    let image = json!({"t":"image","src":PNG,"alt":"四色"});
    let link = json!({"t":"link","href":"https://example.test","content":[image]});
    let mut d: Value = serde_json::from_slice(DECK).unwrap();
    let note = &mut d["slides"][0]["notes_blocks"][0];
    note["type"] = json!("image");
    note["attrs"] = json!({"src":PNG});
    note["content"] = json!([link]);
    let mut s: Value = serde_json::from_slice(INVOICE).unwrap();
    let table = &mut s["sheets"][0];
    table["columns"][0]["type"] = json!("attachment");
    let column = table["columns"][0]["id"].as_str().unwrap().to_owned();
    table["rows"][0]["cells"][&column] = json!(PNG);
    s["sheets"][1]["cells"][0]["value"] = json!([image]);
    for (value, expected) in [
        (
            d,
            vec![
                "/slides/0/notes_blocks/0/attrs/src".to_owned(),
                "/slides/0/notes_blocks/0/content/0/content/0/src".to_owned(),
            ],
        ),
        (
            s,
            vec![
                format!("/sheets/0/rows/0/cells/{column}"),
                "/sheets/1/cells/0/value/0/src".to_owned(),
            ],
        ),
    ] {
        let mut doc = load(&serde_json::to_vec(&value).unwrap()).unwrap();
        doc.package_mut();
        let paths: Vec<_> = validate(&doc)
            .into_iter()
            .filter(|issue| issue.code == "missing_asset")
            .map(|issue| issue.location)
            .collect();
        assert_eq!(paths, expected);
        doc.package_mut()
            .files
            .insert(PNG.into(), Arc::from([42u8]));
        assert!(
            validate(&load(&packed(&doc)).unwrap())
                .iter()
                .all(|issue| issue.code != "missing_asset")
        );
    }
}

#[test]
fn writer_and_reader_only_accept_permitted_file_paths() {
    for path in [
        "document.jmd",
        "manifest.json",
        "../image.png",
        "assets/name.png",
        "meta/a/../b",
        "meta/a\\b",
    ] {
        let mut doc = load(REPORT).unwrap();
        doc.package_mut()
            .files
            .insert(path.into(), Arc::from([1u8]));
        assert!(save(&doc, SaveMode::Package).unwrap_err().0.contains(path));
    }
    let mut files = members(IMAGE_PACKAGE);
    files.insert("meta/../".into(), Vec::new());
    assert_eq!(load(&archive(files)).unwrap_err().location, "meta/../");
}

#[test]
fn extensions_in_the_manifest_and_its_files_survive_repacking() {
    let mut files = members(IMAGE_PACKAGE);
    let mut manifest: Value = serde_json::from_slice(&files["manifest.json"]).unwrap();
    manifest["x-container"] = json!({"nested":[1,2]});
    manifest["files"][0]["x-main"] = json!(null);
    manifest["files"][1]["x-image"] = json!({"label":"四色"});
    files.insert(
        "manifest.json".into(),
        serde_json::to_vec(&manifest).unwrap(),
    );
    let repacked = packed(&load(&archive(files)).unwrap());
    let saved: Value = serde_json::from_slice(&members(&repacked)["manifest.json"]).unwrap();
    assert_eq!(saved, manifest);
    assert_eq!(packed(&load(&repacked).unwrap()), repacked);
}

#[test]
fn forward_migration_preserves_ids_unknown_blocks_and_package_contents() {
    let mut source: Value = serde_json::from_slice(DECK).unwrap();
    source["format_version"] = json!("0.17");
    source["x-plugin"] = json!({"style":"custom"});
    let block = &mut source["slides"][0]["notes_blocks"][0];
    block["type"] = json!("plugin.example.diagram");
    block["x-payload"] = json!([null, {"future":"値"}]);
    let mut old = load(&serde_json::to_vec(&source).unwrap()).unwrap();
    old.package_mut()
        .files
        .insert(META.into(), Arc::from([0, 255]));
    let migrated = migrate(old.clone(), "0.17").unwrap();
    assert_eq!(old.id(), migrated.id());
    assert_eq!(old.package(), migrated.package());
    assert_eq!(migrated.version().as_str(), "1.0");
    let Document::Slides(old) = old else { panic!() };
    let Document::Slides(new) = &migrated else {
        panic!()
    };
    assert_eq!(old.extra, new.extra);
    assert_eq!(old.slides, new.slides);
    assert_eq!(load(&packed(&migrated)).unwrap(), migrated);
    for (from, why) in [
        ("0.17", "differs"),
        ("2.0", "unsupported major"),
        ("1.0.1", "major.minor"),
        ("-1.0", "major.minor"),
    ] {
        let error = migrate(migrated.clone(), from).unwrap_err();
        assert_eq!(error.location, "/format_version");
        assert!(error.message.contains(why), "{error}");
    }
    assert_eq!(migrate(migrated.clone(), "1.0").unwrap(), migrated);
}
