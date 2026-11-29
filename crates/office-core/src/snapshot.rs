//! Local snapshot numbers, compare-and-replace and durable operation receipts.
//! A stable directory lock covers both the source rename and the metadata commit.
use crate::{Document, Format, content_hash, load};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fmt,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

pub const STATE_FILE: &str = ".office-state.sqlite3";
pub const CONFIRMATION_SECONDS: i64 = 600;
#[derive(Debug)]
pub enum Error {
    Conflict { current_revision: u64 },
    ReadOnly,
    Invalid(crate::LoadError),
    Other(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Conflict { .. } => write!(f, "保存前に文書が更新されました。"),
            Self::ReadOnly => write!(f, "この文書は読み取り専用です。"),
            Self::Invalid(e) => e.fmt(f),
            Self::Other(s) => f.write_str(s),
        }
    }
}
impl std::error::Error for Error {}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        if e.kind() == io::ErrorKind::PermissionDenied {
            Self::ReadOnly
        } else {
            Self::Other(e.to_string())
        }
    }
}
impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Self::Other(e.to_string())
    }
}
impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Self::Other(e.to_string())
    }
}
type Result<T> = std::result::Result<T, Error>;

pub fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
#[derive(Serialize, Deserialize)]
pub struct Receipt {
    pub actor: String,
    pub key: String,
    pub fingerprint: String,
    pub result: Value,
}
#[derive(Default, Serialize, Deserialize)]
pub struct OperationRecord {
    pub audit: Option<Value>,
    pub receipt: Option<Receipt>,
    pub trash: Option<Value>,
    pub confirmed_request: Option<String>,
}
#[derive(Serialize, Deserialize)]
struct Pending {
    revision: u64,
    raw: String,
    #[serde(flatten)]
    record: OperationRecord,
}

