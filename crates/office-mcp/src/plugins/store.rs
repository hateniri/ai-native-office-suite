use super::{
    CORE_NAMES, Plugins, QuarantinedPlugin, REGISTER, UNREGISTER, log_rejection, manifest,
    read_manifest,
    row::{SELECT, StoredRow},
};
use crate::{
    actor::{Actor, human_id, kind},
    server::{failure, store_error},
};
use office_core::snapshot;
use rusqlite::{
    Connection, OpenFlags, OptionalExtension, TransactionBehavior, params, types::Value as SqlValue,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, btree_map::Entry},
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};
use uuid::Uuid;

type Result<T> = std::result::Result<T, Value>;
const DB: &str = ".office-plugin-registry.sqlite3";

fn now() -> chrono::DateTime<chrono::Utc> {
    std::time::SystemTime::now().into()
}

fn db_error(e: impl std::fmt::Display) -> Value {
    failure("validation_failed", e, json!({"reason":"registry_storage"}))
}

fn open(root: &Path, write: bool) -> Result<Option<Connection>> {
    let path = root.join(DB);
    let mut flags = OpenFlags::SQLITE_OPEN_NOFOLLOW;
    if write {
        let mut options = fs::OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        if let Err(e) = options.open(&path)
            && e.kind() != ErrorKind::AlreadyExists
        {
            return Err(db_error(e));
        }
        flags |= OpenFlags::SQLITE_OPEN_READ_WRITE;
    } else {
        flags |= OpenFlags::SQLITE_OPEN_READ_ONLY;
    }
    match path.symlink_metadata() {
        Err(e) if !write && e.kind() == ErrorKind::NotFound => return Ok(None),
        Ok(m) if m.is_file() => {}
        _ => return Err(db_error("登録簿には通常のファイルが必要です。")),
    }
    let mut db = Connection::open_with_flags(path, flags).map_err(db_error)?;
    if write {
        // Allow a competing writer to finish its durable commit before checking plugin IDs.
        db.busy_timeout(std::time::Duration::from_secs(30))
            .map_err(db_error)?;
        db.pragma_update(None, "synchronous", "FULL")
            .map_err(db_error)?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(db_error)?;
        tx.execute_batch("CREATE TABLE IF NOT EXISTS plugins (
                id TEXT PRIMARY KEY, manifest TEXT, generation TEXT NOT NULL, source TEXT);
            CREATE INDEX IF NOT EXISTS plugin_id_nocase ON plugins(id COLLATE NOCASE);
            CREATE UNIQUE INDEX IF NOT EXISTS bundled_file ON plugins(source) WHERE source IS NOT NULL;
            CREATE TABLE IF NOT EXISTS audit (seq INTEGER PRIMARY KEY, file TEXT NOT NULL, entry TEXT NOT NULL);
            CREATE TRIGGER IF NOT EXISTS no_audit_update BEFORE UPDATE ON audit BEGIN SELECT RAISE(ABORT,'append only'); END;
            CREATE TRIGGER IF NOT EXISTS no_audit_delete BEFORE DELETE ON audit BEGIN SELECT RAISE(ABORT,'append only'); END;")
            .map_err(db_error)?;
        snapshot::initialize_request_storage(&tx).map_err(store_error)?;
        tx.commit().map_err(db_error)?;
    } else if !db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE name='plugins' AND type='table')",
            [],
            |row| row.get::<_, bool>(0),
        )
        .map_err(db_error)?
    {
        // Another process may have just created the private file.
        return Ok(None);
    }
    Ok(Some(db))
}

fn rejected(e: manifest::Rejection, id: Option<&str>) -> Value {
    failure(
        "validation_failed",
        &e.message,
        json!({"reason":e.code,"plugin_id":id,"tool":e.tool,"issues":[{"location":"/manifest","reason":e.message,"code":e.code}]}),
    )
}

