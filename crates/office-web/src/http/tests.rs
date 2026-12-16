use super::*;
use office_core::{Id, load};
use serde_json::{Value, json};
use std::{fs, path::PathBuf};

const REPORT: &[u8] = include_bytes!("../../../../tests/fixtures/weekly-report.jmd");
const INVOICE: &[u8] = include_bytes!("../../../../tests/fixtures/invoice.jsheet");
const PROPOSAL: &[u8] = include_bytes!("../../../../tests/fixtures/proposal.jslide");
const GOLDEN: &str = "sha256:c7a21cc7a9bec37de6639f963d4a074768a692630d7034c83ff8bb9467f2d435";

const LOCAL: Access = Access {
    port: 3000,
    origin: None,
};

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
        handle(&mut request.as_bytes(), Site::File(&self.editor), &LOCAL)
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
// A GET has no submitted edits. Compare the complete view after checking
// the operation-specific inverse groups on the save response separately.
fn saved_view(reply: &Reply, inputs: usize, changed: bool) -> Value {
    let mut view: Value = serde_json::from_slice(&reply.body).unwrap();
    let groups = view["inverse"].as_array().unwrap();
    assert_eq!(groups.len(), inputs);
    assert!(
        groups
            .iter()
            .all(|group| group.as_array().unwrap().is_empty() != changed)
    );
    view["inverse"] = json!([]);
    view
}
fn heading(model: &Value, text: &str) -> Value {
    json!({"block_id":model["blocks"][0]["id"], "inline_path":[0], "text":text})
}

#[test]
fn font_endpoint_only_serves_the_four_exact_bundled_names() {
    let sample = Sample::new(REPORT);
    for name in [
        "NotoSansCJKjp-Regular.otf",
        "NotoSansCJKjp-Bold.otf",
        "NotoSerifCJKjp-Regular.otf",
        "NotoSerifCJKjp-Bold.otf",
    ] {
        let reply = sample.request("GET", &format!("/fonts/{name}"), None);
        assert_eq!(reply.status, 200, "{name}");
        assert_eq!(reply.media, "font/otf");
        assert!(reply.body.starts_with(b"OTTO"));
    }
    // Use raw request targets so a client cannot normalize the parent segment
    // before the server's file-name check sees it.
    for target in [
        "/fonts/",
        "/fonts/unknown.otf",
        "/fonts/NotoSansJP-Regular.otf",
        "/fonts/../example.otf",
        "/fonts/../fonts/NotoSansCJKjp-Regular.otf",
        "/fonts/sub/../NotoSansCJKjp-Regular.otf",
        "/fonts/%2e%2e/example.otf",
        "/fonts/NotoSansCJKjp-Regular.otf?variant=unknown",
    ] {
        let reply = sample.request("GET", target, None);
        assert_eq!(reply.status, 404, "{target}");
    }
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
        ("/sheets.js", "SheetGrid"),
        ("/grid.js", "parseInput"),
        ("/slides.js", "SlidePresenter"),
        ("/signing.js", "SigningPanel"),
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
fn slide_layouts_are_resolved_for_display_without_writing_defaults_to_the_file() {
    let mut source: Value =
        serde_json::from_slice(include_bytes!("../../samples/proposal.jslide")).unwrap();
    source["size"] = json!({"width":1440,"height":1080});
    let custom = json!({"name":"title","placeholders":[{"role":"body","box":{"x":10,"y":25,"w":250,"h":90}}]});
    for layouts in [None, Some(json!([])), Some(json!([custom]))] {
        source.as_object_mut().unwrap().remove("layouts");
        if let Some(value) = &layouts {
            source["layouts"] = value.clone();
        }
        let bytes = serde_json::to_vec_pretty(&source).unwrap();
        let sample = Sample::named("layouts.jslide", &bytes);
        let view = sample.model();
        assert_eq!(view["size"], source["size"]);
        assert_eq!(
            view["layout_reference"],
            json!({"width":1920,"height":1080})
        );
        let resolved = view["layouts"].as_array().unwrap();
        assert_eq!(resolved.len(), 6);
        let named = |name: &str| resolved.iter().find(|l| l["name"] == name).unwrap();
        assert_eq!(named("blank")["placeholders"], json!([]));
        assert_eq!(
            named("two-column")["placeholders"][2]["box"],
            json!({"x":984,"y":248,"w":840,"h":768})
        );
        if layouts.as_ref().is_some_and(|v| v == &json!([custom])) {
            assert_eq!(named("title"), &custom);
        } else {
            assert_eq!(
                named("title")["placeholders"][0]["box"],
                json!({"x":160,"y":300,"w":1600,"h":260})
            );
        }
        assert_eq!(sample.save(&view, json!([])).status, 200);
        assert_eq!(fs::read(&sample.file).unwrap(), bytes);
    }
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
        let count = edits.as_array().unwrap().len();
        let reply = sample.save(&view, edits);
        assert_eq!(reply.status, 200);
        assert_eq!(saved_view(&reply, count, false), view);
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
    assert_eq!(saved_view(&reply, 1, true), sample.model());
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
    assert_eq!(saved_view(&reply, 1, true), sample.model());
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
        assert_eq!(saved_view(&reply, 1, true), after, "{kind}");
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
    assert_eq!(saved_view(&reply, 1, true), sample.model());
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

fn cell(view: &Value, row: usize, column: usize, value: Value) -> Value {
    let sheet = &view["sheets"][0];
    json!({"sheet_id":sheet["id"],"target":{"kind":"table","row_id":sheet["rows"][row]["id"],
        "column_id":sheet["columns"][column]["id"]},"value":value})
}
fn layout(view: &Value, reference: &str, value: Value) -> Value {
    json!({"sheet_id":view["sheets"][1]["id"],"target":{"kind":"layout","reference":reference},"value":value})
}
fn shown<'a>(view: &'a Value, reference: &str) -> &'a Value {
    let cells = view["sheets"][1]["cells"].as_array().unwrap();
    &cells.iter().find(|c| c["ref"] == reference).unwrap()["display"]
}
fn estimate() -> Sample {
    let file = std::env::temp_dir().join(format!("{}.jsheet", Id::generate().unwrap()));
    crate::create_sample(&file).unwrap();
    let bytes = fs::read(&file).unwrap();
    fs::remove_file(file).unwrap();
    Sample::named("見積書.jsheet", &bytes)
}
fn evaluate(sample: &Sample, view: &Value, edits: Value) -> Value {
    let reply = sample.request(
        "POST",
        "/api/evaluate",
        Some(&json!({"base_revision":view["revision"],"edits":edits})),
    );
    let body = String::from_utf8_lossy(&reply.body);
    assert_eq!(reply.status, 200, "{body}");
    serde_json::from_str(&body).unwrap()
}

