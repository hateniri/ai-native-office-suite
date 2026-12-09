use super::{Error, Pack, Result};
use crate::snapshot::digest;
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
use serde_json::{Value, json};
use std::{
    cmp::Ordering,
    fs::OpenOptions,
    io,
    path::{Path, PathBuf},
    time::Duration,
};

const FILE: &str = ".office-packs.sqlite3";
const ACTIVE: &str = "SELECT p.id,p.version,p.revision,p.archive,v.fingerprint FROM packs p
    LEFT JOIN pack_versions v ON p.id=v.id AND p.version=v.version AND p.revision=v.revision";
fn db_error(e: rusqlite::Error) -> Error {
    Error::at(FILE, e)
}

pub struct Registry {
    path: PathBuf,
}
pub struct Registered {
    pub pack: Pack,
    pub revision: u64,
}

fn compare(a: &str, b: &str) -> Ordering {
    a.split('.')
        .map(|s| (s.len(), s))
        .cmp(b.split('.').map(|s| (s.len(), s)))
}
// Identity compares JSON values. Keep all significant decimal digits, even
// beyond f64, and compare exponents without expanding powers of ten.
fn fingerprint(manifest: &Value) -> String {
    fn numbers(value: &mut Value) {
        match value {
            Value::Array(items) => items.iter_mut().for_each(numbers),
            Value::Object(map) => map.values_mut().for_each(numbers),
            Value::Number(n) => {
                let spelling = n.to_string();
                let (coefficient, exponent) =
                    spelling.split_once(['e', 'E']).unwrap_or((&spelling, "0"));
                let fraction = coefficient.split_once('.').map_or(0, |(_, s)| s.len());
                let sign = if coefficient.starts_with('-') {
                    "-"
                } else {
                    ""
                };
                let digits = coefficient.trim_start_matches('-').replace('.', "");
                let significant = digits.trim_start_matches('0').trim_end_matches('0');
                if significant.is_empty() {
                    *n = 0.into();
                } else {
                    let trailing = digits.len() - digits.trim_end_matches('0').len();
                    let scale = exponent
                        .parse::<num_bigint::BigInt>()
                        .expect("valid JSON exponent")
                        + trailing
                        - fraction;
                    *n = format!("{sign}{significant}e{scale}")
                        .parse()
                        .expect("valid decimal");
                }
            }
            _ => (),
        }
    }
    let mut canonical = manifest.clone();
    canonical.sort_all_objects();
    numbers(&mut canonical);
    digest(canonical.to_string().as_bytes())
}

impl Registry {
    pub fn new(workspace: &Path) -> Self {
        Self {
            path: workspace.join(FILE),
        }
    }