pub fn published(root: &Path) -> Result<Plugins> {
    match open(root, false)? {
        Some(db) => read_publication(&db, None),
        None => Ok(Plugins::default()),
    }
}

fn duplicate_plugin() -> manifest::Rejection {
    manifest::Rejection::new(
        "duplicate_plugin",
        "この plugin_id は登録済みです（英字の大小は区別しません）。",
    )
}

fn compile_stored(
    id: &str,
    bytes: &[u8],
    bundled: bool,
) -> std::result::Result<manifest::CompiledManifest, manifest::Rejection> {
    let raw =
        serde_json::from_slice(bytes).map_err(|e| manifest::Rejection::new("invalid_json", e))?;
    let compiled = manifest::compile(raw, &CORE_NAMES, bundled)?;
    if compiled.id != id {
        return Err(manifest::Rejection::new(
            "stored_id_mismatch",
            "保存IDとマニフェストの plugin_id が一致しません。",
        ));
    }
    Ok(compiled)
}

// A single SELECT gives a consistent snapshot. Legacy case variants stay on disk.
// The first valid ID in binary order wins regardless of insertion order.
fn read_publication(db: &Connection, family: Option<&str>) -> Result<Plugins> {
    let mut stmt = db.prepare(&format!("{SELECT}
        WHERE manifest IS NOT NULL AND (?1 IS NULL OR id=?1 COLLATE NOCASE) ORDER BY id COLLATE BINARY,rowid"))
        .map_err(db_error)?;
    let mut rows = stmt.query([family]).map_err(db_error)?;
    let mut plugins = Plugins::default();
    let mut owners = BTreeMap::<String, String>::new();
    while let Some(row) = rows.next().map_err(db_error)? {
        let stored = StoredRow::read(row).map_err(db_error)?;
        let fields = match stored.decode() {
            Ok(fields) => fields,
            Err(error) => {
                plugins.quarantined.push(stored.quarantine(error));
                continue;
            }
        };
        let id = fields.id;
        let bytes = fields.manifest.expect("SELECT excludes removed rows");
        let (rejection, conflicts_with) = match compile_stored(id, bytes, fields.source.is_some()) {
            Err(e) => (e, None),
            Ok(compiled) => match owners.entry(id.to_ascii_lowercase()) {
                Entry::Vacant(entry) => {
                    entry.insert(id.to_owned());
                    plugins.add(compiled);
                    continue;
                }
                Entry::Occupied(entry) => (duplicate_plugin(), Some(entry.get().clone())),
            },
        };
        plugins.quarantined.push(QuarantinedPlugin {
            plugin_id: Some(id.to_owned()),
            row_ref: None,
            column: None,
            rejection,
            conflicts_with,
        });
    }
    Ok(plugins)
}

// Both write paths hold BEGIN IMMEDIATE. Exact IDs keep their existing
// replacement rules; a removed bundled source also retains its case variant guard.
fn has_case_variant(db: &Connection, id: &str, source: Option<&str>) -> Result<bool> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM plugins WHERE id=?1 COLLATE NOCASE
        AND id<>?1 COLLATE BINARY AND (manifest IS NOT NULL OR source=?2))",
        params![id, source],
        |r| r.get(0),
    )
    .map_err(db_error)
}