#[test]
fn the_sample_estimate_has_its_own_id_and_every_formula_is_calculated() {
    let sample = estimate();
    let view = sample.model();
    let amounts: Vec<_> = view["sheets"][0]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            let column = view["sheets"][0]["columns"][5]["id"].as_str().unwrap();
            assert_eq!(row["cells"][column], json!({"kind":"empty"}));
            row["display"][column]["text"].as_str().unwrap().to_owned()
        })
        .collect();
    assert_eq!(
        amounts,
        [
            "¥70,000",
            "¥360,000",
            "¥48,000",
            "¥38,400",
            "¥10,800",
            "¥5,280",
            "¥36,800",
            "¥5,600"
        ]
    );
    for (reference, text) in [
        ("E4", "2026年12月14日"),
        ("E5", "2027年1月31日"),
        ("B10", "¥564,000"),
        ("C10", "¥56,400"),
        ("B11", "¥5,280"),
        ("C11", "¥422"),
        ("B12", "¥5,600"),
        ("B13", "¥574,880"),
        ("C13", "¥56,822"),
        ("B14", "¥631,702"),
        ("B7", "¥631,702"),
    ] {
        assert_eq!(shown(&view, reference)["text"], text, "{reference}");
    }
    let names: Vec<_> = view["figures"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["小計", "消費税額", "見積合計"]);
    let bytes = fs::read(&sample.file).unwrap();
    assert_eq!(
        crate::create_sample(&sample.file).unwrap_err().status,
        500,
        "an existing file is kept"
    );
    assert_eq!(fs::read(&sample.file).unwrap(), bytes);
    let other = estimate();
    let id = |s: &Sample| {
        serde_json::from_slice::<Value>(&fs::read(&s.file).unwrap()).unwrap()["id"].clone()
    };
    assert_ne!(id(&sample), id(&other));
}

