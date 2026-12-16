use office_desktop::Workspace;
use office_web::{DESKTOP_ORIGIN, DESKTOP_WEB_ORIGIN, Request};
use serde_json::{Value, json};
use std::{fs, path::Path};

const REPORT: &[u8] = include_bytes!("../../../tests/fixtures/weekly-report.jmd");
const SHEET: &[u8] = include_bytes!("../../../tests/fixtures/invoice.jsheet");
const SLIDES: &[u8] = include_bytes!("../../../tests/fixtures/proposal.jslide");
const PACKAGE: &[u8] = include_bytes!("../../../tests/fixtures/package/image.jmd");

struct Room {
    workspace: Workspace,
    page: String,
}
impl Room {
    fn new(dir: &Path) -> Self {
        Self {
            workspace: Workspace::restore(dir, &dir.join("config")).unwrap(),
            page: String::new(),
        }
    }
    fn open(&mut self, path: &Path) -> Result<Value, String> {
        self.page = self.workspace.activate(path, false)?;
        self.get()
    }
    fn get(&self) -> Result<Value, String> {
        self.call("GET", "document", self.workspace.generation(), None)
    }
    fn call(
        &self,
        method: &str,
        endpoint: &str,
        generation: u64,
        data: Option<Value>,
    ) -> Result<Value, String> {
        let path = if endpoint == "/api/library" {
            endpoint.to_owned()
        } else {
            format!("{}api/{endpoint}", self.page)
        };
        let req = Request::builder()
            .uri(format!("{DESKTOP_ORIGIN}{path}"))
            .method(method)
            .header("origin", DESKTOP_WEB_ORIGIN)
            .header("content-type", "application/json")
            .header("x-jk-workspace", generation)
            .body(
                data.map(|v| serde_json::to_vec(&v).unwrap())
                    .unwrap_or_default(),
            )
            .unwrap();
        let reply = self.workspace.handle(req);
        let value: Value = serde_json::from_slice(reply.body()).unwrap();
        if reply.status().is_success() {
            Ok(value)
        } else {
            Err(format!("{} {}", reply.status(), value["error"]))
        }
    }
    fn change(&self, endpoint: &str, base: &Value, edits: &[Value]) -> Value {
        self.call(
            "POST",
            endpoint,
            self.workspace.generation(),
            Some(json!({"base_revision":base["revision"],"edits":edits})),
        )
        .unwrap()
    }
    fn sample(&mut self, dir: &Path) -> Value {
        self.workspace.activate(dir, true).unwrap();
        let name = self
            .call(
                "POST",
                "/api/library",
                self.workspace.generation(),
                Some(json!({"title":"見積書","tool":"sheet"})),
            )
            .unwrap();
        self.open(&dir.join(name["name"].as_str().unwrap()))
            .unwrap()
    }
}

fn text_edit(block: &Value, text: &str) -> Value {
    json!({"block_id": block["id"], "inline_path": [0], "text": text})
}

fn round_trip(name: &str, bytes: &[u8], edit: impl FnOnce(&Value) -> Value, expected: &str) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(name);
    fs::write(&path, bytes).unwrap();
    let mut room = Room::new(dir.path());
    let before = room.open(&path).unwrap();
    assert_eq!(room.change("document", &before, &[])["inverse"], json!([]));
    assert_eq!(fs::read(&path).unwrap(), bytes);
    let after = room.change("document", &before, &[edit(&before)]);
    assert_eq!(after["inverse"].as_array().unwrap().len(), 1);
    assert_eq!(after["content_hash"], expected);
    assert_ne!(after["revision"], before["revision"]);
    let written = fs::read(&path).unwrap();
    let reopened = Room::new(dir.path()).open(&path).unwrap();
    assert_eq!(reopened, room.get().unwrap());
    assert_eq!(reopened["revision"], after["revision"]);
    assert_eq!(
        room.change("document", &reopened, &[])["revision"],
        after["revision"]
    );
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
    let mut room = Room::new(dir.path());
    let before = room.open(&path).unwrap();
    assert_eq!(
        before["content_hash"],
        "sha256:e869356d1963c4039045139a47a7c25664214e45005468443be251c50f8ce100"
    );
    let after = room.change(
        "document",
        &before,
        &[text_edit(&before["blocks"][0], "新版の色見本")],
    );
    assert_ne!(after["content_hash"], before["content_hash"]);
    assert!(fs::read(&path).unwrap().starts_with(b"PK\x03\x04"));
    let mut reopened = Room::new(dir.path());
    let current = reopened.open(&path).unwrap();
    assert_eq!(current["revision"], after["revision"]);
    let restored = reopened.change(
        "document",
        &current,
        after["inverse"][0].as_array().unwrap(),
    );
    assert_eq!(restored["revision"], before["revision"]);
    assert_eq!(fs::read(path).unwrap(), PACKAGE);
}