fn audit(db: &Connection, actor: &Actor, method: &str, args: &Value, result: &Value) -> Result<()> {
    let id = result
        .get("plugin_id")
        .or(result["quarantine"].get("plugin_id"))
        .or(result["error"]["details"].get("plugin_id"))
        .or(args.get("plugin_id"));
    let mut entry = json!({"timestamp":now().to_rfc3339(),"actor":{"id":actor.id,"kind":kind(&actor.id)},
        "tool":method,"plugin_id":id,"ok":result["ok"],"status":result["error"]["code"].as_str().unwrap_or("success"),
        "confirmed":method==UNREGISTER && result["ok"]==true, "arguments":{"sha256":snapshot::digest(args.to_string().as_bytes())}});
    if let Some(reference) = result
        .get("row_ref")
        .or(result["error"]["details"].get("row_ref"))
        .or(args.get("row_ref"))
        .and_then(Value::as_str)
        .filter(|s| referenced_rowid(s).is_some())
    {
        entry["row_ref"] = json!(reference);
    }
    snapshot::append_audit(db, "plugin_registry", &entry).map_err(|e| {
        let error = store_error(e);
        eprintln!(
            "{}",
            json!({"event":"plugin_registry_audit_unavailable","actor":entry["actor"],
            "tool":method,"plugin_id":id,"ok":false,"message":error["error"]["message"]})
        );
        error
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Register {
    manifest: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Unregister {
    plugin_id: Option<String>,
    row_ref: Option<String>,
    confirmation_token: Option<String>,
}

fn invalid_args(e: impl ToString) -> Value {
    failure(
        "validation_failed",
        e,
        json!({"reason":"invalid_arguments"}),
    )
}

fn register(db: &Connection, root: &Path, args: Value) -> Result<Value> {
    let Register { manifest: file } = serde_json::from_value(args).map_err(invalid_args)?;
    let path = Path::new(&file);
    if path.file_name().and_then(|s| s.to_str()) != Some(file.as_str())
        || file.contains(['/', '\\', ':'])
        || path.extension().is_none_or(|s| s != "json")
        || file.starts_with('.')
    {
        return Err(invalid_args(
            "ローカル受け入れディレクトリ内の JSON ファイル名を指定してください。",
        ));
    }
    let raw = read_manifest(&root.join(".office-plugin-inbox").join(file))
        .map_err(|e| rejected(e, None))?;
    let manifest = manifest::compile(raw.clone(), &CORE_NAMES, false)
        .map_err(|e| rejected(e, raw["plugin_id"].as_str()))?;
    let id = &manifest.id;
    if has_case_variant(db, id, None)? {
        return Err(rejected(duplicate_plugin(), Some(id)));
    }
    let generation = Uuid::new_v4().to_string();
    #[cfg(all(feature = "stress-hooks", debug_assertions))]
    office_core::stress_hooks::reach("plugin-checked");
    let inserted = db.execute("INSERT INTO plugins(id,manifest,generation,source) VALUES(?1,?2,?3,NULL)
        ON CONFLICT(id) DO UPDATE SET manifest=excluded.manifest,generation=excluded.generation,source=NULL
        WHERE plugins.manifest IS NULL", params![id,raw.to_string(),generation]).map_err(db_error)?;
    if inserted == 0 {
        return Err(rejected(duplicate_plugin(), Some(id)));
    }
    Ok(
        json!({"ok":true,"plugin_id":id,"version":manifest.version,"tools":manifest.tools.keys().collect::<Vec<_>>()}),
    )
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum RemovalTarget {
    PluginId(String),
    RowRef(String),
}

fn referenced_rowid(reference: &str) -> Option<i64> {
    let (number, hash) = reference.split_once(':')?;
    if number.len() > 20
        || hash.len() != 64
        || !hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    {
        return None;
    }
    let rowid: i64 = number.parse().ok()?;
    (number == rowid.to_string()).then_some(rowid)
}

impl RemovalTarget {
    fn lookup(&self) -> Result<(&'static str, SqlValue)> {
        match self {
            Self::PluginId(id) => Ok(("id", SqlValue::Text(id.clone()))),
            Self::RowRef(reference) => {
                let rowid = referenced_rowid(reference).ok_or_else(|| {
                    invalid_args("隔離一覧に表示された row_ref を指定してください。")
                })?;
                Ok(("rowid", SqlValue::Integer(rowid)))
            }
        }
    }
}

struct Removal {
    rowid: i64,
    key: String,
    binding: String,
    quarantine: Option<QuarantinedPlugin>,
    before: Vec<String>,
    successor: Option<String>,
}

/// Resolve and validate the exact target under the same write transaction as confirmation.
fn prepare_removal(
    db: &Connection,
    actor: &Actor,
    target: &RemovalTarget,
    preview: bool,
) -> Result<Removal> {
    let (column, value) = target.lookup()?;
    let mut stmt = db
        .prepare(&format!(
            "{SELECT} WHERE {column}=?1 AND manifest IS NOT NULL"
        ))
        .map_err(db_error)?;
    let mut rows = stmt.query([value]).map_err(db_error)?;
    let missing = || {
        if matches!(target, RemovalTarget::RowRef(_)) && !preview {
            failure(
                "confirmation_mismatch",
                "確認した保存行が変わりました。",
                json!(target),
            )
        } else {
            failure("not_found", "指定された登録がありません。", json!(target))
        }
    };
    let row = rows.next().map_err(db_error)?.ok_or_else(missing)?;
    let stored = StoredRow::read(row).map_err(db_error)?;
    let fields = match stored.decode() {
        Err(error) => {
            let quarantine = stored.quarantine(error);
            if let RemovalTarget::RowRef(reference) = target
                && quarantine.row_ref.as_ref() != Some(reference)
            {
                return Err(missing());
            }
            let reference = quarantine
                .row_ref
                .as_deref()
                .expect("unreadable column has a row reference");
            let identity = json!([UNREGISTER, actor.id, target, reference]);
            return Ok(Removal {
                rowid: stored.rowid,
                key: format!("row:{reference}"),
                binding: snapshot::digest(identity.to_string().as_bytes()),
                quarantine: Some(quarantine),
                before: vec![],
                successor: None,
            });
        }
        Ok(_) if matches!(target, RemovalTarget::RowRef(_)) => return Err(missing()),
        Ok(fields) => fields,
    };
    let id = fields.id;
    let family = read_publication(db, Some(id))?;
    let successor = family
        .quarantined
        .iter()
        .find(|q| q.conflicts_with.as_deref() == Some(id))
        .and_then(|q| q.plugin_id.clone());
    let quarantine = family
        .quarantined
        .into_iter()
        .find(|q| q.plugin_id.as_deref() == Some(id));
    let mut identity = json!([UNREGISTER, actor.id, id, fields.generation]);
    if quarantine.is_some() || successor.is_some() {
        identity = json!([identity, quarantine, successor]);
    }
    let mut before = Vec::new();
    if preview && quarantine.is_none() {
        // Keep the declaration order in the existing removal preview.
        let raw: Value =
            serde_json::from_slice(fields.manifest.expect("SELECT excludes removed rows"))
                .map_err(db_error)?;
        before = raw["tools"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| t["name"].as_str().map(str::to_owned))
            .collect();
    }
    Ok(Removal {
        rowid: stored.rowid,
        // Keep valid IDs' existing tokens and separate arbitrary stored text from row keys.
        key: if id.contains(':') {
            format!("id:{id}")
        } else {
            id.to_owned()
        },
        binding: snapshot::digest(identity.to_string().as_bytes()),
        quarantine,
        before,
        successor,
    })
}

fn unregister(db: &Connection, actor: &Actor, args: Value) -> Result<Value> {
    let Unregister {
        plugin_id,
        row_ref,
        confirmation_token,
    } = serde_json::from_value(args).map_err(invalid_args)?;
    let target = match (plugin_id, row_ref) {
        (Some(id), None) => RemovalTarget::PluginId(id),
        (None, Some(reference)) => RemovalTarget::RowRef(reference),
        _ => {
            return Err(invalid_args(
                "plugin_id または row_ref のどちらか一方を指定してください。",
            ));
        }
    };
    let removal = prepare_removal(db, actor, &target, confirmation_token.is_none())?;
    let mut details = json!(target);
    if let Some(reference) = removal.quarantine.as_ref().and_then(|q| q.row_ref.as_ref()) {
        details["row_ref"] = json!(reference);
    }
    let now = now().timestamp_millis();
    let Some(token) = confirmation_token else {
        let (token, expires) = snapshot::issue_confirmation(
            db,
            &removal.key,
            &removal.binding,
            &Uuid::new_v4().to_string(),
            now,
        )
        .map_err(store_error)?;
        let mut reply = failure(
            "confirmation_required",
            "プラグインの公開解除には確認が必要です。",
            details.clone(),
        );
        reply["status"] = json!("confirmation_required");
        reply["confirmation_token"] = json!(token);
        reply["expires_in"] = json!((expires - now + 999) / 1000);
        reply["diff"] = details;
        reply["diff"]["before"] = json!(removal.before);
        reply["diff"]["after"] = json!([]);
        if let Some(q) = removal.quarantine {
            reply["summary"] = json!("隔離中のプラグインの登録を解除します。");
            reply["quarantine"] = json!(q);
        } else {
            reply["summary"] = json!("このプラグインのツールをすべて公開解除します。");
        }
        if let Some(next) = removal.successor {
            reply["diff"]["becomes_public"] = json!(next);
        }
        return Ok(reply);
    };
    if let Some(q) = removal.quarantine {
        details["plugin_id"] = json!(q.plugin_id);
    }
    if !snapshot::matches_confirmation(db, &removal.key, &removal.binding, &token, now)
        .map_err(store_error)?
    {
        return Err(failure(
            "confirmation_mismatch",
            "確認した登録・主体・期限が一致しません。",
            details,
        ));
    }
    // Retain the bundled source marker and the original, possibly non-text ID.
    let changed = db
        .execute(
            "UPDATE plugins SET manifest=NULL WHERE rowid=?1",
            [removal.rowid],
        )
        .map_err(db_error)?;
    if changed != 1 {
        return Err(db_error("対象行の解除を保存できませんでした。"));
    }
    db.execute("DELETE FROM confirmations WHERE file=?1", [&removal.key])
        .map_err(db_error)?;
    details["ok"] = json!(true);
    details["status"] = json!("unregistered");
    Ok(details)
}

pub fn manage(root: &Path, actor: &Actor, method: &str, args: Value) -> Result<Value> {
    #[cfg(all(feature = "stress-hooks", debug_assertions))]
    office_core::stress_hooks::reach("plugin-enter");
    let mut db = open(root, true)?.expect("write creates the registry");
    let mut tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let reply = if !human_id(&actor.id) {
        failure(
            "permission_denied",
            "登録と解除には人間の接続が必要です。",
            json!({}),
        )
    } else {
        let change = tx.savepoint().map_err(db_error)?;
        let result = if method == REGISTER {
            register(&change, root, args.clone())
        } else {
            unregister(&change, actor, args.clone())
        };
        match result {
            Ok(value) => {
                change.commit().map_err(db_error)?;
                value
            }
            Err(error) => {
                change.finish().map_err(db_error)?;
                error
            }
        }
    };
    audit(&tx, actor, method, &args, &reply)?;
    tx.commit().map_err(db_error)?;
    Ok(reply)
}

/// A human startup imports the original trusted, host-implemented manifest
/// format. Other principals only observe the last published snapshot.
pub(super) fn sync_bundled(
    root: &Path,
    actor: &Actor,
    present: &BTreeSet<String>,
    accepted: Vec<(PathBuf, String, Value)>,
) -> Result<()> {
    if accepted.is_empty() {
        let Some(db) = open(root, false)? else {
            return Ok(());
        };
        if !db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM plugins WHERE source IS NOT NULL)",
                [],
                |r| r.get::<_, bool>(0),
            )
            .map_err(db_error)?
        {
            return Ok(());
        }
    }
    let mut db = open(root, true)?.expect("write creates the registry");
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let mut protected_ids = BTreeSet::new();
    let mut protected_files = BTreeSet::new();
    let mut missing = Vec::new();
    {
        let mut stmt = tx
            .prepare(&format!("{SELECT} WHERE source IS NOT NULL"))
            .map_err(db_error)?;
        let mut rows = stmt.query([]).map_err(db_error)?;
        while let Some(row) = rows.next().map_err(db_error)? {
            let stored = StoredRow::read(row).map_err(db_error)?;
            match stored.decode() {
                Ok(fields) => {
                    let source = fields.source.expect("SELECT excludes NULL sources");
                    if !present.contains(source) {
                        missing.push((
                            stored.rowid,
                            source.to_owned(),
                            json!({"ok":true,"plugin_id":fields.id}),
                        ));
                    }
                }
                Err(error) => {
                    let source = stored
                        .source
                        .as_bytes()
                        .ok()
                        .and_then(|s| std::str::from_utf8(s).ok());
                    if let Some(source) = source {
                        if stored.removed() && !present.contains(source) {
                            let q = stored.quarantine(error);
                            missing.push((
                                stored.rowid,
                                source.to_owned(),
                                json!({"ok":true,"plugin_id":q.plugin_id,"row_ref":q.row_ref}),
                            ));
                            continue;
                        }
                        protected_files.insert(source.to_owned());
                    }
                    if let Ok(id) = stored.id.as_str() {
                        protected_ids.insert(id.to_owned());
                    }
                }
            }
        }
    }
    for (rowid, source, result) in missing {
        tx.execute("DELETE FROM plugins WHERE rowid=?1", [rowid])
            .map_err(db_error)?;
        audit(
            &tx,
            actor,
            "bundled/remove",
            &json!({"source":source}),
            &result,
        )?;
    }
    for (path, id, raw) in accepted {
        let source = path.file_name().unwrap().to_string_lossy();
        if protected_ids.contains(&id) || protected_files.contains(source.as_ref()) {
            log_rejection(
                &path,
                Some(&id),
                manifest::Rejection::new(
                    "unreadable_column",
                    "登録簿の列を読み取れないため、この同梱ファイルの反映を保留しました。",
                ),
            );
            continue;
        }
        if has_case_variant(&tx, &id, Some(&source))? {
            log_rejection(&path, Some(&id), duplicate_plugin());
            continue;
        }
        let previous = tx
            .query_row(
                "SELECT source,CAST(manifest AS BLOB) FROM plugins WHERE id=?1",
                [&id],
                |r| {
                    Ok((
                        r.get::<_, Option<String>>(0)?,
                        r.get::<_, Option<Vec<u8>>>(1)?,
                    ))
                },
            )
            .optional()
            .map_err(db_error)?;
        let raw = raw.to_string();
        if let Some((old_file, old_manifest)) = previous {
            if old_file.as_deref() != Some(source.as_ref()) {
                log_rejection(&path, Some(&id), duplicate_plugin());
                continue;
            }
            if old_manifest.is_none() || old_manifest.as_deref() == Some(raw.as_bytes()) {
                continue;
            }
        }
        // Changing the ID inside a deployed file replaces its previous plugin.
        // Do this only after the new definition and its ID were accepted.
        let replaced = tx
            .query_row(
                "DELETE FROM plugins WHERE source=?1 AND id<>?2 RETURNING id",
                params![source, id],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(db_error)?;
        if let Some(old_id) = replaced {
            audit(
                &tx,
                actor,
                "bundled/remove",
                &json!({"source":source}),
                &json!({"ok":true,"plugin_id":old_id}),
            )?;
        }
        tx.execute("INSERT INTO plugins(id,manifest,generation,source) VALUES(?1,?2,?3,?4)
            ON CONFLICT(id) DO UPDATE SET manifest=excluded.manifest,generation=excluded.generation",
            params![id,raw,Uuid::new_v4().to_string(),source]).map_err(db_error)?;
        audit(
            &tx,
            actor,
            "bundled/publish",
            &json!({"source":source}),
            &json!({"ok":true,"plugin_id":id}),
        )?;
    }
    tx.commit().map_err(db_error)
}
