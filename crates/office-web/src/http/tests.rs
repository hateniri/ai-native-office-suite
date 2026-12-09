use super::*;
use office_core::Id;
use serde_json::{Value, json};
use std::{fs, path::PathBuf};

const REPORT: &[u8] = include_bytes!("../../../../tests/fixtures/weekly-report.jmd");
const INVOICE: &[u8] = include_bytes!("../../../../tests/fixtures/invoice.jsheet");
const PROPOSAL: &[u8] = include_bytes!("../../../../tests/fixtures/proposal.jslide");
const GOLDEN: &str = "sha256:c7a21cc7a9bec37de6639f963d4a074768a692630d7034c83ff8bb9467f2d435";

struct Sample {
    directory: PathBuf,
    file: PathBuf,
    editor: Editor,
}
impl Sample {
    fn new(bytes: &[u8]) -> Self {
        Self::named("weekly-report.jmd", bytes)
    }
    fn named(name: &str, bytes: &[u8]) -> Self {
        let directory =
            std::env::temp_dir().join(format!("office-web-test-{}", Id::generate().unwrap()));
        fs::create_dir(&directory).unwrap();
        let file = directory.join(name);
        fs::write(&file, bytes).unwrap();
        let editor = Editor::open(&file).unwrap();
        Self {
            directory,
            file,
            editor,
        }
    }
    fn model(&self) -> Value {
        let reply = self.request("GET", "/api/document", None);
        assert_eq!(reply.status, 200);
        serde_json::from_slice(&reply.body).unwrap()
    }
    fn request(&self, method: &str, path: &str, payload: Option<&Value>) -> Reply {
        let body = payload.map(Value::to_string).unwrap_or_default();
        let head = format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:3000\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );
        let request = head + &body;
        handle(&mut request.as_bytes(), &self.editor, 3000)
    }
    fn save(&self, model: &Value, edits: Value) -> Reply {
        self.request(
            "POST",
            "/api/document",
            Some(&json!({"base_revision":model["revision"], "edits":edits})),
        )
    }
}
impl Drop for Sample {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}
fn heading(model: &Value, text: &str) -> Value {
    json!({"block_id":model["blocks"][0]["id"], "inline_path":[0], "text":text})
}

#[test]
fn removing_an_unknown_pack_returns_404_with_its_id_and_reason() {
    let sample = Sample::new(REPORT);
    let id = "01KBY400000000000000000000";
    let endpoint = format!("/api/templates/packs/{id}");
    let missing = || {
        let reply = sample.request("DELETE", &endpoint, None);
        assert_eq!(reply.status, 404);
        let body: Value = serde_json::from_slice(&reply.body).unwrap();
        let message = body["error"].as_str().unwrap();
        assert!(
            message.contains(id) && message.contains("登録されていません"),
            "{message}"
        );
    };
    missing();
    sample
        .editor
        .packs()
        .import(
            "example.choba-pack",
            include_bytes!("../../../../docs/examples/power-of-attorney.choba-pack"),
        )
        .unwrap();
    let removed = sample.request("DELETE", &endpoint, None);
    assert_eq!(removed.status, 200);
    assert_eq!(removed.body.as_ref(), b"{}");
    missing();
}

#[test]
fn serves_the_bundled_ui_and_document_model() {
    let sample = Sample::new(REPORT);
    for (path, expected) in [
        ("/", "文書エディター"),
        ("/app.js", "/api/document"),
        ("/sheets.js", "sheetSection"),
        ("/dom.js", "createElement"),
        ("/style.css", ".paper"),
    ] {
        let reply = sample.request("GET", path, None);
        let mut response = Vec::new();
        reply.write_to(&mut response).unwrap();
        let wire = std::str::from_utf8(&response).unwrap();
        assert!(wire.starts_with("HTTP/1.1 200 OK\r\n"));
        assert!(wire.contains(expected));
    }
    let model = sample.model();
    assert_eq!(model["header"]["title"], "開発チーム週次報告");
    assert_eq!(model["content_hash"], GOLDEN);
    assert_eq!(model["blocks"][5]["children"][0]["attrs"]["header"], true);
}

