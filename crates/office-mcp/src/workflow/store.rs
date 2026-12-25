use super::{
    Result, invalid, missing,
    state::{Events, State},
};
use crate::{actor, server::store_error, workspace::Workspace};
use office_core::{Id, snapshot};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub fn db_error(e: impl std::fmt::Display) -> Value {
    invalid("/workflow_id", format!("承認記録を読み書きできません: {e}"))
}
pub fn open(path: &Path, write: bool) -> Result<Connection> {
    let access = if write {
        OpenFlags::SQLITE_OPEN_READ_WRITE
    } else {
        OpenFlags::SQLITE_OPEN_READ_ONLY
    };
    let db = Connection::open_with_flags(path, access | OpenFlags::SQLITE_OPEN_NOFOLLOW)
        .map_err(db_error)?;
    if write {
        db.pragma_update(None, "synchronous", "FULL")
            .map_err(db_error)?;
    }
    Ok(db)
}
pub fn initialize(db: &Connection) -> Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS workflow_checkpoints (
        id TEXT PRIMARY KEY, source TEXT NOT NULL, state TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS workflow_events (
        workflow_id TEXT NOT NULL, seq INTEGER NOT NULL, entry TEXT NOT NULL, PRIMARY KEY(workflow_id,seq));")
        .map_err(db_error)
}
pub fn initialize_finalizations(db: &Connection) -> Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS finalized_pdfs (
        workflow_id TEXT PRIMARY KEY, finalized_id TEXT NOT NULL UNIQUE, action_key TEXT NOT NULL UNIQUE,
        pdf_hash TEXT NOT NULL, bytes BLOB NOT NULL, published INTEGER NOT NULL DEFAULT 0)")
        .map_err(db_error)
}
#[derive(Clone)]
pub struct Location {
    pub db: PathBuf,
    pub source: PathBuf,
    pub id: Id,
}