#[test]
fn pending_edits_are_calculated_without_writing_then_saved_with_the_same_results() {
    let sample = estimate();
    let before = sample.model();
    let bytes = fs::read(&sample.file).unwrap();
    let edits = json!([
        cell(&before, 1, 1, json!({"kind":"number","value":"4"})),
        cell(&before, 2, 3, json!({"kind":"number","value":"50000"})),
        layout(
            &before,
            "B17",
            json!({"kind":"text","value":"= 見積合計 - 1702"})
        ),
    ]);
    let live = evaluate(&sample, &before, edits.clone());
    assert_eq!(shown(&live, "B14")["text"], "¥765,902");
    assert_eq!(
        shown(&live, "B17"),
        &json!({"kind":"number","text":"764200"})
    );
    assert_eq!(fs::read(&sample.file).unwrap(), bytes);
    assert_eq!(
        evaluate(&sample, &before, json!([]))["sheets"],
        before["sheets"]
    );

    assert_eq!(sample.save(&before, edits).status, 200);
    let reopened = Editor::open(&sample.file).unwrap();
    let after = serde_json::to_value(reopened.get().unwrap()).unwrap();
    assert_eq!(after["sheets"], live["sheets"]);
    assert_eq!(after["figures"], live["figures"]);
    // Only the three edits reach the file; computed amounts are never stored.
    let mut expected: Value = serde_json::from_slice(&bytes).unwrap();
    let key = |n: usize| before["sheets"][0]["columns"][n]["id"].as_str().unwrap();
    expected["sheets"][0]["rows"][1]["cells"][key(1)] = json!(4);
    expected["sheets"][0]["rows"][2]["cells"][key(3)] = json!(50000);
    expected["sheets"][1]["cells"]
        .as_array_mut()
        .unwrap()
        .push(json!({"ref":"B17","value":"= 見積合計 - 1702"}));
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(&sample.file).unwrap()).unwrap(),
        expected
    );
}

#[test]
fn calculation_errors_carry_a_reason_and_the_cell_where_they_started() {
    let sample = estimate();
    let view = sample.model();
    let formula =
        |reference: &str, text: &str| layout(&view, reference, json!({"kind":"text","value":text}));
    let live = evaluate(
        &sample,
        &view,
        json!([
            formula("F1", "= 1 / 0"),
            formula("F2", "= F1 + 1"),
            formula("F3", "= F4"),
            formula("F4", "= F3"),
            formula("F5", "= SUM(明細.存在しない列)"),
            formula("F6", "= XIRR(1)"),
            formula("F7", "= 1 +"),
            formula("F8", "= A1 * 2"),
            formula("F9", "= 1 / 3"),
        ]),
    );
    for (reference, text, detail) in [
        ("F1", "0で割っています", "見積書 F1"),
        ("F2", "0で割っています", "見積書 F1"),
        ("F3", "循環参照", "循環"),
        ("F5", "参照先なし", "存在しない列"),
        ("F6", "対応外の式", "関数 XIRR には対応していません"),
        ("F7", "式の誤り", "見積書 F7"),
        ("F8", "型が合いません", "見積書 F8"),
        ("F9", "対応外の式", "循環小数"),
    ] {
        let cell = shown(&live, reference);
        assert_eq!(cell["kind"], "error", "{reference}");
        assert_eq!(cell["text"], text, "{reference}");
        let reason = cell["detail"].as_str().unwrap();
        assert!(reason.contains(detail), "{reference}: {reason}");
    }
    assert!(!live.to_string().contains("未評価"));

    // An error reaches the totals with the address where it started.
    let broken = evaluate(&sample, &view, json!([formula("B13", "= 1 / 0")]));
    assert_eq!(shown(&broken, "B14")["kind"], "error");
    let reason = shown(&broken, "B14")["detail"].as_str().unwrap();
    assert!(reason.contains("見積書 B13"), "{reason}");
    // An empty operand is not an error, but the empty amount still says why.
    let empty = evaluate(
        &sample,
        &view,
        json!([cell(&view, 0, 1, json!({"kind":"empty"}))]),
    );
    let column = view["sheets"][0]["columns"][5]["id"].as_str().unwrap();
    let amount = &empty["sheets"][0]["rows"][0]["display"][column];
    assert_eq!(amount["kind"], "blank");
    assert!(amount["detail"].as_str().unwrap().contains("空のため"));
    assert_eq!(shown(&empty, "B14")["text"], "¥554,702");
}