#[test]
fn external_byte_change_conflicts_even_if_content_hash_is_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("report.jmd");
    fs::write(&path, REPORT).unwrap();
    let mut room = Room::new(dir.path());
    let before = room.open(&path).unwrap();
    let external = [REPORT, b"\n"].concat();
    fs::write(&path, &external).unwrap();
    let current = room.get().unwrap();
    assert_eq!(current["content_hash"], before["content_hash"]);
    assert_ne!(current["revision"], before["revision"]);
    let change = json!({"base_revision":before["revision"],"edits":[text_edit(&before["blocks"][0],"競合する編集")]});
    assert!(
        room.call(
            "POST",
            "document",
            room.workspace.generation(),
            Some(change)
        )
        .unwrap_err()
        .contains("別の操作で更新")
    );
    assert_eq!(fs::read(path).unwrap(), external);
}

#[test]
fn failed_opens_keep_the_active_file_and_old_selections_cannot_save() {
    let dir = tempfile::tempdir().unwrap();
    let (first, second) = (dir.path().join("one.jmd"), dir.path().join("two.jmd"));
    fs::write(&first, REPORT).unwrap();
    fs::write(&second, REPORT).unwrap();
    let mut room = Room::new(dir.path());
    let before = room.open(&first).unwrap();
    let old = room.workspace.generation();
    let current = room.open(&second).unwrap();
    assert_eq!(before["revision"], current["revision"]);
    assert_ne!(room.workspace.generation(), old);
    assert!(
        room.open(&dir.path().join("missing.jmd"))
            .unwrap_err()
            .contains("missing.jmd")
    );
    let unsupported = dir.path().join("unsupported.txt");
    fs::write(&unsupported, b"test").unwrap();
    assert!(room.open(&unsupported).unwrap_err().contains("この種類"));
    assert_eq!(room.get().unwrap(), current);
    let change = json!({"base_revision":before["revision"],"edits":[text_edit(&before["blocks"][0],"別ファイルへの編集")]});
    assert!(
        room.call("POST", "document", old, Some(change))
            .unwrap_err()
            .contains("切り替わりました")
    );
    assert_eq!(fs::read(first).unwrap(), REPORT);
    assert_eq!(fs::read(second).unwrap(), REPORT);
}

#[test]
fn sample_is_created_evaluated_and_saved_only_for_the_current_selection() {
    let dir = tempfile::tempdir().unwrap();
    let mut room = Room::new(dir.path());
    let before = room.sample(dir.path());
    let path = dir.path().join(before["file_name"].as_str().unwrap());
    let bytes = fs::read(&path).unwrap();
    let generation = room.workspace.generation();
    assert!(
        room.call(
            "POST",
            "/api/library",
            generation,
            Some(json!({"title":"見積書","tool":"sheet"}))
        )
        .is_err()
    );
    assert_eq!(room.get().unwrap(), before);
    let table = &before["sheets"][0];
    let edit = json!({"sheet_id":table["id"],"target":{"kind":"table","row_id":table["rows"][1]["id"],"column_id":table["columns"][1]["id"]},"value":{"kind":"number","value":"4"}});
    let live = room.change("evaluate", &before, std::slice::from_ref(&edit));
    assert_eq!(fs::read(&path).unwrap(), bytes);
    assert!(
        room.call(
            "POST",
            "evaluate",
            generation + 1,
            Some(json!({"base_revision":before["revision"],"edits":[edit]}))
        )
        .is_err()
    );
    let after = room.change("document", &before, &[edit]);
    assert_eq!(after["sheets"], live["sheets"]);
    assert_ne!(after["sheets"], before["sheets"]);
}

#[test]
fn native_sheet_operations_keep_the_flat_inverse() {
    let dir = tempfile::tempdir().unwrap();
    let mut room = Room::new(dir.path());
    let before = room.sample(dir.path());
    let path = dir.path().join(before["file_name"].as_str().unwrap());
    let source = fs::read(&path).unwrap();
    let edits = [
        json!({"sheet_id":before["sheets"][1]["id"],"operation":{"kind":"set_width","column":1,"width_px":147}}),
    ];
    let preview = room.change("evaluate", &before, &edits);
    let after = room.change("document", &before, &edits);
    assert_eq!(after["inverse"], preview["inverse"]);
    assert_eq!(after["inverse"].as_array().unwrap().len(), 1);
    let inverse = after["inverse"][0].as_array().unwrap();
    assert_eq!(inverse.len(), 1);
    assert_eq!(inverse[0]["operation"]["kind"], "restore_width");
    room.change("document", &after, inverse);
    assert_eq!(fs::read(path).unwrap(), source);
}
