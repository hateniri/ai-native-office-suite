use super::{Server, Workspace};
use crate::TEST_TIME;
use rusqlite::Connection;
use serde_json::{Value, json};
use std::{fs, path::Path};

const DOC: &str = "weekly-report.jmd";
const ORIGINAL: &str = include_str!("../../../../tests/fixtures/weekly-report.jmd");
const BEFORE: &str = "2030-01-01T00:00:00Z";
const DEADLINE: &str = "2030-01-01T00:00:04Z";

fn set_time(at: &str) {
    TEST_TIME.set(Some(at.parse().unwrap()));
}

struct Fixture {
    root: tempfile::TempDir,
    owner: Server,
    reviewer: Server,
}

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join(DOC), ORIGINAL).unwrap();
        let session = |id, access| Server {
            workspace: Workspace::new(root.path()).unwrap(),
            actor: serde_json::from_value(json!({"id":id,"document_access":access})).unwrap(),
        };
        let owner = session("user:owner", "edit");
        let reviewer = session("user:reviewer", "read");
        set_time(BEFORE);
        Self {
            root,
            owner,
            reviewer,
        }
    }

    fn start(&self, deadline: Option<&str>) -> Value {
        let meta = self.owner.call("file_read_meta", json!({"path":DOC}));
        let mut params = json!({"steps":[{"assignees":["user:reviewer"]}]});
        if let Some(deadline) = deadline {
            params["deadline"] = json!(deadline);
        }
        let wf = self.owner.call(
            "workflow_start",
            json!({
                "workflow": "finalize",
                "path": DOC,
                "base_revision": meta["revision"],
                "params": params
            }),
        );
        assert_eq!(wf["status"], "waiting", "{wf}");
        wf
    }

    fn approve(&self, wf: &Value) -> Value {
        self.reviewer.call(
            "workflow_approve",
            json!({
                "workflow_id": wf["workflow_id"],
                "base_revision": wf["revision"],
                "step_id": wf["pending"]["step_id"],
                "content_hash_seen": wf["pending"]["content_hash"],
                "idempotency_key": wf["workflow_id"]
            }),
        )
    }

    fn send_just_before_deadline(&self, signers: Value) -> Value {
        let done = self.approve(&self.start(None));
        assert_eq!(done["status"], "completed", "{done}");
        let pdf = &done["result"];
        let envelope = self.owner.call(
            "signing_prepare",
            json!({
                "document_id": pdf["finalized_id"],
                "base_revision": pdf["revision"],
                "signers": signers,
                "expires_at": DEADLINE
            }),
        );
        assert_eq!(envelope["status"], "draft", "{envelope}");
        let mut send = json!({
            "signing_id": envelope["signing_id"],
            "base_revision": pdf["revision"],
            "idempotency_key": "send"
        });
        let preview = self.owner.call("signing_request", send.clone());
        assert_eq!(
            preview["error"]["code"], "confirmation_required",
            "{preview}"
        );
        send["confirmation_token"] = preview["confirmation_token"].clone();
        set_time("2030-01-01T00:00:03.999999Z");
        let sent = self.owner.call("signing_request", send);
        assert_eq!(sent["status"], "sent", "{sent}");
        sent
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        TEST_TIME.set(None);
    }
}

