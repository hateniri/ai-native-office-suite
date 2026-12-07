// Run as an office-core integration test in the merge-tree with main's Package writer.
use office_core::{CURRENT_VERSION, FileEdit, SaveMode, edit_file, load, save};
use serde_json::{Value, json};
use std::io::{Cursor, Read};
use zip::ZipArchive;

const INVOICE: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/invoice.jsheet"
));

#[test]
fn old_files_write_the_same_current_version_in_the_manifest_and_main() {
    for source in [
        INVOICE,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/weekly-report.jmd"
        )),
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/proposal.jslide"
        )),
    ] {
        let mut doc = load(source).unwrap();
        assert_eq!(doc.version().as_str(), "1.0");
        doc.package_mut()
            .files
            .insert("meta/note".into(), b"note".as_slice().into());
        let bytes = save(&doc, SaveMode::Package).unwrap();
        let mut zip = ZipArchive::new(Cursor::new(&bytes)).unwrap();
        let manifest: Value =
            serde_json::from_reader(zip.by_name("manifest.json").unwrap()).unwrap();
        assert_eq!(manifest["format_version"], "1.1");
        let mut main = Vec::new();
        zip.by_name(manifest["main"].as_str().unwrap())
            .unwrap()
            .read_to_end(&mut main)
            .unwrap();
        assert_eq!(main, save(&doc, SaveMode::SingleText).unwrap());
        let reopened = load(&bytes).unwrap();
        assert_eq!(load(&main).unwrap().version(), reopened.version());
        assert_eq!(reopened.version().as_str(), manifest["format_version"]);
        assert_eq!(
            doc.package().unwrap().files,
            reopened.package().unwrap().files
        );
        assert_eq!(save(&reopened, SaveMode::Package).unwrap(), bytes);
    }
}

#[test]
fn editing_a_legacy_package_preserves_its_sidecar_and_unedited_cache() {
    let mut source: Value = serde_json::from_slice(INVOICE).unwrap();
    let sheet = &mut source["sheets"][1];
    let id = sheet["id"].clone();
    sheet["cells"][1]["x-xlsx:formula"] = json!("OLD()");
    sheet["cells"][1]["value"] = json!(17);
    let main = serde_json::to_vec(&source).unwrap();
    // A legacy writer stored these bytes and their original version in the ZIP.
    let package = {
        use sha2::{Digest, Sha256};
        use std::io::Write;
        use zip::{ZipWriter, write::SimpleFileOptions};
        let note = b"old note";
        let files = [
            ("sheet.jsheet", main.as_slice()),
            ("meta/note", note.as_slice()),
        ];
        let manifest = json!({
            "format": "jsheet", "format_version": "1.0", "main": "sheet.jsheet",
            "files": files.map(|(path, bytes)| json!({"path": path, "sha256": format!("{:x}", Sha256::digest(bytes))}))
        });
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let opts = SimpleFileOptions::default();
        zip.start_file("manifest.json", opts).unwrap();
        serde_json::to_writer(&mut zip, &manifest).unwrap();
        for (path, bytes) in files {
            zip.start_file(path, opts).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap().into_inner()
    };
    for (reference, text, expected_cache) in
        [("A1", "表紙", Some(json!(17))), ("A3", "=NEW()", None)]
    {
        let edit: FileEdit = serde_json::from_value(json!({
            "sheet_id": id, "target": {"kind":"layout","reference":reference},
            "value": {"kind":"text","value":text}
        }))
        .unwrap();
        let saved = edit_file(&package, &[edit]).unwrap().unwrap();
        let doc = load(&saved).unwrap();
        assert_eq!(doc.version().as_str(), CURRENT_VERSION);
        assert_eq!(&*doc.package().unwrap().files["meta/note"], b"old note");
        let main: Value =
            serde_json::from_slice(&save(&doc, SaveMode::SingleText).unwrap()).unwrap();
        let cell = &main["sheets"][1]["cells"][1];
        assert_eq!(
            cell["value"],
            if reference == "A3" { text } else { "=OLD()" }
        );
        assert_eq!(cell.get("cached_value"), expected_cache.as_ref());
        assert!(cell.get("x-xlsx:formula").is_none());
        assert_eq!(save(&doc, SaveMode::Package).unwrap(), saved);
    }
}
