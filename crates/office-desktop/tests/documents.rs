use office_desktop::{Documents, OpenDocument};
use office_web::SaveRequest;
use serde_json::{Value, json};
use std::{fs, path::Path};

const REPORT: &[u8] = include_bytes!("../../../tests/fixtures/weekly-report.jmd");
const SHEET: &[u8] = include_bytes!("../../../tests/fixtures/invoice.jsheet");
const SLIDES: &[u8] = include_bytes!("../../../tests/fixtures/proposal.jslide");
const PACKAGE: &[u8] = include_bytes!("../../../tests/fixtures/package/image.jmd");

fn view(document: OpenDocument) -> Value {
    serde_json::to_value(document).unwrap()
}

fn request(base: &Value, edits: &[Value]) -> SaveRequest {
    serde_json::from_value(json!({"base_revision": base["revision"], "edits": edits})).unwrap()
}

fn save(docs: &Documents, base: &Value, edits: &[Value]) -> Value {
    view(
        docs.save(base["selection"].as_u64().unwrap(), &request(base, edits))
            .unwrap(),
    )
}

fn text_edit(block: &Value, text: &str) -> Value {
    json!({"block_id": block["id"], "inline_path": [0], "text": text})
}

fn round_trip(name: &str, bytes: &[u8], edit: impl FnOnce(&Value) -> Value, expected: &str) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(name);
    fs::write(&path, bytes).unwrap();
    let docs = Documents::default();
    let before = view(docs.open(&path).unwrap());
    assert!(before.get("inverse").is_none());
    assert_eq!(save(&docs, &before, &[]), before);
    assert_eq!(fs::read(&path).unwrap(), bytes);

    let after = save(&docs, &before, &[edit(&before)]);
    assert!(after.get("inverse").is_none());
    assert_eq!(after["content_hash"], expected);
    assert_ne!(after["revision"], before["revision"]);
    let written = fs::read(&path).unwrap();
    assert_eq!(view(Documents::default().open(&path).unwrap()), after);
    assert_eq!(save(&docs, &after, &[]), after);
    assert_eq!(fs::read(&path).unwrap(), written);
}

#[test]
fn edit_and_reopen_report() {
    round_trip(
        "report.jmd",
        REPORT,
        |v| text_edit(&v["blocks"][0], "点検アプリの進捗（確認済み）"),
        "sha256:cff61022fbc7482aab34abeeab72bdb4790fda05805fb163c9d87d68aea7d14a",
    );
}

#[test]
fn edit_and_reopen_sheet() {
    round_trip(
        "invoice.jsheet",
        SHEET,
        |v| {
            let sheet = &v["sheets"][0];
            json!({"sheet_id":sheet["id"], "target":{"kind":"table", "row_id":sheet["rows"][0]["id"],
            "column_id":sheet["columns"][1]["id"]}, "value":{"kind":"number","value":"4"}})
        },
        "sha256:16ab070b0413099655b921c3cdf4ed2bc2e5a6cc60b793b60ecec553b4a766fc",
    );
}

#[test]
fn edit_and_reopen_slides() {
    round_trip(
        "proposal.jslide",
        SLIDES,
        |v| {
            text_edit(
                &v["slides"][0]["blocks"][0]["items"][0],
                "初週は三つの現場で試します。",
            )
        },
        "sha256:07d3cbc9a13cbb7aa7bfc93de790ec3422e0861d3a27cc61a0f08067defeb096",
    );
}

#[test]
fn package_edit_and_revert_restores_every_byte() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("image.jmd");
    fs::write(&path, PACKAGE).unwrap();
    let docs = Documents::default();
    let before = view(docs.open(&path).unwrap());
    assert_eq!(
        before["content_hash"],
        "sha256:e869356d1963c4039045139a47a7c25664214e45005468443be251c50f8ce100"
    );
    let heading = &before["blocks"][0];
    let after = save(&docs, &before, &[text_edit(heading, "新版の色見本")]);
    assert_ne!(before["content_hash"], after["content_hash"]);
    assert!(fs::read(&path).unwrap().starts_with(b"PK\x03\x04"));
    let reopened = Documents::default();
    let current = view(reopened.open(&path).unwrap());
    assert_eq!(current, after);
    let original = heading["content"][0]["text"].as_str().unwrap();
    let restored = save(
        &reopened,
        &current,
        &[text_edit(&current["blocks"][0], original)],
    );
    assert_eq!(restored, before);
    assert_eq!(fs::read(&path).unwrap(), PACKAGE);
}