#[test]
fn refused_edits_stale_files_and_other_formats_never_evaluate_or_write() {
    let sample = estimate();
    let view = sample.model();
    let bytes = fs::read(&sample.file).unwrap();
    for edit in [
        cell(&view, 0, 1, json!({"kind":"text","value":"三"})),
        cell(&view, 0, 5, json!({"kind":"number","value":"1"})),
        layout(&view, "I1", json!({"kind":"number","value":"1"})),
        layout(&view, "A31", json!({"kind":"number","value":"1"})),
    ] {
        let reply = evaluate(&sample, &view, json!([edit]));
        assert!(!reply["rejected"].as_str().unwrap().is_empty());
        assert!(reply.get("sheets").is_none());
    }
    let stale = json!({"base_revision":"0","edits":[]});
    let post = |s: &Sample, body: &Value| s.request("POST", "/api/evaluate", Some(body)).status;
    assert_eq!(post(&sample, &stale), 409);
    assert_eq!(sample.request("GET", "/api/evaluate", None).status, 405);
    assert_eq!(fs::read(&sample.file).unwrap(), bytes);
    let report = Sample::new(REPORT);
    let body = json!({"base_revision":report.model()["revision"],"edits":[]});
    // Common editing can now preview JMD; a sheet target on a JMD remains invalid.
    assert_eq!(post(&report, &body), 200);
    let misplaced =
        json!({"base_revision":report.model()["revision"],"edits":[quantity(&view,"4")]});
    let reply = report.request("POST", "/api/evaluate", Some(&misplaced));
    assert!(
        reply.status == 422
            || serde_json::from_slice::<Value>(&reply.body).unwrap()["rejected"].is_string()
    );
}

#[test]
fn rich_cells_show_their_text_and_stay_protected() {
    let mut source: Value = serde_json::from_slice(INVOICE).unwrap();
    source["sheets"][1]["cells"][0]["value"] =
        json!([{"t":"text","text":"御請求書","marks":["bold"]}]);
    source["sheets"][1]["cells"][0]["x-note"] = json!({"keep":[1]});
    let sample = Sample::named("invoice.jsheet", &serde_json::to_vec(&source).unwrap());
    let view = sample.model();
    assert_eq!(
        shown(&view, "A1"),
        &json!({"kind":"protected","text":"御請求書"})
    );
    assert_eq!(shown(&view, "A3")["text"], "378,400 円");
    assert_eq!(
        sample.save(&view, json!([quantity(&view, "4")])).status,
        200
    );
    let saved: Value = serde_json::from_slice(&fs::read(&sample.file).unwrap()).unwrap();
    assert_eq!(saved["sheets"][1], source["sheets"][1]);
    assert_eq!(shown(&sample.model(), "A3")["text"], "498,400 円");
}