#[test]
fn no_edit_keeps_the_original_bytes_including_noncanonical_source() {
    let crlf = std::str::from_utf8(REPORT)
        .unwrap()
        .replace(
            "writing_mode: horizontal",
            "writing_mode: horizontal # 横書き",
        )
        .replace('\n', "\r\n");
    for original in [REPORT, crlf.as_bytes()] {
        let sample = Sample::new(original);
        let model = sample.model();
        assert_eq!(model["content_hash"], GOLDEN);
        for edits in [json!([]), json!([heading(&model, "点検アプリの進捗")])] {
            let reply = sample.save(&model, edits);
            assert_eq!(reply.status, 200);
            assert_eq!(
                serde_json::from_slice::<Value>(&reply.body).unwrap()["content_hash"],
                GOLDEN
            );
            assert_eq!(fs::read(&sample.file).unwrap(), original);
        }
    }
}

#[test]
fn editing_one_block_preserves_vertical_setting_plugin_data_and_identity() {
    let source = std::str::from_utf8(REPORT).unwrap().replace(
        "writing_mode: horizontal",
        "writing_mode: vertical\nx-pricing: {rate: 2}",
    );
    let raw = "::: plugin.future version=2\n<figure>原文</figure>\n:::";
    let sample = Sample::new(format!("{source}\n{raw}\n").as_bytes());
    let model = sample.model();
    let reply = sample.save(&model, json!([heading(&model, "進捗（確認済み）")]));
    assert_eq!(
        reply.status,
        200,
        "{}",
        String::from_utf8_lossy(&reply.body)
    );
    let after = sample.model();
    assert_ne!(after["content_hash"], model["content_hash"]);
    assert_eq!(after["header"]["writing_mode"], "vertical");
    assert_eq!(after["header"]["x-pricing"]["rate"], 2);
    assert_eq!(after["blocks"][0]["content"][0]["text"], "進捗（確認済み）");
    assert_eq!(after["blocks"][0]["id"], model["blocks"][0]["id"]);
    assert_eq!(after["blocks"][10], model["blocks"][10]);
    let canonical = fs::read(&sample.file).unwrap();
    assert!(std::str::from_utf8(&canonical).unwrap().contains(raw));
    assert_eq!(sample.save(&after, json!([])).status, 200);
    assert_eq!(fs::read(&sample.file).unwrap(), canonical);
}

#[test]
fn invalid_batch_or_client_supplied_path_leaves_the_file_untouched() {
    let sample = Sample::new(REPORT);
    let model = sample.model();
    let good = heading(&model, "変更案");
    let unsupported = json!({"block_id":model["blocks"][5]["id"],"inline_path":[0],"text":"表"});
    let rejected = sample.save(&model, json!([good, unsupported]));
    assert_eq!(rejected.status, 422);
    assert!(serde_json::from_slice::<Value>(&rejected.body).unwrap()["error"].is_string());
    let request = json!({"base_revision": model["revision"],"edits":[],"path":"second.jmd"});
    assert_eq!(
        sample
            .request("POST", "/api/document", Some(&request))
            .status,
        400
    );
    assert_eq!(sample.request("GET", "/second.jmd", None).status, 404);
    assert_eq!(fs::read(&sample.file).unwrap(), REPORT);
}

#[test]
fn external_formatting_changes_require_the_new_revision() {
    let sample = Sample::new(REPORT);
    let model = sample.model();
    let mut external = REPORT.to_vec();
    external.push(b'\n');
    fs::write(&sample.file, &external).unwrap();
    assert_eq!(sample.model()["content_hash"], model["content_hash"]);
    assert_eq!(
        sample
            .save(&model, json!([heading(&model, "別の変更")]))
            .status,
        409
    );
    assert_eq!(fs::read(&sample.file).unwrap(), external);
}

#[test]
fn simultaneous_saves_commit_only_one_revision() {
    let sample = Sample::new(REPORT);
    let model = sample.model();
    let mut results = std::thread::scope(|scope| {
        let a = scope.spawn(|| sample.save(&model, json!([heading(&model, "案A")])).status);
        let b = scope.spawn(|| sample.save(&model, json!([heading(&model, "案B")])).status);
        [a.join().unwrap(), b.join().unwrap()]
    });
    results.sort();
    assert_eq!(results, [200, 409]);
    assert_eq!(fs::read_dir(&sample.directory).unwrap().count(), 1);
}