#[test]
fn external_byte_change_conflicts_even_if_content_hash_is_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("report.jmd");
    fs::write(&path, REPORT).unwrap();
    let docs = Documents::default();
    let before = view(docs.open(&path).unwrap());
    let external = [REPORT, b"\n"].concat();
    fs::write(&path, &external).unwrap();
    let current = view(docs.current().unwrap().unwrap());
    assert_eq!(current["content_hash"], before["content_hash"]);
    assert_ne!(current["revision"], before["revision"]);
    let edit = text_edit(&before["blocks"][0], "競合する編集");
    let error = docs
        .save(
            before["selection"].as_u64().unwrap(),
            &request(&before, &[edit]),
        )
        .unwrap_err();
    assert!(error.contains("別の操作で更新"));
    assert_eq!(fs::read(&path).unwrap(), external);
}

#[test]
fn failed_opens_keep_the_active_file_and_old_selections_cannot_save() {
    let dir = tempfile::tempdir().unwrap();
    let first = dir.path().join("one.jmd");
    let second = dir.path().join("two.jmd");
    fs::write(&first, REPORT).unwrap();
    fs::write(&second, REPORT).unwrap();
    let docs = Documents::default();
    assert!(docs.current().unwrap().is_none());
    let before = view(docs.open(&first).unwrap());
    let current = view(docs.open(&second).unwrap());
    assert_eq!(before["revision"], current["revision"]);
    assert_ne!(before["selection"], current["selection"]);
    let missing = dir.path().join("missing.jmd");
    assert!(docs.open(&missing).unwrap_err().contains("missing.jmd"));
    assert!(
        docs.open(Path::new("unsupported.txt"))
            .unwrap_err()
            .contains("拡張子")
    );
    assert_eq!(view(docs.current().unwrap().unwrap()), current);
    let edit = text_edit(&before["blocks"][0], "別ファイルへの編集");
    assert!(
        docs.save(
            before["selection"].as_u64().unwrap(),
            &request(&before, &[edit])
        )
        .unwrap_err()
        .contains("切り替わりました")
    );
    assert_eq!(fs::read(&first).unwrap(), REPORT);
    assert_eq!(fs::read(&second).unwrap(), REPORT);
}

#[test]
fn sample_is_created_evaluated_and_saved_only_for_the_current_selection() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("見積書.jsheet");
    let docs = Documents::default();
    let before = view(docs.open_sample(&path).unwrap());
    let bytes = fs::read(&path).unwrap();
    assert!(
        docs.open_sample(&path)
            .unwrap_err()
            .contains("見積書.jsheet")
    );
    assert_eq!(view(docs.current().unwrap().unwrap()), before);
    let table = &before["sheets"][0];
    let edit = json!({"sheet_id":table["id"],"target":{"kind":"table","row_id":table["rows"][1]["id"],
        "column_id":table["columns"][1]["id"]},"value":{"kind":"number","value":"4"}});
    let selection = before["selection"].as_u64().unwrap();
    let pending = request(&before, std::slice::from_ref(&edit));
    let live = serde_json::to_value(docs.evaluate(selection, &pending).unwrap()).unwrap();
    assert_eq!(fs::read(&path).unwrap(), bytes);
    assert!(docs.evaluate(selection + 1, &pending).is_err());
    let after = save(&docs, &before, &[edit]);
    assert_eq!(after["sheets"], live["sheets"]);
    assert_ne!(after["sheets"], before["sheets"]);
}

#[test]
fn native_sheet_operations_keep_the_flat_inverse() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("estimate.jsheet");
    let docs = Documents::default();
    let before = view(docs.open_sample(&path).unwrap());
    let source = fs::read(&path).unwrap();
    let selection = before["selection"].as_u64().unwrap();
    let edits = [json!({"sheet_id":before["sheets"][1]["id"],
        "operation":{"kind":"set_width","column":1,"width_px":147}})];
    let preview =
        serde_json::to_value(docs.evaluate(selection, &request(&before, &edits)).unwrap()).unwrap();
    let after = save(&docs, &before, &edits);
    assert_eq!(after["inverse"], preview["inverse"]);
    let inverse = after["inverse"].as_array().unwrap();
    assert_eq!(inverse.len(), 1);
    assert_eq!(inverse[0]["operation"]["kind"], "restore_width");
    save(&docs, &after, inverse);
    assert_eq!(fs::read(&path).unwrap(), source);
}