    fn open(&self, write: bool) -> Result<Option<Connection>> {
        let flags = if write {
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            match options.open(&self.path) {
                Ok(_) => (),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
                Err(e) => return Err(Error::at(FILE, e)),
            }
            OpenFlags::SQLITE_OPEN_READ_WRITE
        } else {
            match self.path.symlink_metadata() {
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
                Err(e) => return Err(Error::at(FILE, e)),
                _ => (),
            }
            OpenFlags::SQLITE_OPEN_READ_ONLY
        };
        if !self
            .path
            .symlink_metadata()
            .map_err(|e| Error::at(FILE, e))?
            .is_file()
        {
            return Err(Error::at(FILE, "通常ファイルが必要です。"));
        }
        let db = Connection::open_with_flags(&self.path, flags | OpenFlags::SQLITE_OPEN_NOFOLLOW)
            .map_err(db_error)?;
        db.busy_timeout(Duration::from_secs(10)).map_err(db_error)?;
        if write {
            db.execute_batch("PRAGMA synchronous=FULL;
                BEGIN IMMEDIATE;
                CREATE TABLE IF NOT EXISTS packs (id TEXT PRIMARY KEY, version TEXT NOT NULL, revision INTEGER NOT NULL, archive BLOB NOT NULL);
                CREATE TABLE IF NOT EXISTS pack_versions (id TEXT NOT NULL, version TEXT NOT NULL, fingerprint TEXT NOT NULL, revision INTEGER NOT NULL, PRIMARY KEY(id,version));
                COMMIT;").map_err(db_error)?;
        } else if !db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='packs')",
                [],
                |r| r.get::<_, bool>(0),
            )
            .map_err(db_error)?
        {
            return Ok(None);
        }
        Ok(Some(db))
    }
    /// Parsing, schema and complete inventory/content validation precede all
    /// persistent writes. A single BLOB is the active immutable distribution.
    pub fn import(&self, filename: &str, bytes: &[u8]) -> Result<Value> {
        let pack = Pack::read(filename, bytes)?;
        let id = pack.id();
        let version = pack.version();
        // Every exact payload digest is already in the verified manifest.
        // Object key order, whitespace and ZIP compression are immaterial.
        let fingerprint = fingerprint(pack.manifest());
        let mut db = self.open(true)?.unwrap();
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(db_error)?;
        let previous: Option<String> = tx
            .query_row(
                "SELECT fingerprint FROM pack_versions WHERE id=? AND version=?",
                [id, version],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_error)?;
        if previous.as_ref().is_some_and(|v| v != &fingerprint) {
            return Err(Error::at(
                "manifest.json/version",
                "同じ配布版に異なる内容は登録できません。",
            ));
        }
        let current: Option<(String, u64)> = tx
            .query_row("SELECT version,revision FROM packs WHERE id=?", [id], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()
            .map_err(db_error)?;
        let revision = match current {
            None => tx
                .query_row(
                    "SELECT COALESCE(MAX(revision),0)+1 FROM pack_versions WHERE id=?",
                    [id],
                    |r| r.get(0),
                )
                .map_err(db_error)?,
            Some((v, r)) => match compare(version, &v) {
                Ordering::Less => {
                    return Err(Error::at(
                        "manifest.json/version",
                        "旧版へは自動的に切り替えません。",
                    ));
                }
                Ordering::Equal => {
                    // Keep the first distribution's original ZIP when still valid.
                    // A validated resend can also repair a damaged stored copy.
                    let mut stmt = tx
                        .prepare(&format!("{ACTIVE} WHERE p.id=?"))
                        .map_err(db_error)?;
                    let mut rows = stmt.query([id]).map_err(db_error)?;
                    if let Some(row) = rows.next().map_err(db_error)?
                        && read(row).is_ok()
                    {
                        return Ok(pack.details(r));
                    }
                    r
                }
                Ordering::Greater => r + 1,
            },
        };
        tx.execute(
            "INSERT INTO pack_versions VALUES(?,?,?,?) ON CONFLICT(id,version) DO UPDATE SET revision=excluded.revision",
            params![id, version, fingerprint, revision],
        )
        .map_err(db_error)?;
        tx.execute(
            "INSERT OR REPLACE INTO packs VALUES(?,?,?,?)",
            params![id, version, revision, bytes],
        )
        .map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        Ok(pack.details(revision))
    }
    pub fn list(&self) -> Result<Vec<Value>> {
        let Some(db) = self.open(false)? else {
            return Ok(Vec::new());
        };
        let mut stmt = db
            .prepare(&format!("{ACTIVE} ORDER BY p.id"))
            .map_err(db_error)?;
        let mut rows = stmt.query([]).map_err(db_error)?;
        let mut items = Vec::new();
        while let Some(row) = rows.next().map_err(db_error)? {
            items.push(match read(row) {
                Ok(r) => r.pack.details(r.revision),
                Err(error) => json!({
                    "pack_id": row.get::<_, String>(0).ok(),
                    "status": "corrupt",
                    "reason": error.to_string(),
                    "templates": [],
                }),
            });
        }
        Ok(items)
    }
    pub fn get(&self, id: &str) -> Result<Registered> {
        let missing = || Error::not_registered(id);
        let db = self.open(false)?.ok_or_else(missing)?;
        let mut stmt = db
            .prepare(&format!("{ACTIVE} WHERE p.id=?"))
            .map_err(db_error)?;
        let mut rows = stmt.query([id]).map_err(db_error)?;
        read(rows.next().map_err(db_error)?.ok_or_else(missing)?)
    }
    pub fn remove(&self, id: &str) -> Result<()> {
        if self.open(false)?.is_none() {
            return Err(Error::not_registered(id));
        }
        let db = self.open(true)?.unwrap();
        let removed = db
            .execute("DELETE FROM packs WHERE id=?", [id])
            .map_err(db_error)?;
        if removed == 0 {
            return Err(Error::not_registered(id));
        }
        Ok(())
    }
}
fn read(row: &rusqlite::Row<'_>) -> Result<Registered> {
    let bytes = row
        .get_ref(3)
        .map_err(db_error)?
        .as_blob()
        .map_err(|e| Error::at(FILE, e))?;
    let pack = Pack::read("registered.choba-pack", bytes)?;
    if row.get::<_, String>(0).map_err(db_error)? != pack.id()
        || row.get::<_, String>(1).map_err(db_error)? != pack.version()
    {
        return Err(Error::at(FILE, "登録キーと配布物が一致しません。"));
    }
    let expected: Option<String> = row.get(4).map_err(db_error)?;
    if expected.as_deref() != Some(&fingerprint(pack.manifest())) {
        return Err(Error::at(
            FILE,
            "登録時の配布内容・リビジョンと一致しません。",
        ));
    }
    Ok(Registered {
        pack,
        revision: row.get(2).map_err(db_error)?,
    })
}
