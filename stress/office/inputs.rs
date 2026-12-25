use super::{DOC, measure::Sample};
use office_core::{
    Document, Sheet, load, operations::Evaluator, pack::Registry, save, snapshot::digest,
};
use office_web::Editor;
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{BufReader, Seek},
    path::Path,
    process::{Command, Stdio},
};

fn verify_preservation(id: &str, doc: &Document, saved: &[u8], source: &[u8]) {
    let again = load(saved).unwrap();
    assert_eq!(doc.id(), again.id());
    assert_eq!(doc, &again);
    assert_eq!(save(&again, again.save_mode()).unwrap(), saved);
    if id.ends_with("drop-last") {
        let mut original = source.to_vec();
        original.push(b'\n');
        assert_eq!(again, load(&original).unwrap());
    } else if id == "zip-metadata" {
        assert_eq!(
            &*again.package().unwrap().files["meta/note.bin"],
            &[0, 1, 255]
        );
        assert!(saved.windows(6).any(|s| s == b"x-note"));
    } else if let Document::Sheet(book) = &again {
        let Sheet::Layout(sheet) = &book.sheets[0] else {
            panic!("expected layout sheet")
        };
        let cell = &sheet.cells[0];
        if id.starts_with("formula-") {
            let reason = Evaluator::new(book).layout_cell(sheet, cell).unwrap_err();
            assert!(reason.location.contains("A1") && !reason.message.is_empty());
            let original: Value = serde_json::from_slice(source).unwrap();
            assert_eq!(cell.value, original["sheets"][0]["cells"][0]["value"]);
        } else {
            assert_eq!(cell.value, "z".repeat((1 << 20) + 1));
        }
    } else if id.starts_with("jslide-") {
        let original: Value = serde_json::from_slice(source).unwrap();
        let after: Value = serde_json::from_slice(saved).unwrap();
        assert_eq!(
            after["slides"][0]["blocks"],
            original["slides"][0]["blocks"]
        );
    } else {
        assert!(std::str::from_utf8(saved).unwrap().contains("x-report:"));
    }
}

fn sentinel(dir: &Path) -> Vec<(std::ffi::OsString, String)> {
    let mut list: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|file| {
            let file = file.unwrap();
            (file.file_name(), digest(&fs::read(file.path()).unwrap()))
        })
        .collect();
    list.sort();
    list
}

