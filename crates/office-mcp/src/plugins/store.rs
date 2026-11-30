use super::{CORE_NAMES, Plugins, REGISTER, UNREGISTER, log_rejection, manifest, read_manifest};
use crate::{
    actor::{Actor, human_id, kind},
    server::{failure, store_error},
};
use office_core::snapshot;
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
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
        db.pragma_update(None, "synchronous", "FULL")
            .map_err(db_error)?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(db_error)?;
        tx.execute_batch("CREATE TABLE IF NOT EXISTS plugins (
                id TEXT PRIMARY KEY, manifest TEXT, generation TEXT NOT NULL, source TEXT);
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
    let mut plugins = Plugins::default();
    if let Some(db) = open(root, false)? {
        let mut stmt = db.prepare("SELECT manifest,source IS NOT NULL FROM plugins WHERE manifest IS NOT NULL ORDER BY id")
            .map_err(db_error)?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?)))
            .map_err(db_error)?;
        for row in rows {
            let (raw, bundled) = row.map_err(db_error)?;
            plugins
                .add(serde_json::from_str(&raw).map_err(db_error)?, bundled)
                .map_err(|e| rejected(e, None))?;
        }
    }
    Ok(plugins)
}

fn audit(db: &Connection, actor: &Actor, method: &str, args: &Value, result: &Value) -> Result<()> {
    let id = result
        .get("plugin_id")
        .or(result["error"]["details"].get("plugin_id"))
        .or(args.get("plugin_id"));
    let entry = json!({"timestamp":now().to_rfc3339(),"actor":{"id":actor.id,"kind":kind(&actor.id)},
        "tool":method,"plugin_id":id,"ok":result["ok"],"status":result["error"]["code"].as_str().unwrap_or("success"),
        "confirmed":method==UNREGISTER && result["ok"]==true, "arguments":{"sha256":snapshot::digest(args.to_string().as_bytes())}});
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
    plugin_id: String,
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
    let id = raw["plugin_id"].as_str();
    let (version, tools) =
        manifest::compile(raw.clone(), &CORE_NAMES, false).map_err(|e| rejected(e, id))?;
    let generation = Uuid::new_v4().to_string();
    let inserted = db.execute("INSERT INTO plugins(id,manifest,generation,source) VALUES(?1,?2,?3,NULL)
        ON CONFLICT(id) DO UPDATE SET manifest=excluded.manifest,generation=excluded.generation,source=NULL
        WHERE plugins.manifest IS NULL", params![id,raw.to_string(),generation]).map_err(db_error)?;
    if inserted == 0 {
        return Err(rejected(
            manifest::Rejection::new("duplicate_plugin", "この plugin_id は登録済みです。"),
            id,
        ));
    }
    Ok(json!({"ok":true,"plugin_id":id,"version":version,"tools":tools.keys().collect::<Vec<_>>()}))
}

fn unregister(db: &Connection, actor: &Actor, args: Value) -> Result<Value> {
    let Unregister {
        plugin_id: id,
        confirmation_token,
    } = serde_json::from_value(args).map_err(invalid_args)?;
    let target = db
        .query_row(
            "SELECT manifest,generation FROM plugins WHERE id=?1 AND manifest IS NOT NULL",
            [&id],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )
        .optional()
        .map_err(db_error)?;
    let (raw, generation) = target.ok_or_else(|| {
        failure(
            "not_found",
            "登録済みプラグインがありません。",
            json!({"plugin_id":id}),
        )
    })?;
    let binding = snapshot::digest(
        json!([UNREGISTER, actor.id, id, generation])
            .to_string()
            .as_bytes(),
    );
    let now = now().timestamp_millis();
    let Some(token) = confirmation_token else {
        let (token, expires) =
            snapshot::issue_confirmation(db, &id, &binding, &Uuid::new_v4().to_string(), now)
                .map_err(store_error)?;
        let manifest: Value = serde_json::from_str(&raw).map_err(db_error)?;
        let names: Vec<_> = manifest["tools"]
            .as_array()
            .ok_or_else(|| db_error("登録済みのツール一覧の形式が不正です。"))?
            .iter()
            .map(|t| &t["name"])
            .collect();
        let mut reply = failure(
            "confirmation_required",
            "プラグインの公開解除には確認が必要です。",
            json!({"plugin_id":id}),
        );
        reply["status"] = json!("confirmation_required");
        reply["confirmation_token"] = json!(token);
        reply["expires_in"] = json!((expires - now + 999) / 1000);
        reply["summary"] = json!("このプラグインのツールをすべて公開解除します。");
        reply["diff"] = json!({"plugin_id":id,"before":names,"after":[]});
        return Ok(reply);
    };
    if !snapshot::matches_confirmation(db, &id, &binding, &token, now).map_err(store_error)? {
        return Err(failure(
            "confirmation_mismatch",
            "確認した登録・主体・期限が一致しません。",
            json!({"plugin_id":id}),
        ));
    }
    // Retain a legacy source marker so its unchanged file cannot silently
    // re-enable the plugin on the next human connection.
    db.execute("UPDATE plugins SET manifest=NULL WHERE id=?1", [&id])
        .map_err(db_error)?;
    db.execute("DELETE FROM confirmations WHERE file=?1", [&id])
        .map_err(db_error)?;
    Ok(json!({"ok":true,"plugin_id":id,"status":"unregistered"}))
}

pub fn manage(root: &Path, actor: &Actor, method: &str, args: Value) -> Result<Value> {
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
    let previous = tx
        .prepare("SELECT id,source FROM plugins WHERE source IS NOT NULL")
        .map_err(db_error)?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(db_error)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(db_error)?;
    for (id, source) in previous {
        if !present.contains(&source) {
            tx.execute("DELETE FROM plugins WHERE id=?1", [&id])
                .map_err(db_error)?;
            audit(
                &tx,
                actor,
                "bundled/remove",
                &json!({"source":source}),
                &json!({"ok":true,"plugin_id":id}),
            )?;
        }
    }
    for (path, id, raw) in accepted {
        let source = path.file_name().unwrap().to_string_lossy();
        let previous = tx
            .query_row(
                "SELECT source,manifest FROM plugins WHERE id=?1",
                [&id],
                |r| {
                    Ok((
                        r.get::<_, Option<String>>(0)?,
                        r.get::<_, Option<String>>(1)?,
                    ))
                },
            )
            .optional()
            .map_err(db_error)?;
        let raw = raw.to_string();
        if let Some((old_file, old_manifest)) = previous {
            if old_file.as_deref() != Some(source.as_ref()) {
                log_rejection(
                    &path,
                    Some(&id),
                    manifest::Rejection::new("duplicate_plugin", "この plugin_id は登録済みです。"),
                );
                continue;
            }
            if old_manifest.is_none() || old_manifest.as_deref() == Some(&raw) {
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