#[test]
fn extension_and_content_must_match_and_invalid_packages_stay_untouched() {
    let sample = Sample::new(REPORT);
    for bytes in [INVOICE, PROPOSAL, b"PK\x03\x04"] {
        fs::write(&sample.file, bytes).unwrap();
        assert!(Editor::open(&sample.file).is_err());
        assert_eq!(fs::read(&sample.file).unwrap(), bytes);
    }
    let unknown = sample.file.with_extension("txt");
    fs::write(&unknown, REPORT).unwrap();
    assert!(
        Editor::open(&unknown)
            .err()
            .unwrap()
            .message
            .contains("拡張子")
    );
    let mixed = Sample::named("invoice.JSheet", INVOICE);
    assert_eq!(mixed.model()["format"], "jsheet");
    fs::write(&mixed.file, PROPOSAL).unwrap();
    assert_eq!(mixed.request("GET", "/api/document", None).status, 422);
}

#[test]
fn editing_a_package_keeps_the_container_assets_and_original_block_id() {
    let original = include_bytes!("../../../../tests/fixtures/package/image.jmd");
    let sample = Sample::new(original);
    let before = sample.model();
    assert_eq!(sample.save(&before, json!([])).status, 200);
    assert_eq!(fs::read(&sample.file).unwrap(), original);
    let reply = sample.save(&before, json!([heading(&before, "新版の色見本")]));
    assert_eq!(
        reply.status,
        200,
        "{}",
        String::from_utf8_lossy(&reply.body)
    );
    let after = sample.model();
    assert_eq!(before["blocks"][0]["id"], after["blocks"][0]["id"]);
    assert_ne!(before["content_hash"], after["content_hash"]);
    let new = office_core::load(&fs::read(&sample.file).unwrap()).unwrap();
    assert_eq!(
        new.package().unwrap(),
        office_core::load(original).unwrap().package().unwrap()
    );
    assert_eq!(
        after["content_hash"],
        format!(
            "sha256:{}",
            office_core::snapshot::digest(
                &office_core::save(&new, office_core::SaveMode::SingleText).unwrap()
            )
        )
    );
}

fn quantity(view: &Value, value: &str) -> Value {
    let sheet = &view["sheets"][0];
    json!({"sheet_id":sheet["id"],"target":{"kind":"table","row_id":sheet["rows"][0]["id"],
        "column_id":sheet["columns"][1]["id"]},"value":{"kind":"number","value":value}})
}
fn slide_body(view: &Value, text: &str) -> Value {
    json!({"block_id":view["slides"][0]["blocks"][0]["items"][0]["id"],"inline_path":[0],"text":text})
}

#[test]
fn sheet_and_slide_edits_repack_the_original_sidecars() {
    for (name, main) in [("invoice.jsheet", INVOICE), ("proposal.jslide", PROPOSAL)] {
        let mut doc = office_core::load(main).unwrap();
        doc.package_mut()
            .files
            .insert("meta/original".into(), b"\x00\xff".as_slice().into());
        let sample = Sample::named(name, &office_core::save(&doc, doc.save_mode()).unwrap());
        let before = sample.model();
        let edit = if name == "invoice.jsheet" {
            quantity(&before, "4")
        } else {
            slide_body(&before, "改訂案")
        };
        let reply = sample.save(&before, json!([edit]));
        assert_eq!(
            reply.status,
            200,
            "{}",
            String::from_utf8_lossy(&reply.body)
        );
        let updated = office_core::load(&fs::read(&sample.file).unwrap()).unwrap();
        assert_eq!(updated.package().unwrap(), doc.package().unwrap());
        assert_ne!(
            office_core::content_hash(&updated).unwrap(),
            office_core::content_hash(&doc).unwrap()
        );
    }
}