fn run(test: &str) {
    let id = test.replace('_', "-");
    let ledger: Value =
        serde_json::from_slice(&fs::read(env::var_os("OFFICE_STRESS_LEDGER").unwrap()).unwrap())
            .unwrap();
    let row = &ledger[&id];
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("source.jmd");
    fs::write(&path, DOC).unwrap();
    let registry = Registry::new(root.path());
    registry
        .import(
            "example.choba-pack",
            include_bytes!("../seeds/example.choba-pack"),
        )
        .unwrap();
    let before = sentinel(root.path());
    let editor = Editor::open(&path).unwrap();
    // Materialize outside the measurement. Stream large HTTP requests from disk.
    let mut input = tempfile::tempfile().unwrap();
    let status = Command::new(env::var_os("OFFICE_STRESS_GEN").unwrap())
        .args(
            row["args"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| a.as_str().unwrap()),
        )
        .stdout(Stdio::from(input.try_clone().unwrap()))
        .status()
        .unwrap();
    assert!(status.success());
    input.rewind().unwrap();
    assert_eq!(
        office_core::snapshot::digest_reader(&mut input).unwrap(),
        row["sha256"]
    );
    input.rewind().unwrap();
    let size = input.metadata().unwrap().len();
    let mut data = Vec::new();
    let entry = row["entry"].as_str().unwrap();
    if !entry.starts_with("http.") {
        std::io::Read::read_to_end(&mut input, &mut data).unwrap();
    }
    let mut status = None;
    let mut output = Vec::new();
    let limit = row["timeout_seconds"].as_u64().unwrap();
    let sample = Sample::begin(&id, "input", limit);
    let (observed, reason) = if entry.starts_with("http.") {
        office_web::serve_one(&mut BufReader::new(input), &mut output, &editor, 3000).unwrap();
        let response = std::str::from_utf8(&output).unwrap();
        let (headers, body) = response.split_once("\r\n\r\n").unwrap();
        let code: u16 = headers.split_whitespace().nth(1).unwrap().parse().unwrap();
        status = Some(code);
        let payload: Value = serde_json::from_str(body).unwrap();
        if (400..500).contains(&code) {
            assert!(payload["error"].as_str().is_some_and(|s| !s.is_empty()));
            ("reject", payload["error"].clone())
        } else {
            assert_eq!(code, 200);
            assert_eq!(payload["revision"], digest(DOC));
            ("accept_preserve", Value::Null)
        }
    } else if entry == "pack.import" {
        match registry.import("example.choba-pack", &data) {
            Err(e) => {
                assert!(!e.path.is_empty() && !e.reason.is_empty());
                ("reject", json!({"path":e.path,"reason":e.reason}))
            }
            Ok(_) => ("accept_preserve", Value::Null),
        }
    } else {
        match load(&data) {
            Err(e) => {
                assert!(
                    e.line > 0 && e.column > 0 && !e.location.is_empty() && !e.message.is_empty()
                );
                (
                    "reject",
                    json!({"line":e.line,"column":e.column,"location":e.location,"reason":e.message}),
                )
            }
            Ok(doc) => {
                output = save(&doc, doc.save_mode()).unwrap();
                if row["expected"] == "accept_preserve" {
                    verify_preservation(&id, &doc, &output, &data);
                }
                ("accept_preserve", Value::Null)
            }
        }
    };
    let (seconds,rss)=sample.finish(output.len(),json!({"expected":row["expected"],"observed":observed,
        "guard":row["guard"],"sha256":row["sha256"],"input_bytes":size,"reason":reason,"http_status":status}));
    assert_eq!(before, sentinel(root.path()));
    assert_eq!(row["expected"], observed, "{id}");
    assert_eq!(row["http_status"], json!(status));
    assert!(seconds <= limit as f64);
    assert!(rss <= row["rss_limit_mib"].as_u64().unwrap() << 20);
}

macro_rules! cases {
    ($($name:ident),+ $(,)?) => { $(#[test] fn $name() {run(stringify!($name));})+ };
}
cases!(
    jmd_empty,
    jmd_random,
    jmd_magic,
    jmd_cut_10,
    jmd_cut_25,
    jmd_cut_50,
    jmd_cut_90,
    jmd_drop_last,
    jsheet_empty,
    jsheet_random,
    jsheet_magic,
    jsheet_cut_10,
    jsheet_cut_25,
    jsheet_cut_50,
    jsheet_cut_90,
    jsheet_drop_last,
    jslide_empty,
    jslide_random,
    jslide_magic,
    jslide_cut_10,
    jslide_cut_25,
    jslide_cut_50,
    jslide_cut_90,
    jslide_drop_last,
    http_document_below,
    http_document_at,
    http_document_over,
    http_pack_below,
    http_pack_at,
    http_pack_over,
    http_document_malformed,
    http_document_short,
    http_document_media,
    http_document_stale,
    http_document_missing_length,
    http_document_duplicate_length,
    pack_magic,
    pack_tail,
    pack_missing,
    pack_kind,
    pack_missing_file,
    pack_digest,
    pack_unlisted,
    pack_path,
    pack_executable,
    pack_local_name,
    pack_manifest_limit,
    pack_payload_limit,
    zip_duplicate,
    zip_no_manifest,
    zip_bad_utf8,
    zip_no_main,
    zip_main_name,
    zip_version,
    zip_digest,
    zip_unlisted,
    zip_repeated,
    zip_parent,
    zip_manifest_limit,
    zip_main_limit,
    zip_total_limit,
    zip_local_name,
    zip_local_method,
    zip_metadata,
    jmd_bom,
    jmd_nul,
    jmd_utf8,
    jmd_wrong_format,
    jmd_bad_id,
    jmd_bad_date,
    jmd_plugin,
    jmd_extra,
    jsheet_duplicate,
    jsheet_nfc,
    jsheet_control,
    jsheet_depth,
    jsheet_long,
    jsheet_version,
    jsheet_grid,
    jsheet_missing_value,
    jslide_size,
    jslide_missing_notes,
    jslide_type,
    jslide_extra,
    jslide_xml,
    formula_cycle,
    formula_depth,
    formula_over,
);