#[cfg(unix)]
fn directory_lock(parent: &Path) -> io::Result<File> {
    let f = File::open(parent)?;
    f.lock()?;
    Ok(f)
}
#[cfg(not(unix))]
fn directory_lock(parent: &Path) -> io::Result<File> {
    let name = format!(
        "office-dir-{}.lock",
        digest(parent.as_os_str().as_encoded_bytes())
    );
    let f = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(std::env::temp_dir().join(name))?;
    f.lock()?;
    Ok(f)
}
fn database(parent: &Path, track: bool) -> Result<Option<Connection>> {
    let path = parent.join(STATE_FILE);
    match path.symlink_metadata() {
        Ok(meta) if !meta.is_file() => {
            return Err(Error::Other(
                "スナップショット保管先が通常ファイルではありません。".into(),
            ));
        }
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound && !track => return Ok(None),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            options.open(&path)?;
        }
        Err(e) => return Err(e.into()),
    }
    let db = Connection::open(path)?;
    db.execute_batch("PRAGMA synchronous=FULL;
        CREATE TABLE IF NOT EXISTS snapshots (file TEXT PRIMARY KEY, rev INTEGER NOT NULL, raw TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS pending (file TEXT PRIMARY KEY, entry TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS receipts (file TEXT, actor TEXT, key TEXT, fingerprint TEXT, result TEXT, PRIMARY KEY(file,actor,key));
        CREATE TABLE IF NOT EXISTS confirmations (file TEXT NOT NULL, binding TEXT NOT NULL, token TEXT NOT NULL UNIQUE, expires INTEGER NOT NULL, PRIMARY KEY(file,binding));
        CREATE TABLE IF NOT EXISTS audit (seq INTEGER PRIMARY KEY, file TEXT NOT NULL, entry TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS trash (seq INTEGER PRIMARY KEY, file TEXT NOT NULL, revision INTEGER NOT NULL, removed TEXT NOT NULL);")?;
    Ok(Some(db))
}
fn finalize(db: &mut Connection, key: &str, p: &Pending) -> Result<()> {
    let tx = db.transaction()?;
    tx.execute(
        "INSERT OR REPLACE INTO snapshots VALUES (?1,?2,?3)",
        params![key, p.revision, p.raw],
    )?;
    if let Some(a) = &p.record.audit {
        tx.execute(
            "INSERT INTO audit(file,entry) VALUES (?1,?2)",
            params![key, a.to_string()],
        )?;
    }
    if let Some(r) = &p.record.receipt {
        tx.execute(
            "INSERT INTO receipts VALUES (?1,?2,?3,?4,?5)",
            params![key, r.actor, r.key, r.fingerprint, r.result.to_string()],
        )?;
    }
    if let Some(t) = &p.record.trash {
        tx.execute(
            "INSERT INTO trash(file,revision,removed) VALUES (?1,?2,?3)",
            params![key, p.revision, t.to_string()],
        )?;
    }
    if let Some(binding) = &p.record.confirmed_request {
        tx.execute(
            "DELETE FROM confirmations WHERE file=?1 AND binding=?2",
            params![key, binding],
        )?;
    }
    tx.execute("DELETE FROM pending WHERE file=?1", [key])?;
    tx.commit()?;
    Ok(())
}
pub struct Snapshot {
    _lock: File,
    path: PathBuf,
    db: Option<Connection>,
    key: String,
    pub bytes: Vec<u8>,
    pub document: Document,
    pub revision: u64,
    pub raw_hash: String,
    pub content_hash: String,
}
impl Snapshot {
    /// Register the first observed revision even for documents added after
    /// startup. A read-only directory can still be queried without a store.
    pub fn observe(path: &Path) -> Result<Self> {
        match Self::open(path, true) {
            Err(Error::ReadOnly) => Self::open(path, false),
            result => result,
        }
    }

    /// Tracking is enabled by MCP. Other clients join an existing store while
    /// retaining their standalone behavior in directories without one.
    pub fn open(path: &Path, track: bool) -> Result<Self> {
        let path = path.canonicalize()?;
        let parent = path
            .parent()
            .ok_or_else(|| Error::Other("ファイルを指定してください。".into()))?;
        let lock = directory_lock(parent)?;
        if !path.is_file() {
            return Err(Error::Other("通常のファイルを指定してください。".into()));
        }
        let bytes = fs::read(&path)?;
        let document = load(&bytes).map_err(Error::Invalid)?;
        if path
            .extension()
            .and_then(|s| s.to_str())
            .and_then(Format::from_extension)
            != Some(document.format())
        {
            return Err(Error::Other("拡張子と内容の形式が一致しません。".into()));
        }
        let canonical = format!(
            "sha256:{:x}",
            sha2::digest::Output::<Sha256>::from(
                content_hash(&document).map_err(|e| Error::Other(e.to_string()))?
            )
        );
        let raw_hash = digest(&bytes);
        // The number also advances when an external editor replaces a path
        // with another document ID. A stale path-based request must conflict.
        let key = digest(path.file_name().unwrap().as_encoded_bytes());
        let mut db = database(parent, track)?;
        let mut revision = 1;
        if let Some(db) = &mut db {
            let pending: Option<String> = db
                .query_row("SELECT entry FROM pending WHERE file=?1", [&key], |r| {
                    r.get(0)
                })
                .optional()?;
            if let Some(entry) = pending {
                let p: Pending = serde_json::from_str(&entry)?;
                if p.raw == raw_hash {
                    finalize(db, &key, &p)?;
                } else {
                    db.execute("DELETE FROM pending WHERE file=?1", [&key])?;
                }
            }
            let previous: Option<(u64, String)> = db
                .query_row("SELECT rev,raw FROM snapshots WHERE file=?1", [&key], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })
                .optional()?;
            revision = previous
                .as_ref()
                .map_or(1, |(r, h)| r + u64::from(h != &raw_hash));
            if previous.as_ref().is_none_or(|(_, h)| h != &raw_hash) {
                db.execute(
                    "INSERT OR REPLACE INTO snapshots VALUES (?1,?2,?3)",
                    params![key, revision, raw_hash],
                )?;
            }
        }
        Ok(Self {
            _lock: lock,
            path,
            db,
            key,
            bytes,
            document,
            revision,
            raw_hash,
            content_hash: canonical,
        })
    }
    pub fn replay(&self, actor: &str, key: &str) -> Result<Option<(String, Value)>> {
        let Some(db) = &self.db else { return Ok(None) };
        let value: Option<(String, String)> = db
            .query_row(
                "SELECT fingerprint,result FROM receipts WHERE file=?1 AND actor=?2 AND key=?3",
                params![self.key, actor, key],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        value
            .map(|(fp, v)| Ok((fp, serde_json::from_str(&v)?)))
            .transpose()
    }
    pub fn audit(&self, entry: &Value) -> Result<()> {
        if let Some(db) = &self.db {
            db.execute(
                "INSERT INTO audit(file,entry) VALUES (?1,?2)",
                params![self.key, entry.to_string()],
            )?;
        }
        Ok(())
    }
    pub fn issue_confirmation(
        &self,
        binding: &str,
        new_token: &str,
        now_ms: i64,
    ) -> Result<(String, i64)> {
        let db = self.db.as_ref().ok_or(Error::ReadOnly)?;
        db.execute("DELETE FROM confirmations WHERE expires<=?1", [now_ms])?;
        db.execute(
            "INSERT INTO confirmations VALUES (?1,?2,?3,?4) ON CONFLICT(file,binding) DO NOTHING",
            params![
                self.key,
                binding,
                new_token,
                now_ms + CONFIRMATION_SECONDS * 1000
            ],
        )?;
        Ok(db.query_row(
            "SELECT token,expires FROM confirmations WHERE file=?1 AND binding=?2",
            params![self.key, binding],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?)
    }
    pub fn matches_confirmation(&self, binding: &str, token: &str, now_ms: i64) -> Result<bool> {
        let db = self.db.as_ref().ok_or(Error::ReadOnly)?;
        Ok(db.query_row(
            "SELECT EXISTS(SELECT 1 FROM confirmations WHERE file=?1 AND binding=?2 AND token=?3 AND expires>?4)",
            params![self.key, binding, token, now_ms], |row| row.get(0))?)
    }
    pub fn commit(&mut self, next: Option<&[u8]>, operation: OperationRecord) -> Result<()> {
        let next = next.filter(|b| *b != self.bytes);
        let record = Pending {
            revision: self.revision + u64::from(next.is_some()),
            raw: next.map(digest).unwrap_or_else(|| self.raw_hash.clone()),
            record: operation,
        };
        if fs::read(&self.path)? != self.bytes {
            return Err(Error::Conflict {
                current_revision: self.revision + 1,
            });
        }
        if let Some(bytes) = next {
            let permissions = fs::metadata(&self.path)?.permissions();
            if permissions.readonly() {
                return Err(Error::ReadOnly);
            }
            let mut temp = NamedTempFile::new_in(self.path.parent().unwrap())?;
            temp.write_all(bytes)?;
            temp.as_file().set_permissions(permissions)?;
            temp.as_file().sync_all()?;
            if let Some(db) = &self.db {
                db.execute(
                    "INSERT INTO pending VALUES(?1,?2)",
                    params![self.key, serde_json::to_string(&record)?],
                )?;
            }
            // Cooperating writers take the same stable lock. Also check editors
            // outside the suite immediately before replacing the source.
            let publish = || -> Result<()> {
                if fs::read(&self.path)? != self.bytes {
                    return Err(Error::Conflict {
                        current_revision: self.revision + 1,
                    });
                }
                temp.persist(&self.path).map_err(|e| e.error)?;
                Ok(())
            };
            if let Err(e) = publish() {
                if let Some(db) = &self.db {
                    db.execute("DELETE FROM pending WHERE file=?1", [&self.key])?;
                }
                return Err(e);
            }
            #[cfg(unix)]
            self._lock.sync_all()?;
        }
        if let Some(db) = &mut self.db {
            finalize(db, &self.key, &record)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