#[test]
fn unchanged_sheet_and_slide_keep_every_byte_including_noncanonical_json() {
    for (name, fixture, format, hash) in [
        (
            "invoice.jsheet",
            INVOICE,
            "jsheet",
            "9ab5073ec4a2ff5a7910d078f31d9952364e569937adcc943bf2d34540277bff",
        ),
        (
            "proposal.jslide",
            PROPOSAL,
            "jslide",
            "bf2d0818afe814b33129434471e21ed853b7a0e3227bec1f0b9869c3311dd21b",
        ),
    ] {
        let source = format!(
            "  {}\r\n",
            std::str::from_utf8(fixture).unwrap().replace('\n', "\r\n")
        );
        let sample = Sample::named(name, source.as_bytes());
        let view = sample.model();
        assert_eq!(view["format"], format);
        let same = if format == "jsheet" {
            quantity(&view, "3")
        } else {
            slide_body(&view, "初週は二つの現場で試します。")
        };
        for edits in [json!([]), json!([same])] {
            let reply = sample.save(&view, edits);
            assert_eq!(reply.status, 200);
            let after: Value = serde_json::from_slice(&reply.body).unwrap();
            assert_eq!(after["content_hash"], format!("sha256:{hash}"));
            assert_eq!(after["revision"], view["revision"]);
            assert_eq!(fs::read(&sample.file).unwrap(), source.as_bytes());
        }
    }
}

#[test]
fn editing_one_invoice_cell_changes_its_hash_and_preserves_the_whole_book() {
    let mut source: Value = serde_json::from_slice(INVOICE).unwrap();
    source["sheets"][1]["grid"]["plugin"] = json!({"origin":[3,7]});
    let sample = Sample::named("invoice.jsheet", &serde_json::to_vec(&source).unwrap());
    let view = sample.model();
    let key = view["sheets"][0]["columns"][1]["id"].as_str().unwrap();
    let qty = &view["sheets"][0]["rows"][0]["cells"][key];
    assert_eq!(qty, &json!({"kind":"number","value":"3"}));
    assert_eq!(view["sheets"][0]["columns"][4]["editable"], false);
    assert_eq!(
        view["sheets"][1]["cells"][1]["value"]["value"],
        "= SUM(明細.金額)"
    );
    let reply = sample.save(&view, json!([quantity(&view, "4")]));
    assert_eq!(reply.status, 200);
    let after = sample.model();
    assert_ne!(after["content_hash"], view["content_hash"]);
    assert_eq!(after["sheets"][0]["rows"][0]["cells"][key]["value"], "4");
    source["sheets"][0]["rows"][0]["cells"][key] = json!(4);
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(&sample.file).unwrap()).unwrap(),
        source
    );
}

#[test]
fn slide_with_explicit_empty_notes_keeps_original_bytes_until_a_paragraph_changes() {
    let mut deck: Value = serde_json::from_slice(PROPOSAL).unwrap();
    deck["slides"][0]["notes_blocks"] = json!([]);
    let bytes = serde_json::to_vec(&deck).unwrap();
    let sample = Sample::named("empty-notes.jslide", &bytes);
    let view = sample.model();
    for edits in [
        json!([]),
        json!([slide_body(&view, "初週は二つの現場で試します。")]),
    ] {
        let reply = sample.save(&view, edits);
        assert_eq!(reply.status, 200);
        assert_eq!(serde_json::from_slice::<Value>(&reply.body).unwrap(), view);
        assert_eq!(fs::read(&sample.file).unwrap(), bytes);
    }
    let op = slide_body(&view, "改訂した段落");
    let reply = sample.save(&view, json!([op]));
    assert_eq!(
        reply.status,
        200,
        "{}",
        String::from_utf8_lossy(&reply.body)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&reply.body).unwrap(),
        sample.model()
    );
    deck["slides"][0]
        .as_object_mut()
        .unwrap()
        .remove("notes_blocks");
    deck["slides"][0]["blocks"][0]["items"][0]["content"][0]["text"] = op["text"].clone();
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(&sample.file).unwrap()).unwrap(),
        deck
    );
}

