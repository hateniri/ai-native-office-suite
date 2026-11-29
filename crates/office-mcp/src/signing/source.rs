use super::{Result, invalid, missing, parse_id, sha};
use crate::{
    server::problem,
    workflow::store::{self, Lookup},
    workspace::Workspace,
};
use office_core::Id;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{fs, io::Read, path::Path};

/// The completed PDF action and its immutable bytes establish provenance.
#[derive(Clone, Serialize, Deserialize)]
pub struct Target {
    pub finalized_id: Id,
    pub document_id: Id,
    pub revision: u64,
    pub document_hash: String,
    pub pdf_ref: String,
    pub pages: u64,
    pub source_name: String,
}
pub fn resolve(ws: &Workspace, args: &Value, plan: &Value) -> Result<Target> {
    let explicit = plan["finalized_id"].as_str();
    let selector = explicit
        .or(args["document_id"].as_str())
        .or_else(|| Path::new(args["path"].as_str()?).file_stem()?.to_str())
        .ok_or_else(|| invalid("/document_id", "確定 PDF の ID を指定してください。"))?;
    let id = parse_id(selector, "/finalized_id")?;
    let (target, source, bytes) = record(ws, id, None)?;
    if args["document_id"].as_str().is_some_and(|s| {
        s != id.to_string() && (explicit.is_none() || s != target.document_id.to_string())
    }) {
        return Err(invalid(
            "/document_id",
            "原稿と確定 PDF の対応が一致しません。",
        ));
    }
    if let Some(path) = args["path"].as_str() {
        let resolved = ws.path(path).map_err(problem)?;
        if resolved != ws.root.join(&target.pdf_ref) && !(explicit.is_some() && resolved == source)
        {
            return Err(invalid(
                "/path",
                "指定したファイルはこの確定 PDF と対応しません。",
            ));
        }
    }
    read_copy(ws, &target, &bytes)?;
    Ok(target)
}
pub(crate) fn for_parent(ws: &Workspace, id: Id, parent: Id) -> Result<Target> {
    let (target, _, bytes) = record(ws, id, Some(parent))?;
    read_copy(ws, &target, &bytes)?;
    Ok(target)
}
fn record(
    ws: &Workspace,
    id: Id,
    parent: Option<Id>,
) -> Result<(Target, std::path::PathBuf, Vec<u8>)> {
    let rows = store::locations(ws, Lookup::Finalized(id))?;
    let [loc] = rows.as_slice() else {
        return Err(if rows.is_empty() {
            missing("/finalized_id", &id.to_string())
        } else {
            invalid("/finalized_id", "確定 ID が重複しています。")
        });
    };
    let db = store::open(&loc.db, false)?;
    let (state,hash,bytes):(String,String,Vec<u8>)=db.query_row(
        "SELECT w.state,p.pdf_hash,p.bytes FROM workflow_checkpoints w JOIN finalized_pdfs p ON w.id=p.workflow_id WHERE w.id=?1 AND p.finalized_id=?2",
        rusqlite::params![loc.id.to_string(),id.to_string()],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(super::db_error)?;
    let v: Value = serde_json::from_str(&state).map_err(super::db_error)?;
    let result = &v["result"];
    let composite = v["graph_id"] == "approval_to_signing";
    if parent.is_some_and(|p| p != loc.id || !composite)
        || (composite && parent.is_none() && result["signing_id"].is_null())
    {
        return Err(invalid(
            "/finalized_id",
            "この確定 PDF は親の署名準備を待っています。",
        ));
    }
    let path = loc.db.with_file_name(format!("{id}.pdf"));
    let relative = path
        .strip_prefix(&ws.root)
        .ok()
        .and_then(Path::to_str)
        .ok_or_else(|| invalid("/path", "確定 PDF の位置を確認できません。"))?;
    if result["finalized_id"] != id.to_string()
        || result["pdf_hash"] != hash
        || result["path"] != relative
        || (!composite && result["outcome"] != "finalized")
        || (composite
            && (v["approved_hash"].as_str().is_none()
                || v["approved_hash"] != v["payload"]["content_hash"]
                || v["approved_hash"] != result["content_hash"]
                || v["approved_hash"] != result["approved_hash"]
                || v["document_id"] != result["document_id"]
                || v["payload"]["revision"] != result["revision"]))
        || sha(&bytes) != hash
    {
        return Err(invalid(
            "/finalized_id",
            "確定時の記録と PDF 正本のハッシュが一致しません。",
        ));
    }
    Ok((
        Target {
            finalized_id: id,
            document_id: parse_id(result["document_id"].as_str().unwrap_or(""), "/document_id")?,
            revision: result["revision"]
                .as_u64()
                .ok_or_else(|| invalid("/revision", "確定時の版がありません。"))?,
            pages: result["pages"]
                .as_u64()
                .ok_or_else(|| invalid("/pages", "ページ数を確認できません。"))?,
            source_name: loc
                .source
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            document_hash: hash,
            pdf_ref: relative.to_owned(),
        },
        loc.source.clone(),
        bytes,
    ))
}
/// Compare the delivered bytes as well as the stored canonical copy. Never repair from a read.
pub fn current(ws: &Workspace, target: &Target) -> Result<Vec<u8>> {
    let (known, _, bytes) = record(ws, target.finalized_id, None)?;
    if known.document_hash != target.document_hash
        || known.pdf_ref != target.pdf_ref
        || known.document_id != target.document_id
        || known.revision != target.revision
    {
        return Err(invalid(
            "/document_hash",
            "署名依頼と確定時の記録が一致しません。",
        ));
    }
    read_copy(ws, &known, &bytes)
}
fn delivered(ws: &Workspace, target: &Target) -> Result<fs::File> {
    let path = Path::new(&target.pdf_ref);
    if path.file_name().and_then(|s| s.to_str()) != Some(&format!("{}.pdf", target.finalized_id)) {
        return Err(invalid(
            "/pdf_ref",
            "確定 PDF のファイル名を確認できません。",
        ));
    }
    let p = ws.path(&target.pdf_ref).map_err(problem)?;
    if !p.is_file() {
        return Err(invalid(
            "/pdf_ref",
            "確定 PDF は通常ファイルである必要があります。",
        ));
    }
    let mut opts = fs::OpenOptions::new();
    opts.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32);
    }
    opts.open(p).map_err(|e| invalid("/pdf_ref", e))
}
pub fn verification_hashes(ws: &Workspace, target: &Target) -> (Option<String>, bool) {
    let delivered_hash = delivered(ws, target)
        .and_then(|f| office_core::snapshot::digest_reader(f).map_err(|e| invalid("/pdf_ref", e)))
        .ok()
        .map(|s| format!("sha256:{s}"));
    let canonical = record(ws, target.finalized_id, None).is_ok_and(|(t, _, _)| {
        t.document_hash == target.document_hash
            && t.document_id == target.document_id
            && t.pdf_ref == target.pdf_ref
            && t.revision == target.revision
    });
    (delivered_hash, canonical)
}
fn read_copy(ws: &Workspace, target: &Target, bytes: &[u8]) -> Result<Vec<u8>> {
    let mut actual = Vec::new();
    delivered(ws, target)?
        .take(bytes.len() as u64 + 1)
        .read_to_end(&mut actual)
        .map_err(|e| invalid("/pdf_ref", e))?;
    if actual != bytes {
        return Err(invalid(
            "/document_hash",
            "現在の PDF と確定時の全バイトが一致しません。",
        ));
    }
    Ok(actual)
}