pub enum Lookup<'a> {
    Id(Id),
    Assignee(&'a str),
    FinalizationsToResume,
    Finalized(Id),
}
pub fn locations(ws: &Workspace, lookup: Lookup<'_>) -> Result<Vec<Location>> {
    let (table, query, arg) = match lookup {
        Lookup::Id(id) => ("workflow_checkpoints",
            "SELECT id,source FROM workflow_checkpoints WHERE id=?1", Some(id.to_string())),
        Lookup::Finalized(id) => ("finalized_pdfs",
            "SELECT w.id,w.source FROM finalized_pdfs p JOIN workflow_checkpoints w ON w.id=p.workflow_id
             WHERE p.finalized_id=?1 AND ((json_extract(w.state,'$.graph_id')='finalize'
             AND json_extract(w.state,'$.status')='completed') OR (json_extract(w.state,'$.graph_id')='approval_to_signing'
             AND json_extract(w.state,'$.result.finalized_id')=p.finalized_id))", Some(id.to_string())),
        Lookup::Assignee(who) => ("workflow_checkpoints",
            "SELECT id,source FROM workflow_checkpoints WHERE json_extract(state,'$.status')='waiting'
             AND EXISTS (SELECT 1 FROM json_each(state,'$.pending.assignees') WHERE value=?1) ORDER BY id",
            Some(who.to_owned())),
        Lookup::FinalizationsToResume => ("finalized_pdfs",
            "SELECT id,source FROM workflow_checkpoints w WHERE json_extract(state,'$.graph_id') IN ('finalize','approval_to_signing')
             AND (json_extract(state,'$.status')='running' OR EXISTS
             (SELECT 1 FROM finalized_pdfs p WHERE p.workflow_id=w.id AND p.published=0))", None),
    };
    let mut found = Vec::new();
    for path in ws.state_files().map_err(crate::server::problem)? {
        let db = open(&path, false)?;
        let exists: bool = db
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM sqlite_master
                 WHERE type='table' AND name=?1)",
                [table],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if !exists {
            continue;
        }
        let mut stmt = db.prepare(query).map_err(db_error)?;
        let rows = stmt
            .query_map(rusqlite::params_from_iter(arg.iter()), |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(db_error)?;
        for row in rows {
            let (id, name) = row.map_err(db_error)?;
            let entry = Path::new(&name);
            if entry.file_name() != Some(entry.as_os_str()) || name.starts_with('.') {
                return Err(db_error("文書の保存位置が不正です。"));
            }
            found.push(Location {
                db: path.clone(),
                source: path.with_file_name(name),
                id: id.parse().map_err(db_error)?,
            });
        }
    }
    Ok(found)
}
pub fn locate(ws: &Workspace, id: Id) -> Result<Location> {
    let mut rows = locations(ws, Lookup::Id(id))?;
    if rows.len() > 1 {
        return Err(db_error("ワークフロー ID が重複しています。"));
    }
    rows.pop().ok_or_else(|| missing(&id.to_string()))
}
pub fn load(db: &Connection, id: Id) -> Result<State> {
    let raw: Option<String> = db
        .query_row(
            "SELECT state FROM workflow_checkpoints WHERE id=?1",
            [id.to_string()],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_error)?;
    let state: State =
        serde_json::from_str(&raw.ok_or_else(|| missing(&id.to_string()))?).map_err(db_error)?;
    if state.workflow_id != id
        || state.thread_id != id
        || state.graph_version != super::state::VERSION
        || state.current_step >= state.steps.len()
    {
        return Err(db_error(
            "チェックポイントの形式またはグラフ版を確認してください。",
        ));
    }
    Ok(state)
}
pub fn history(db: &Connection, id: Id) -> Result<Vec<Value>> {
    let mut q = db
        .prepare("SELECT entry FROM workflow_events WHERE workflow_id=?1 ORDER BY seq")
        .map_err(db_error)?;
    let rows = q
        .query_map([id.to_string()], |r| r.get::<_, String>(0))
        .map_err(db_error)?;
    rows.map(|s| serde_json::from_str(&s.map_err(db_error)?).map_err(db_error))
        .collect()
}
pub fn sequence(db: &Connection, id: Id) -> Result<u64> {
    db.query_row(
        "SELECT coalesce(max(seq),0) FROM workflow_events WHERE workflow_id=?1",
        [id.to_string()],
        |r| r.get(0),
    )
    .map_err(db_error)
}
pub fn file_key(source: &Path) -> String {
    snapshot::digest(source.file_name().unwrap().as_encoded_bytes())
}

/// All checkpoint changes, immutable events and document audit entries share the
/// same SQLite transaction. The caller also saves any receipt before commit.
pub fn save(
    tx: &Connection,
    source: &Path,
    state: &mut State,
    ev: Events<'_>,
    tool: &str,
    confirmed: bool,
) -> Result<()> {
    if ev.entries.is_empty() {
        return Ok(());
    }
    state.updated_at = ev.at;
    let id = state.workflow_id.to_string();
    let raw = serde_json::to_string(state).map_err(db_error)?;
    let mut seq = sequence(tx, state.workflow_id)?;
    if seq == 0 {
        #[cfg(all(feature = "stress-hooks", debug_assertions))]
        office_core::stress_hooks::reach("workflow-checked");
        tx.execute(
            "INSERT INTO workflow_checkpoints(id,source,state) VALUES(?1,?2,?3)",
            params![
                id,
                source
                    .file_name()
                    .and_then(|s| s.to_str())
                    .ok_or_else(|| db_error("文書名を保存できません。"))?,
                raw
            ],
        )
        .map_err(db_error)?;
    } else {
        tx.execute(
            "UPDATE workflow_checkpoints SET state=?2 WHERE id=?1",
            params![id, raw],
        )
        .map_err(db_error)?;
    }
    let key = file_key(source);
    for mut event in ev.entries {
        seq += 1;
        event["seq"] = json!(seq);
        tx.execute(
            "INSERT INTO workflow_events(workflow_id,seq,entry) VALUES(?1,?2,?3)",
            params![id, seq, event.to_string()],
        )
        .map_err(db_error)?;
        let mut audit = json!({"timestamp":ev.at,"actor":{"id":ev.actor,"kind":actor::kind(ev.actor)},"tool":tool,
            "document_id":state.document_id,"workflow_id":id,"seq":seq,"status":event["type"],"decision":event["decision"],
            "before_revision":event["document_revision"],"after_revision":event["document_revision"],
            "before_content_hash":event["content_hash"],"after_content_hash":event["content_hash"],
            "arguments":{"step_id":event["step_id"],"round":event["round"]},"confirmed":confirmed,"confirmed_by":confirmed.then_some(ev.actor)});
        if event["type"] == super::state::PDF || event["type"] == "pdf_finalize_failed" {
            audit["tool"] = json!(super::state::PDF);
            audit["confirmed"] = json!(true);
            for field in [
                "confirmed_by",
                "confirmation_method",
                "code",
                "retryable",
                "finalized_id",
                "pdf_hash",
                "idempotency_key",
            ] {
                if let Some(value) = event.get(field) {
                    audit[field] = value.clone();
                }
            }
            audit["approved_hash"] = event["content_hash"].clone();
        }
        snapshot::append_audit(tx, &key, &audit).map_err(store_error)?;
    }
    Ok(())
}
