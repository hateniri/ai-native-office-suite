use super::*;
use serde_json::json;
use tempfile::{TempDir, tempdir};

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
    let next = WEEKLY.replace("次週の作業", "来週の作業");
    let record = Pending {
        revision: 2,
        raw: digest(next.as_bytes()),
        receipt: Some(Receipt {
            actor: "owner".into(),
            key: "once".into(),
            fingerprint: "request".into(),
            result: json!({"revision":2}),
        }),
        audit: Some(json!({"status":"applied","after_revision":2})),
        trash: Some(json!({"index":1})),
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