struct Folder {
    directory: PathBuf,
    library: Library,
}
impl Folder {
    fn new() -> Self {
        let directory =
            std::env::temp_dir().join(format!("office-web-folder-{}", Id::generate().unwrap()));
        let library = Library::open(&directory).unwrap();
        Self { directory, library }
    }
    fn raw(&self, head: &str, access: &Access) -> Reply {
        handle(&mut head.as_bytes(), Site::Folder(&self.library), access)
    }
    fn request(&self, method: &str, path: &str, payload: Option<&Value>) -> (u16, Value) {
        let body = payload.map(Value::to_string).unwrap_or_default();
        let reply = self.raw(
            &format!(
                "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:3000\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            ),
            &LOCAL,
        );
        (
            reply.status,
            serde_json::from_slice(&reply.body).unwrap_or(Value::Null),
        )
    }
    fn ok(&self, method: &str, path: &str, payload: Option<&Value>) -> Value {
        let (status, body) = self.request(method, path, payload);
        assert_eq!(status, 200, "{method} {path}: {body}");
        body
    }
    fn entries(&self) -> Vec<Value> {
        self.ok("GET", "/api/library", None)["files"]
            .as_array()
            .unwrap()
            .clone()
    }
    /// The address of the sample belonging to one tool.
    fn sample(&self, tool: &str) -> String {
        let entry = self.entries().into_iter().find(|e| e["tool"] == tool);
        address(entry.unwrap()["name"].as_str().unwrap())
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}
fn address(name: &str) -> String {
    format!("/files/{}/api", percent_encoded(name))
}

#[test]
fn a_new_folder_offers_one_sample_for_each_of_the_four_tools() {
    let folder = Folder::new();
    let mut tools: Vec<_> = folder
        .entries()
        .iter()
        .map(|e| e["tool"].as_str().unwrap().to_owned())
        .collect();
    tools.sort();
    assert_eq!(tools, ["contract", "document", "sheet", "slides"]);
    let mut ids = Vec::new();
    for tool in tools {
        let view = folder.ok("GET", &format!("{}/document", folder.sample(&tool)), None);
        assert!(view["header"]["title"].is_string());
        let name = view["file_name"].as_str().unwrap();
        let doc = load(&fs::read(folder.directory.join(name)).unwrap());
        ids.push(doc.unwrap().id().to_string());
    }
    let other = Folder::new();
    for entry in other.entries() {
        let bytes = fs::read(other.directory.join(entry["name"].as_str().unwrap())).unwrap();
        assert!(!ids.contains(&load(&bytes).unwrap().id().to_string()));
    }
    // A removed sample stays removed, and a damaged file is listed with its reason.
    fs::remove_file(folder.directory.join("見積書サンプル.jsheet")).unwrap();
    fs::write(folder.directory.join("壊れた表.jsheet"), b"{").unwrap();
    fs::write(folder.directory.join("メモ.txt"), b"x").unwrap();
    Library::open(&folder.directory).unwrap();
    let entries = folder.entries();
    assert_eq!(entries.len(), 4);
    let damaged = entries.iter().find(|e| e["name"] == "壊れた表.jsheet");
    assert!(damaged.unwrap()["error"].is_string() && damaged.unwrap()["tool"].is_null());
}

#[test]
fn documents_are_created_and_copied_without_replacing_any_file() {
    let folder = Folder::new();
    for (tool, name) in [
        ("document", "議事録.jmd"),
        ("sheet", "議事録.jsheet"),
        ("slides", "議事録.jslide"),
        ("contract", "覚書: \"A\".jmd"),
    ] {
        let title = name.rsplit_once('.').unwrap().0;
        let request = json!({"tool":tool, "title":title});
        if tool == "contract" {
            assert_eq!(
                folder.request("POST", "/api/library", Some(&request)).0,
                422
            );
            continue;
        }
        let made = folder.ok("POST", "/api/library", Some(&request));
        assert_eq!(made["name"], name);
        let view = folder.ok("GET", &format!("{}/document", address(name)), None);
        assert_eq!(view["header"]["title"], "議事録");
        let (status, body) = folder.request("POST", "/api/library", Some(&request));
        assert_eq!(status, 409);
        assert!(body["error"].as_str().unwrap().contains(name));
    }
    let api = folder.sample("sheet");
    let source = folder.directory.join("議事録.jmd");
    let original = fs::read(&source).unwrap();
    let api_doc = address("議事録.jmd");
    let view = folder.ok("GET", &format!("{api_doc}/document"), None);
    let copy = |name: &str, revision: &Value| {
        folder.request(
            "POST",
            &format!("{api_doc}/copy"),
            Some(&json!({"name":name, "base_revision":revision, "edits":[heading(&view, "写し")]})),
        )
    };
    assert_eq!(copy("写し.jmd", &view["revision"]).1["name"], "写し.jmd");
    let copied = folder.ok("GET", &format!("{}/document", address("写し.jmd")), None);
    assert_eq!(copied["blocks"][0]["content"][0]["text"], "写し");
    assert_eq!(fs::read(&source).unwrap(), original);
    let id = |path: PathBuf| load(&fs::read(path).unwrap()).unwrap().id();
    assert_ne!(id(source.clone()), id(folder.directory.join("写し.jmd")));
    assert_eq!(copy("写し", &view["revision"]).0, 409);
    assert_eq!(copy("別の写し", &json!("0")).0, 409);
    for name in [
        "",
        "../外",
        "a/b",
        ".隠し",
        "a:b",
        "改\n行",
        &"長".repeat(61),
    ] {
        assert_eq!(copy(name, &view["revision"]).0, 422, "{name}");
    }
    assert_eq!(folder.entries().len(), 8);
    assert_ne!(api, api_doc);
}

#[test]
fn a_folder_serves_only_its_own_documents_to_the_addresses_it_was_given() {
    let folder = Folder::new();
    let outside = Sample::new(REPORT);
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside.file, folder.directory.join("外.jmd")).unwrap();
    for name in ["外.jmd", "ない.jmd", "../x.jmd", ".signing", "メモ.txt"] {
        let path = format!("{}/document", address(name));
        assert!(
            matches!(folder.request("GET", &path, None).0, 400 | 404),
            "{name}"
        );
    }
    let access = Access {
        port: 3000,
        origin: Some("https://office.example:8443".into()),
    };
    let status = |host: &str, origin: &str| {
        let origin = match origin {
            "" => String::new(),
            o => format!("Origin: {o}\r\n"),
        };
        folder
            .raw(
                &format!("GET /api/library HTTP/1.1\r\nHost: {host}\r\n{origin}\r\n"),
                &access,
            )
            .status
    };
    assert_eq!(status("office.example:8443", ""), 200);
    assert_eq!(
        status("office.example:8443", "https://office.example:8443"),
        200
    );
    assert_eq!(status("127.0.0.1:3000", "http://127.0.0.1:3000"), 200);
    for (host, origin) in [
        ("office.example:8443", "http://office.example:8443"),
        ("office.example:8443", "https://other.example"),
        ("office.example", ""),
        ("other.example:8443", ""),
        ("127.0.0.1:3000", "https://office.example:8443"),
    ] {
        assert_eq!(status(host, origin), 403, "{host} {origin}");
    }
}

#[test]
fn contract_signing_follows_the_order_and_ends_when_the_text_changes() {
    let folder = Folder::new();
    let api = folder.sample("contract");
    let signing = format!("{api}/signing");
    let act = |action: Value| folder.request("POST", &signing, Some(&action));
    let state = folder.ok("GET", &signing, None);
    assert_eq!(
        state["parties"],
        json!([{"label":"甲（委託者）","name":"緑川 葉子"},{"label":"乙（受託者）","name":"青葉 実"}])
    );
    assert_eq!(state["started"], false);
    let hash = &state["content_hash"];
    let sign =
        |position: usize| act(json!({"action":"sign","content_hash":hash,"position":position}));
    assert_eq!(sign(0).0, 409);
    let start =
        |signers: Value| act(json!({"action":"start","content_hash":hash,"signers":signers}));
    for wrong in [
        json!([]),
        json!([{"party":0,"name":"緑川"}]),
        json!([{"party":0,"name":"緑川"},{"party":0,"name":"青葉"}]),
        json!([{"party":0,"name":"緑川"},{"party":1,"name":" "}]),
    ] {
        assert_eq!(start(wrong.clone()).0, 422, "{wrong}");
    }
    let view = folder.ok("GET", &format!("{api}/document"), None);
    let file = folder.directory.join(view["file_name"].as_str().unwrap());
    let before = fs::read(&file).unwrap();
    // The second party signs first.
    let order = json!([{"party":1,"name":"青葉 実"},{"party":0,"name":"緑川 葉子"}]);
    assert_eq!(start(order.clone()).0, 200);
    assert_eq!(start(order).0, 409);
    assert_eq!(sign(1).0, 409);
    let first = sign(0).1;
    assert!(first["signers"][0]["signed_at"].is_string());
    assert!(first["signers"][1]["signed_at"].is_null());
    assert_eq!(sign(0).0, 409);
    assert_eq!(sign(1).0, 200);
    assert_eq!(
        fs::read(&file).unwrap(),
        before,
        "signing never writes the contract"
    );

    let edit = json!({"base_revision":view["revision"], "edits":[heading(&view, "変更後の前文")]});
    folder.ok("POST", &format!("{api}/document"), Some(&edit));
    let changed = folder.ok("GET", &signing, None);
    assert_eq!(
        (&changed["started"], &changed["stale"]),
        (&json!(true), &json!(true))
    );
    let record = folder
        .directory
        .join(".signing")
        .join(format!("{}.json", view["file_name"].as_str().unwrap()));
    let before_reset = fs::read(&record).unwrap();
    assert_eq!(act(json!({"action":"reset", "content_hash":hash})).0, 409);
    assert_eq!(fs::read(&record).unwrap(), before_reset);
    assert_eq!(act(json!({"action":"reset"})).0, 200);
    assert_eq!(folder.ok("GET", &signing, None)["started"], false);
    // A document without the signature table has no parties to start with.
    let plain = format!("{}/signing", folder.sample("document"));
    assert_eq!(folder.ok("GET", &plain, None)["parties"], json!([]));
}

#[test]
fn pdf_export_names_the_missing_program_and_downloads_keep_japanese_names() {
    let sample = Sample::new(REPORT);
    let reply = sample.request("GET", "/api/pdf", None);
    assert_eq!(reply.status, 503);
    assert!(String::from_utf8_lossy(&reply.body).contains("office-pdf"));
    let reply = Reply {
        status: 200,
        media: "application/pdf",
        body: Cow::Borrowed(b"%PDF"),
        download: Some("契約 書.pdf".into()),
    };
    let mut wire = Vec::new();
    reply.write_to(&mut wire).unwrap();
    let wire = String::from_utf8(wire).unwrap();
    let (head, body) = wire.split_once("\r\n\r\n").unwrap();
    assert!(head.contains(
        "\r\nContent-Disposition: attachment; filename*=UTF-8''%E5%A5%91%E7%B4%84%20%E6%9B%B8.pdf"
    ));
    assert_eq!(body, "%PDF");
}

#[test]
fn range_paste_preview_save_and_inverse_remain_atomic_across_revisions() {
    let source = include_bytes!("../../samples/estimate.jsheet");
    let sample = Sample::named("見積.jsheet", source);
    let before = sample.model();
    let sheet = &before["sheets"][1]["id"];
    let target = |at: &str| json!({"kind":"layout","reference":at});
    let edits = json!([{"sheet_id":sheet,"operation":{"kind":"paste","cells":[
        {"target":target("E25"),"value":{"kind":"number","value":"9007199254740993"}},
        {"target":target("F25"),"value":{"kind":"text","value":"= E25 >= 1"}},
        {"target":target("E26"),"value":{"kind":"text","value":"そのまま"}},
        {"target":target("F26"),"value":{"kind":"bool","value":true}}
    ]}}]);
    let preview = sample.request(
        "POST",
        "/api/evaluate",
        Some(&json!({"base_revision":before["revision"],"edits":edits})),
    );
    assert_eq!(preview.status, 200);
    assert_eq!(fs::read(&sample.file).unwrap(), source);
    let preview: Value = serde_json::from_slice(&preview.body).unwrap();
    let saved = sample.save(&before, edits.clone());
    assert_eq!(saved.status, 200);
    let saved: Value = serde_json::from_slice(&saved.body).unwrap();
    assert_eq!(saved["inverse"], preview["inverse"]);
    assert_eq!(sample.save(&before, edits).status, 409);
    let changed: Value = serde_json::from_slice(&fs::read(&sample.file).unwrap()).unwrap();
    let cells = changed["sheets"][1]["cells"].as_array().unwrap();
    assert!(
        cells
            .iter()
            .any(|c| c["ref"] == "E25" && c["value"].as_u64() == Some(9_007_199_254_740_993))
    );
    assert!(
        cells
            .iter()
            .any(|c| c["ref"] == "F25" && c["value"] == "= E25 >= 1")
    );
    assert_eq!(sample.save(&saved, saved["inverse"][0].clone()).status, 200);
    assert_eq!(fs::read(&sample.file).unwrap(), source);
}

#[test]
fn refusal_contains_referrer_details_and_discards_earlier_edits_in_the_request() {
    let source = include_bytes!("../../samples/estimate.jsheet");
    let sample = Sample::named("見積.jsheet", source);
    let before = sample.model();
    let sheet = &before["sheets"][1]["id"];
    let edits = json!([{"sheet_id":sheet,"target":{"kind":"layout","reference":"E25"},"value":{"kind":"text","value":"下書き"}},
        {"sheet_id":sheet,"operation":{"kind":"layout_splice","change":{"axis":"row","index":13,"count":1,"insert":false}}}]);
    let request = json!({"base_revision":before["revision"],"edits":edits});
    for (url, status) in [("/api/evaluate", 200), ("/api/document", 422)] {
        let reply = sample.request("POST", url, Some(&request));
        assert_eq!(reply.status, status);
        let body: Value = serde_json::from_slice(&reply.body).unwrap();
        assert_eq!(body["code"], "reference_would_break");
        assert!(
            body["referrers"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["named_range"] == "小計" && r["text"] == "小計")
        );
        assert_eq!(fs::read(&sample.file).unwrap(), source);
    }
}

#[test]
fn paste_rejects_computed_cells_and_preserves_the_whole_range() {
    let src = include_bytes!("../../samples/estimate.jsheet");
    let sample = Sample::named("見積.jsheet", src);
    let before = sample.model();
    let t = &before["sheets"][0];
    let patch = |c: usize| {
        json!({"target":{"kind":"table","row_id":t["rows"][0]["id"],"column_id":t["columns"][c]["id"]},
        "value":{"kind":"number","value":"123"}})
    };
    let edits =
        json!([{"sheet_id":t["id"],"operation":{"kind":"paste","cells":[patch(1),patch(5)]}}]);
    assert_eq!(sample.save(&before, edits).status, 422);
    assert_eq!(fs::read(&sample.file).unwrap(), src);
}

#[test]
fn named_library_moves_preserve_bytes_titles_and_signing_records() {
    let f = Folder::new();
    let entry = f
        .entries()
        .into_iter()
        .find(|e| e["tool"] == "contract")
        .unwrap();
    let name = entry["name"].as_str().unwrap();
    let original = fs::read(f.directory.join(name)).unwrap();
    let records = f.directory.join(".signing");
    fs::create_dir_all(&records).unwrap();
    fs::write(
        records.join(format!("{name}.json")),
        b"original signing record",
    )
    .unwrap();
    let body = json!({"name":name,"new_name":"承認用"});
    let newname = f.ok("PATCH", "/api/library", Some(&body))["name"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        f.entries()
            .iter()
            .any(|e| e["name"] == newname && e["title"] == entry["title"])
    );
    assert!(!records.join(format!("{name}.json")).exists());
    let stale = f.request(
        "POST",
        &(address(name) + "/api/document"),
        Some(&json!({"base_revision":"old","edits":[]})),
    );
    assert_eq!(stale.0, 404);
    assert!(
        stale.1["error"]
            .as_str()
            .unwrap()
            .contains("入口から開き直して")
    );
    let trash = f.ok("DELETE", "/api/library", Some(&json!({"name":newname})))["name"]
        .as_str()
        .unwrap()
        .to_owned();
    let path = format!("/api/library/trash/{}", super::percent_encoded(&trash));
    let list = f.ok("GET", "/api/library", None);
    assert_eq!(list["trash"][0]["original"], newname);
    assert!(
        list["files"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["name"] != newname)
    );
    assert_eq!(
        fs::read(
            f.directory
                .join(".trash/.signing")
                .join(format!("{trash}.json"))
        )
        .unwrap(),
        b"original signing record"
    );
    fs::write(f.directory.join(&newname), b"occupied").unwrap();
    assert_eq!(f.request("POST", &path, None).0, 409);
    fs::remove_file(f.directory.join(&newname)).unwrap();
    f.ok("POST", &path, None);
    assert_eq!(fs::read(f.directory.join(&newname)).unwrap(), original);
    assert_eq!(
        fs::read(records.join(format!("{newname}.json"))).unwrap(),
        b"original signing record"
    );
    assert!(
        f.ok("GET", "/api/library", None)["trash"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}
#[test]
fn invalid_names_and_occupied_destinations_leave_both_sources_in_place() {
    let f = Folder::new();
    let name = "業務委託契約書サンプル.jmd";
    let raw = fs::read(f.directory.join(name)).unwrap();
    let patch = |stem: &str| {
        f.request(
            "PATCH",
            "/api/library",
            Some(&json!({"name":name,"new_name":stem})),
        )
        .0
    };
    assert_eq!(patch("週次報告サンプル"), 409);
    for bad in ["..", "../外部", "下/文書", r"下\文書"] {
        assert_eq!(patch(bad), 400);
        assert_eq!(
            f.request("DELETE", "/api/library", Some(&json!({"name":bad})))
                .0,
            400
        );
        assert_eq!(
            f.request(
                "POST",
                &format!("/api/library/trash/{}", super::percent_encoded(bad)),
                None
            )
            .0,
            400
        );
    }
    let side = f.directory.join(".signing");
    fs::create_dir_all(&side).unwrap();
    fs::write(side.join("新名称.jmd.json"), "先約".as_bytes()).unwrap();
    assert_eq!(patch("新名称"), 409);
    assert_eq!(fs::read(f.directory.join(name)).unwrap(), raw);
    assert!(!f.directory.join("新名称.jmd").exists());
}
#[test]
fn web_returns_an_inverse_group_for_every_edit_even_when_it_does_nothing() {
    let file = Sample::new(REPORT);
    let base = file.model();
    let title = base["header"]["title"].clone();
    let posted = json!([{"op":"set_title","title":title},{"op":"set_title","title":"改訂"}]);
    let preview = file.request(
        "POST",
        "/api/evaluate",
        Some(&json!({"base_revision":base["revision"],"edits":posted})),
    );
    assert_eq!(preview.status, 200);
    let preview: Value = serde_json::from_slice(&preview.body).unwrap();
    let saved = file.save(&base, posted);
    assert_eq!(saved.status, 200);
    let saved: Value = serde_json::from_slice(&saved.body).unwrap();
    assert_eq!(saved["inverse"], preview["inverse"]);
    assert_eq!(saved["inverse"][0], json!([]));
    assert_eq!(saved["inverse"].as_array().unwrap().len(), 2);
    assert_eq!(file.save(&saved, saved["inverse"][1].clone()).status, 200);
    assert_eq!(fs::read(file.file.clone()).unwrap(), REPORT);
}

#[test]
fn a_stale_restore_with_an_invalid_width_returns_422_on_preview_and_save() {
    let file = Sample::named("width.jsheet", INVOICE);
    let view = file.model();
    let edit = json!({"sheet_id":view["sheets"][0]["id"],"operation":{
        "kind":"restore_width","column":1,"width_px":"123.75","seal":"old-process"
    }});
    for endpoint in ["/api/evaluate", "/api/document"] {
        let response = file.request(
            "POST",
            endpoint,
            Some(&json!({"base_revision":view["revision"],"edits":[edit]})),
        );
        assert_eq!(response.status, 422);
        let body: Value = serde_json::from_slice(&response.body).unwrap();
        assert!(body["error"].as_str().unwrap().contains("元に戻せません"));
        assert_eq!(fs::read(&file.file).unwrap(), INVOICE);
    }
}
