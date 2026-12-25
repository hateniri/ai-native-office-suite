use super::{Result, Time, db_error, model::Envelope, sha};
use crate::{server::store_error, workspace::Workspace};
use office_core::{Id, snapshot};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde_json::{Value, json};
use std::{fs, io::ErrorKind};

const FILE: &str = ".office-signing.sqlite3";

/// No source path or document foreign key owns these rows. Removing a document
/// or its snapshot directory cannot cascade into a signer's evidence.
pub fn open(ws: &Workspace, write: bool, create: bool) -> Result<Option<Connection>> {
    let path = ws.root.join(FILE);
    if create {
        let mut opt = fs::OpenOptions::new();
        opt.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opt.mode(0o600);
        }
        if let Err(e) = opt.open(&path)
            && e.kind() != ErrorKind::AlreadyExists
        {
            return Err(db_error(e));
        }
    }
    match path.symlink_metadata() {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Ok(m) if m.is_file() => {}
        _ => return Err(db_error("証跡保管先は通常ファイルである必要があります。")),
    }
    let access = if write {
        OpenFlags::SQLITE_OPEN_READ_WRITE
    } else {
        OpenFlags::SQLITE_OPEN_READ_ONLY
    };
    let mut db = Connection::open_with_flags(path, access | OpenFlags::SQLITE_OPEN_NOFOLLOW)
        .map_err(db_error)?;
    db.busy_timeout(std::time::Duration::from_secs(30))
        .map_err(db_error)?;
    if write {
        db.pragma_update(None, "synchronous", "FULL")
            .map_err(db_error)?;
    }
    if create {
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(db_error)?;
        tx.execute_batch("CREATE TABLE IF NOT EXISTS signing_envelopes(
           id TEXT PRIMARY KEY,workflow_id TEXT UNIQUE NOT NULL,finalized_id TEXT NOT NULL,state TEXT NOT NULL);
           CREATE TABLE IF NOT EXISTS signing_participants(signing_id TEXT NOT NULL,actor TEXT NOT NULL,PRIMARY KEY(signing_id,actor));
           CREATE TABLE IF NOT EXISTS signing_audit(seq INTEGER PRIMARY KEY,at TEXT NOT NULL,actor TEXT NOT NULL,tool TEXT NOT NULL,resource TEXT NOT NULL,status TEXT NOT NULL,entry TEXT NOT NULL);
           CREATE INDEX IF NOT EXISTS signing_by_pdf ON signing_envelopes(finalized_id);
           CREATE TABLE IF NOT EXISTS signing_events(signing_id TEXT NOT NULL,seq INTEGER NOT NULL,entry TEXT NOT NULL,PRIMARY KEY(signing_id,seq));
           CREATE TABLE IF NOT EXISTS signing_signatures(id TEXT PRIMARY KEY,signing_id TEXT NOT NULL,actor TEXT NOT NULL,UNIQUE(signing_id,actor));
           CREATE TABLE IF NOT EXISTS signing_seals(signing_id TEXT PRIMARY KEY,finalized_id TEXT NOT NULL,final_hash TEXT NOT NULL,
               chain_hash TEXT NOT NULL,event_count INTEGER NOT NULL,json_report BLOB NOT NULL,pdf_report BLOB NOT NULL,json_hash TEXT NOT NULL,pdf_hash TEXT NOT NULL);").map_err(db_error)?;
        snapshot::initialize_request_storage(&tx).map_err(store_error)?;
        tx.commit().map_err(db_error)?;
    } else {
        // An interrupted first prepare can leave only the private, empty file.
        // Existing approval graphs must remain usable while initialization is pending.
        let ready:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name='signing_envelopes')",
            [],|r|r.get(0)).map_err(db_error)?;
        if !ready {
            return Ok(None);
        }
    }
    Ok(Some(db))
}
#[derive(Copy, Clone)]
pub enum By {
    Signing,
    Workflow,
    Finalized,
}
pub fn records(db: &Connection, by: By, id: Id) -> Result<Vec<(String, String)>> {
    let query = match by {
        By::Signing => "SELECT id,state FROM signing_envelopes WHERE id=?1",
        By::Workflow => "SELECT id,state FROM signing_envelopes WHERE workflow_id=?1",
        By::Finalized => "SELECT id,state FROM signing_envelopes WHERE finalized_id=?1 ORDER BY id",
    };
    let mut stmt = db.prepare(query).map_err(db_error)?;
    stmt.query_map([id.to_string()], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(db_error)?
        .collect::<rusqlite::Result<_>>()
        .map_err(db_error)
}
pub fn find(db: &Connection, by: By, id: Id) -> Result<Vec<Envelope>> {
    records(db, by, id)?
        .into_iter()
        .map(|(_, raw)| serde_json::from_str(&raw).map_err(db_error))
        .collect()
}
pub fn participant(db: &Connection, id: &str, actor: &str) -> Result<bool> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM signing_participants WHERE signing_id=?1 AND actor=?2)",
        [id, actor],
        |r| r.get(0),
    )
    .map_err(db_error)
}
pub fn enroll(db: &Connection, e: &Envelope) -> Result<()> {
    for actor in std::iter::once(&e.created_by).chain(e.signers.iter().map(|s| &s.actor)) {
        db.execute(
            "INSERT OR IGNORE INTO signing_participants VALUES(?1,?2)",
            params![e.signing_id.to_string(), actor],
        )
        .map_err(db_error)?;
    }
    Ok(())
}
pub fn save(db: &Connection, e: &Envelope) -> Result<()> {
    #[cfg(all(feature = "stress-hooks", debug_assertions))]
    office_core::stress_hooks::reach("signing-checked");
    db.execute(
        "INSERT INTO signing_envelopes(id,workflow_id,finalized_id,state) VALUES(?1,?2,?3,?4)
        ON CONFLICT(id) DO UPDATE SET state=excluded.state",
        params![
            e.signing_id.to_string(),
            e.workflow_id.to_string(),
            e.target.finalized_id.to_string(),
            json!(e).to_string()
        ],
    )
    .map_err(db_error)?;
    Ok(())
}
pub fn append(
    db: &Connection,
    e: &mut Envelope,
    at: Time,
    actor: &str,
    auth: &str,
    kind: &str,
    details: Value,
) -> Result<()> {
    e.updated_at = at;
    let seq = e.evidence.count + 1;
    let mut event = json!({"signing_id":e.signing_id,"workflow_id":e.workflow_id,"seq":seq,"type":kind,"at":at,
        "actor":actor,"auth_method":auth,"document_hash":e.target.document_hash,"prev_hash":e.evidence.chain_hash,
        "state_hash":e.state_hash(),"details":details});
    let hash = sha(event.to_string().as_bytes());
    event["event_hash"] = json!(hash);
    db.execute(
        "INSERT INTO signing_events(signing_id,seq,entry) VALUES(?1,?2,?3)",
        params![e.signing_id.to_string(), seq, event.to_string()],
    )
    .map_err(db_error)?;
    e.evidence.count = seq;
    e.evidence.chain_hash = hash;
    Ok(())
}
pub fn events(db: &Connection, id: Id) -> Result<Vec<(u64, Value)>> {
    let mut stmt = db
        .prepare("SELECT seq,entry FROM signing_events WHERE signing_id=?1 ORDER BY seq")
        .map_err(db_error)?;
    let rows = stmt
        .query_map([id.to_string()], |r| {
            Ok((r.get::<_, u64>(0)?, r.get::<_, String>(1)?))
        })
        .map_err(db_error)?;
    // Keep the position even if an external edit destroyed the JSON. Verification
    // can then return a structured issue instead of losing the complete report.
    rows.map(|r| {
        let (seq, raw) = r.map_err(db_error)?;
        Ok((seq, serde_json::from_str(&raw).unwrap_or(Value::Null)))
    })
    .collect()
}
pub fn history(db: &Connection, id: Id) -> Result<Vec<Value>> {
    Ok(events(db, id)?.into_iter().map(|(_, e)| e).collect())
}
pub fn contains_signature(
    db: &Connection,
    signature: &str,
    e: &Envelope,
    actor: &str,
) -> Result<bool> {
    db.query_row(
        "SELECT 1 FROM signing_signatures WHERE id=?1 AND signing_id=?2 AND actor=?3",
        params![signature, e.signing_id.to_string(), actor],
        |_| Ok(()),
    )
    .optional()
    .map(|v| v.is_some())
    .map_err(db_error)
}
