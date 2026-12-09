use super::*;
use serde_json::json;
use tempfile::{TempDir, tempdir};

#[cfg(unix)]
#[test]
fn unavailable_template_permissions_use_the_normal_creation_mode() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempdir().unwrap();
    let ordinary = File::create_new(dir.path().join("ordinary")).unwrap();
    let missing = dir.path().join("unavailable-template");
    let staged = stage_document(&missing, dir.path(), b"draft", true).unwrap();
    assert_eq!(
        staged.as_file().metadata().unwrap().permissions().mode() & 0o777,
        ordinary.metadata().unwrap().permissions().mode() & 0o777
    );
    assert!(stage_document(&missing, dir.path(), b"edit", false).is_err());
}

const WEEKLY: &str = include_str!("../../../../tests/fixtures/weekly-report.jmd");

fn workspace() -> (TempDir, PathBuf) {
    let dir = tempdir().unwrap();
    let path = dir.path().join("report.jmd");
    fs::write(&path, WEEKLY).unwrap();
    (dir, path)
}

// Simulate termination after durable intent, on either side of the atomic rename.
fn interrupted(path: &Path, published: bool) {
    let s = Snapshot::open(path, true).unwrap();
    s.issue_confirmation("request", "confirmation", 1000)
        .unwrap();
    let next = WEEKLY.replace("次週の作業", "来週の作業");
    let record = Pending {
        creation: None,
        revision: 2,
        raw: digest(next.as_bytes()),
        record: OperationRecord {
            receipt: Some(Receipt {
                actor: "owner".into(),
                key: "once".into(),
                fingerprint: "request".into(),
                result: json!({"revision":2}),
            }),
            audit: Some(json!({"status":"applied","after_revision":2})),
            trash: Some(json!({"index":1})),
            confirmed_request: Some("request".into()),
        },
    };
    s.db.as_ref()
        .unwrap()
        .execute(
            "INSERT INTO pending VALUES(?1,?2)",
            params![s.key, serde_json::to_string(&record).unwrap()],
        )
        .unwrap();
    if published {
        fs::write(path, next).unwrap();
    }
}

#[test]
fn confirmation_survives_restart_and_expires_at_ten_minutes() {
    let (_dir, path) = workspace();
    let now = 1000;
    let expires = now + 600_000;
    let s = Snapshot::open(&path, true).unwrap();
    assert_eq!(
        s.issue_confirmation("actor/tool/args", "first", now)
            .unwrap(),
        ("first".into(), expires)
    );
    drop(s);
    let s = Snapshot::open(&path, true).unwrap();
    assert_eq!(
        s.issue_confirmation("actor/tool/args", "unused", now + 500)
            .unwrap(),
        ("first".into(), expires)
    );
    assert!(
        s.matches_confirmation("actor/tool/args", "first", expires - 1)
            .unwrap()
    );
    assert!(!s.matches_confirmation("other", "first", now).unwrap());
    assert!(
        !s.matches_confirmation("actor/tool/args", "first", expires)
            .unwrap()
    );
    assert_eq!(
        s.issue_confirmation("actor/tool/args", "next", expires)
            .unwrap()
            .0,
        "next"
    );
}

fn counts(s: &Snapshot) -> (usize, usize, usize) {
    s.db.as_ref().unwrap().query_row(
        "SELECT (SELECT COUNT(*) FROM pending), (SELECT COUNT(*) FROM audit), (SELECT COUNT(*) FROM trash)",
        [], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?)),
    ).unwrap()
}

#[test]
fn interrupted_before_publication_discards_intent() {
    let (_dir, path) = workspace();
    interrupted(&path, false);
    let s = Snapshot::open(&path, true).unwrap();
    assert_eq!(s.revision, 1);
    assert_eq!(s.bytes, WEEKLY.as_bytes());
    assert_eq!(s.replay("owner", "once").unwrap(), None);
    assert!(
        s.matches_confirmation("request", "confirmation", 2000)
            .unwrap()
    );
    assert_eq!(counts(&s), (0, 0, 0));
}

#[test]
fn interrupted_after_publication_finishes_audit_and_receipt_once() {
    let (_dir, path) = workspace();
    interrupted(&path, true);
    for _ in 0..2 {
        let s = Snapshot::open(&path, true).unwrap();
        assert_eq!(s.revision, 2);
        assert_eq!(
            s.replay("owner", "once").unwrap(),
            Some(("request".into(), json!({"revision":2})))
        );
        assert_eq!(counts(&s), (0, 1, 1));
        assert!(
            !s.matches_confirmation("request", "confirmation", 2000)
                .unwrap()
        );
    }
}

#[test]
fn changing_document_identity_at_a_path_invalidates_the_original_revision() {
    let (_dir, path) = workspace();
    let original = Snapshot::open(&path, true).unwrap().document.id();
    let replacement = crate::Id::generate().unwrap();
    fs::write(
        &path,
        WEEKLY.replace(&original.to_string(), &replacement.to_string()),
    )
    .unwrap();
    let s = Snapshot::open(&path, true).unwrap();
    assert_eq!(s.revision, 2);
    assert_eq!(s.document.id(), replacement);
}

#[test]
fn interrupted_generation_reconciles_the_new_file_and_the_template_receipt() {
    for published in [false, true] {
        let (_dir, path) = workspace();
        let s = Snapshot::open(&path, true).unwrap();
        let id = crate::Id::generate().unwrap();
        let filename = format!("{id}.jmd");
        let target = path.with_file_name(&filename);
        let bytes = WEEKLY.replace(&s.document.id().to_string(), &id.to_string());
        let pending = Pending {
            creation: Some(Creation {
                filename: filename.clone(),
                template_key: s.key.clone(),
                number: None,
                form: None,
            }),
            revision: 1,
            raw: digest(bytes.as_bytes()),
            record: OperationRecord {
                audit: Some(json!({"document_id":id})),
                receipt: Some(Receipt {
                    actor: "owner".into(),
                    key: "generate".into(),
                    fingerprint: "request".into(),
                    result: json!({"document_id":id}),
                }),
                ..Default::default()
            },
        };
        s.db.as_ref()
            .unwrap()
            .execute(
                "INSERT INTO pending VALUES(?1,?2)",
                params![
                    digest(filename.as_bytes()),
                    serde_json::to_string(&pending).unwrap()
                ],
            )
            .unwrap();
        if published {
            fs::write(&target, &bytes).unwrap();
        }
        drop(s);
        for _ in 0..2 {
            let s = Snapshot::open(&path, true).unwrap();
            assert_eq!(s.revision, 1);
            assert_eq!(s.bytes, WEEKLY.as_bytes());
            assert_eq!(
                s.replay("owner", "generate").unwrap(),
                published.then(|| ("request".into(), json!({"document_id":id})))
            );
            assert_eq!(counts(&s), (0, usize::from(published), 0));
        }
        if published {
            let generated = Snapshot::open(&target, true).unwrap();
            assert_eq!(generated.document.id(), id);
            assert_eq!(generated.revision, 1);
            assert!(generated.replay("owner", "generate").unwrap().is_none());
        } else {
            assert!(!target.exists());
        }
    }
}