#[test]
fn finalize_rechecks_external_changes_and_deadline_at_publication() {
    let mut f = Fixture::new();
    let edit = |root: &Path| {
        fs::write(
            root.join(DOC),
            ORIGINAL.replace("開発チーム週次報告", "外部編集後の週報"),
        )
        .unwrap();
    };
    let restore = |root: &Path| fs::write(root.join(DOC), ORIGINAL).unwrap();
    let expire = |_: &Path| set_time(DEADLINE);
    for (after_render, deadline) in [
        (edit as fn(&Path), None),
        (restore, None),
        (expire, Some(DEADLINE)),
    ] {
        let wf = f.start(deadline);
        f.reviewer.workspace.after_render = Some(after_render);
        let reply = f.approve(&wf);
        let state = f.owner.call(
            "workflow_get_status",
            json!({"workflow_id":wf["workflow_id"]}),
        );
        let history = state["history"].as_array().unwrap();
        assert!(!history.iter().any(|e| e["type"] == "pdf_finalize"));
        let db = Connection::open(f.root.path().join(office_core::snapshot::STATE_FILE)).unwrap();
        let count: usize = db
            .query_row("SELECT count(*) FROM finalized_pdfs", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 0);
        assert!(
            !fs::read_dir(f.root.path()).unwrap().any(|e| e
                .unwrap()
                .path()
                .extension()
                .is_some_and(|v| v == "pdf"))
        );
        if let Some(deadline) = deadline {
            assert_eq!(reply["error"]["code"], "validation_failed", "{reply}");
            assert_eq!(
                reply["error"]["details"],
                json!({"workflow_id":wf["workflow_id"],"status":"expired"})
            );
            assert_eq!(state["result"]["outcome"], "expired");
            let expired: Vec<_> = history.iter().filter(|e| e["type"] == "expired").collect();
            assert_eq!(expired.len(), 1);
            assert_eq!(expired[0]["actor"], "service:workflow");
            assert_eq!(expired[0]["at"], deadline);
        } else {
            assert_eq!(reply["error"]["code"], "revision_conflict", "{reply}");
            assert_eq!(state["status"], "waiting");
            assert!(
                state["pending"]["revision"].as_u64().unwrap() > wf["revision"].as_u64().unwrap()
            );
            assert!(history.iter().any(|e| e["type"] == "verify_hash_conflict"));
        }
    }
}

#[test]
fn expired_signatures_are_rejected_without_mutating_verification() {
    let f = Fixture::new();
    let sent =
        f.send_just_before_deadline(json!([{"actor":"user:reviewer"},{"actor":"user:second"}]));
    let id = &sent["signing_id"];
    let db = Connection::open(f.root.path().join(".office-signing.sqlite3")).unwrap();
    let checkpoint = || -> String {
        db.query_row(
            "SELECT state FROM signing_envelopes WHERE id=?1",
            [id.as_str().unwrap()],
            |r| r.get(0),
        )
        .unwrap()
    };
    let before = checkpoint();
    set_time(DEADLINE);
    let verified = f.owner.call("signing_verify", json!({"signing_id":id}));
    assert_eq!(verified["valid"], true, "{verified}");
    assert_eq!(checkpoint(), before);
    let denied = f.reviewer.call(
        "signing_sign",
        json!({"signing_id":id,"base_revision":sent["revision"],"response":"agree"}),
    );
    assert_eq!(denied["error"]["code"], "validation_failed", "{denied}");
    assert_eq!(
        denied["error"]["details"]["issues"][0]["location"],
        "/expires_at"
    );
    let status = f.owner.call("signing_get_status", json!({"signing_id":id}));
    assert_eq!(status["status"], "expired");
    assert!(
        status["signers"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s["status"] == "expired")
    );
    let graph = f.owner.call(
        "workflow_get_status",
        json!({"workflow_id":sent["workflow_id"]}),
    );
    assert_eq!(graph["status"], "expired");
    assert_eq!(
        graph["history"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["type"] == "expired")
            .count(),
        1
    );
}

#[test]
fn signatures_completed_before_the_deadline_remain_valid_at_expiry() {
    let f = Fixture::new();
    let sent = f.send_just_before_deadline(json!([{"actor":"user:reviewer"}]));
    let id = &sent["signing_id"];
    let signed = f.reviewer.call(
        "signing_sign",
        json!({
            "signing_id": id,
            "base_revision": sent["revision"],
            "response": "agree"
        }),
    );
    assert_eq!(signed["status"], "completed", "{signed}");
    set_time(DEADLINE);
    let status = f.owner.call("signing_get_status", json!({"signing_id":id}));
    assert_eq!(status["status"], "completed");
    assert_eq!(status["signers"][0]["status"], "signed");
    assert_eq!(
        f.owner.call("signing_verify", json!({"signing_id":id}))["valid"],
        true
    );
}
