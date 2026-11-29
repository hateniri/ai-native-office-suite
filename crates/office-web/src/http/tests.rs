use super::*;
use office_core::Id;
use serde_json::{Value, json};
use std::{fs, path::PathBuf};

const REPORT: &[u8] = include_bytes!("../../../../tests/fixtures/weekly-report.jmd");
const GOLDEN: &str = "sha256:18cc841c4919b9bb64fb889d8a5499496e302f9f4ca4bc393155b9d32d1ab110";

struct Sample {
    directory: PathBuf,
    file: PathBuf,
    editor: Editor,
}
impl Sample {
    fn new(bytes: &[u8]) -> Self {
        let directory =
            std::env::temp_dir().join(format!("office-web-test-{}", Id::generate().unwrap()));
        fs::create_dir(&directory).unwrap();
        let file = directory.join("weekly-report.jmd");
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
fn serves_the_bundled_ui_and_document_model() {
    let sample = Sample::new(REPORT);
    for (path, expected) in [
        ("/", "文書エディター"),
        ("/app.js", "/api/document"),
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
fn only_single_text_jmd_can_be_opened_for_editing() {
    let sample = Sample::new(REPORT);
    for bytes in [
        include_bytes!("../../../../tests/fixtures/invoice.jsheet").as_slice(),
        include_bytes!("../../../../tests/fixtures/proposal.jslide").as_slice(),
        b"PK\x03\x04",
    ] {
        fs::write(&sample.file, bytes).unwrap();
        assert!(Editor::open(&sample.file).is_err());
        assert_eq!(fs::read(&sample.file).unwrap(), bytes);
    }
}