#[test]
fn empty_paragraph_attrs_allow_a_web_edit_and_preserve_opaque_empty_objects() {
    let mut deck: Value = serde_json::from_slice(PROPOSAL).unwrap();
    let paragraph = &mut deck["slides"][0]["blocks"][0]["items"][0];
    paragraph["attrs"] = json!({});
    paragraph["x-acme:data"] = json!({"attrs": {}});
    let note = deck["slides"][0]["notes_blocks"][0].clone();
    deck["slides"][0]["notes_blocks"][0] = json!({
        "type": "quote", "id": "01J9Z3K7Q8M2N4P6R8T0V2X4Z9", "children": [note]
    });
    deck["slides"][0]["notes_blocks"][0]["children"][0]["attrs"] = json!({});
    let bytes = serde_json::to_vec(&deck).unwrap();
    let sample = Sample::named("empty-attrs.jslide", &bytes);
    let view = sample.model();
    for edits in [
        json!([]),
        json!([slide_body(&view, "初週は二つの現場で試します。")]),
    ] {
        assert_eq!(sample.save(&view, edits).status, 200);
        assert_eq!(fs::read(&sample.file).unwrap(), bytes);
    }

    let op = slide_body(&view, "改訂した段落");
    let reply = sample.save(&view, json!([op]));
    assert_eq!(
        reply.status,
        200,
        "{}",
        String::from_utf8_lossy(&reply.body)
    );
    let paragraph = &mut deck["slides"][0]["blocks"][0]["items"][0];
    paragraph.as_object_mut().unwrap().remove("attrs");
    paragraph["content"][0]["text"] = op["text"].clone();
    deck["slides"][0]["notes_blocks"][0]["children"][0]
        .as_object_mut()
        .unwrap()
        .remove("attrs");
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(&sample.file).unwrap()).unwrap(),
        deck
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&reply.body).unwrap(),
        sample.model()
    );
}

#[test]
fn empty_attrs_allow_a_web_edit_and_reopen_for_each_standard_block() {
    for kind in [
        "heading",
        "paragraph",
        "list",
        "list_item",
        "quote",
        "table",
        "table_row",
        "table_cell",
        "image",
        "code",
        "divider",
        "callout",
        "embed",
        "footnote",
    ] {
        let mut deck: Value = serde_json::from_slice(PROPOSAL).unwrap();
        let mut block = json!({
            "id": "01J9Z3K7Q8M2N4P6R8T0V2X4Z9", "type": kind, "attrs": {},
            "x-acme:data": {"attrs": {}, "value": [null, 2]}
        });
        let text_block = matches!(kind, "heading" | "paragraph" | "table_cell");
        if text_block {
            block["content"] = json!([{"t": "text", "text": "元の文"}]);
        }
        deck["slides"][0]["notes_blocks"] = json!([{
            "id": "01J9Z3K7Q8M2N4P6R8T0V2X4Z8", "type": "quote", "children": [block]
        }]);
        let sample = Sample::named("blocks.jslide", &serde_json::to_vec(&deck).unwrap());
        let before = sample.model();
        let child = &mut deck["slides"][0]["notes_blocks"][0]["children"][0];
        if kind != "embed" {
            child.as_object_mut().unwrap().remove("attrs");
        }
        let edit = if text_block {
            child["content"][0]["text"] = json!("改訂");
            json!({"block_id": child["id"], "inline_path": [0], "text": "改訂"})
        } else {
            deck["slides"][0]["blocks"][0]["items"][0]["content"][0]["text"] = json!("改訂");
            slide_body(&before, "改訂")
        };
        let reply = sample.save(&before, json!([edit]));
        assert_eq!(
            reply.status,
            200,
            "{kind}: {}",
            String::from_utf8_lossy(&reply.body)
        );
        let after = sample.model();
        assert_ne!(after["content_hash"], before["content_hash"], "{kind}");
        assert_eq!(
            serde_json::from_slice::<Value>(&reply.body).unwrap(),
            after,
            "{kind}"
        );
        assert_eq!(
            serde_json::from_slice::<Value>(&fs::read(&sample.file).unwrap()).unwrap(),
            deck,
            "{kind}"
        );
    }
}