fn archive_db(ws: &Workspace, target: &Target) -> Result<std::path::PathBuf> {
    let path = Path::new(&target.pdf_ref).with_file_name(office_core::snapshot::STATE_FILE);
    // The snapshot index is hidden from ordinary workspace paths; validate all
    // visible parents and the fixed database filename independently.
    let parent = ws
        .path(path.parent().and_then(Path::to_str).unwrap_or(""))
        .map_err(problem)?;
    let db = parent.join(office_core::snapshot::STATE_FILE);
    if !db.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return Err(super::db_error("確定 PDF の記録を確認できません。"));
    }
    Ok(db)
}
/// Shared transaction for the finalization anchor and the parent checkpoint.
pub(super) fn attach(db: &rusqlite::Connection, path: &Path) -> Result<()> {
    let attached: bool = db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_database_list WHERE name='finalized')",
            [],
            |r| r.get(0),
        )
        .map_err(super::db_error)?;
    if !attached {
        db.execute(
            "ATTACH DATABASE ?1 AS finalized",
            [path
                .to_str()
                .ok_or_else(|| super::db_error("保存位置が不正です。"))?],
        )
        .map_err(super::db_error)?;
    }
    Ok(())
}
pub(super) fn attach_target(
    db: &rusqlite::Connection,
    ws: &Workspace,
    target: &Target,
) -> Result<()> {
    attach(db, &archive_db(ws, target)?)
}
pub fn anchor(
    db: &rusqlite::Connection,
    ws: &Workspace,
    e: &super::model::Envelope,
    json_hash: &str,
    pdf_hash: &str,
) -> Result<()> {
    attach_target(db, ws, &e.target)?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS finalized.signing_anchors(signing_id TEXT PRIMARY KEY,finalized_id TEXT NOT NULL,
        document_hash TEXT NOT NULL,chain_hash TEXT NOT NULL,event_count INTEGER NOT NULL,json_hash TEXT NOT NULL,pdf_hash TEXT NOT NULL)").map_err(super::db_error)?;
    db.execute(
        "INSERT INTO finalized.signing_anchors VALUES(?1,?2,?3,?4,?5,?6,?7)",
        rusqlite::params![
            e.signing_id.to_string(),
            e.target.finalized_id.to_string(),
            e.target.document_hash,
            e.evidence.chain_hash,
            e.evidence.count,
            json_hash,
            pdf_hash
        ],
    )
    .map_err(super::db_error)?;
    Ok(())
}
pub fn matches_anchor(
    ws: &Workspace,
    e: &super::model::Envelope,
    json_hash: &str,
    pdf_hash: &str,
) -> Result<bool> {
    let db = store::open(&archive_db(ws, &e.target)?, false)?;
    db.query_row("SELECT EXISTS(SELECT 1 FROM signing_anchors WHERE signing_id=?1 AND finalized_id=?2 AND document_hash=?3
        AND chain_hash=?4 AND event_count=?5 AND json_hash=?6 AND pdf_hash=?7)",rusqlite::params![e.signing_id.to_string(),e.target.finalized_id.to_string(),
        e.target.document_hash,e.evidence.chain_hash,e.evidence.count,json_hash,pdf_hash],|r|r.get(0)).map_err(super::db_error)
}