#[test]
fn empty_attrs_inside_opaque_blocks_survive_an_adjacent_web_edit() {
    let mut deck: Value = serde_json::from_slice(PROPOSAL).unwrap();
    let notes: Vec<_> = ["plugin.acme", "x-acme", "chart", "columns", "embed"]
        .iter()
        .map(|kind| {
            json!({
                "id": Id::generate().unwrap(), "type": kind, "attrs": {},
                "children": [{"type": "quote", "attrs": {}, "content": []}]
            })
        })
        .collect();
    deck["slides"][0]["notes_blocks"] = json!(notes);
    let sample = Sample::named("opaque.jslide", &serde_json::to_vec(&deck).unwrap());
    let before = sample.model();
    let reply = sample.save(&before, json!([slide_body(&before, "改訂")]));
    assert_eq!(reply.status, 200);
    deck["slides"][0]["blocks"][0]["items"][0]["content"][0]["text"] = json!("改訂");
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(&sample.file).unwrap()).unwrap(),
        deck
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&reply.body).unwrap(),
        sample.model()
    );
}

#[test]
fn empty_arrays_do_not_mask_loss_of_other_source_data() {
    let mut sheet: Value = serde_json::from_slice(INVOICE).unwrap();
    sheet["sheets"][1]["borders"] = json!([]);
    let computed = sheet["sheets"][0]["columns"][4]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    sheet["sheets"][0]["rows"][0]["cells"][computed] = json!(999);
    let bytes = serde_json::to_vec(&sheet).unwrap();
    let sample = Sample::named("test.jsheet", &bytes);
    let view = sample.model();
    let reply = sample.save(&view, json!([quantity(&view, "4")]));
    assert_eq!(reply.status, 422);
    assert!(
        serde_json::from_slice::<Value>(&reply.body).unwrap()["error"]
            .as_str()
            .unwrap()
            .contains("数式列の保存値")
    );
    assert_eq!(fs::read(&sample.file).unwrap(), bytes);
}

#[test]
fn editing_one_proposal_block_changes_its_hash_and_preserves_the_whole_deck() {
    let mut source: Value = serde_json::from_slice(PROPOSAL).unwrap();
    source["slides"][0]["blocks"][0]["items"]
        .as_array_mut()
        .unwrap()
        .push(json!({"type":"vendor","id":"01J9Z3K7Q8M2N4P6R8T0V2X491","data":[1,null]}));
    let sample = Sample::named("proposal.jslide", &serde_json::to_vec(&source).unwrap());
    let view = sample.model();
    let op = slide_body(&view, "初週は三つの現場で試します。");
    let reply = sample.save(&view, json!([op]));
    assert_eq!(reply.status, 200);
    let after = sample.model();
    assert_ne!(after["content_hash"], view["content_hash"]);
    source["slides"][0]["blocks"][0]["items"][0]["content"][0]["text"] = op["text"].clone();
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(&sample.file).unwrap()).unwrap(),
        source
    );
}

#[test]
fn external_changes_and_cross_format_edits_never_replace_sheet_or_slide_files() {
    let invoice = Sample::named("invoice.jsheet", INVOICE);
    let proposal = Sample::named("proposal.jslide", PROPOSAL);
    let sheet = invoice.model();
    let slides = proposal.model();
    let cell = quantity(&sheet, "4");
    let block = slide_body(&slides, "変更");
    for (s, m, valid, wrong, fixture) in [
        (&invoice, sheet, &cell, &block, INVOICE),
        (&proposal, slides, &block, &cell, PROPOSAL),
    ] {
        assert_eq!(s.save(&m, json!([valid, wrong])).status, 422);
        let with_path = json!({"base_revision":m["revision"],"edits":[valid],"path":"other"});
        assert_eq!(
            s.request("POST", "/api/document", Some(&with_path)).status,
            400
        );
        assert_eq!(fs::read(&s.file).unwrap(), fixture);
        let external = [fixture, b" "].concat();
        fs::write(&s.file, &external).unwrap();
        assert_eq!(s.save(&m, json!([valid])).status, 409);
        assert_eq!(fs::read(&s.file).unwrap(), external);
    }
}
