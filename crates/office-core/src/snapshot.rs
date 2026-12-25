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
/// Public revision hash for a checked core write. Its main file is already
/// canonical. For arbitrary input, open a Snapshot to normalize the document.
pub fn saved_content_hash(
    bytes: &[u8],
    format: Format,
) -> std::result::Result<String, crate::SaveError> {
    Ok(format!(
        "sha256:{}",
        digest(&crate::package::source_main(bytes, format)?)
    ))
}
/// Hash a file of arbitrary size without copying it into memory.
pub fn digest_reader(mut reader: impl std::io::Read) -> std::io::Result<String> {
    let mut digest = Sha256::new();
    std::io::copy(&mut reader, &mut digest)?;
    Ok(format!("{:x}", digest.finalize()))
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
struct Creation {
    filename: String,
    template_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    number: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    form: Option<Value>,
}
#[derive(Serialize, Deserialize)]
struct Pending {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    creation: Option<Creation>,
    revision: u64,
    raw: String,
    #[serde(flatten)]
    record: OperationRecord,
}

#[cfg(unix)]
pub fn directory_lock(parent: &Path) -> io::Result<File> {
    let f = File::open(parent)?;
    #[cfg(all(feature = "stress-hooks", debug_assertions))]
    crate::stress_hooks::reach("directory-enter");
    f.lock()?;
    Ok(f)
}
#[cfg(not(unix))]
pub fn directory_lock(parent: &Path) -> io::Result<File> {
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
        CREATE TABLE IF NOT EXISTS audit (seq INTEGER PRIMARY KEY, file TEXT NOT NULL, entry TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS trash (seq INTEGER PRIMARY KEY, file TEXT NOT NULL, revision INTEGER NOT NULL, removed TEXT NOT NULL);")?;
    initialize_request_storage(&db)?;
    Ok(Some(db))
}
/// Shared replay and confirmation records, also used in the independent signing database.
pub fn initialize_request_storage(db: &Connection) -> Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS receipts (file TEXT, actor TEXT, key TEXT, fingerprint TEXT, result TEXT, PRIMARY KEY(file,actor,key));
        CREATE TABLE IF NOT EXISTS confirmations (file TEXT NOT NULL, binding TEXT NOT NULL, token TEXT NOT NULL UNIQUE, expires INTEGER NOT NULL, PRIMARY KEY(file,binding));")?;
    Ok(())
}
fn finalize(db: &mut Connection, key: &str, p: &Pending) -> Result<()> {
    let tx = db.transaction()?;
    tx.execute(
        "INSERT OR REPLACE INTO snapshots VALUES (?1,?2,?3)",
        params![key, p.revision, p.raw],
    )?;
    if let Some(form) = p.creation.as_ref().and_then(|c| c.form.as_ref()) {
        tx.execute_batch("CREATE TABLE IF NOT EXISTS pack_document_forms(file TEXT PRIMARY KEY, document_id TEXT NOT NULL, form TEXT NOT NULL)")?;
        tx.execute(
            "INSERT INTO pack_document_forms VALUES(?,?,?)",
            params![key, form["document_id"].as_str(), form.to_string()],
        )?;
    }
    if let Some(number) = p.creation.as_ref().and_then(|c| c.number) {
        tx.execute(
            "INSERT INTO issued_numbers(file,number) VALUES(?,?)",
            params![key, number],
        )?;
    }
    if let Some(a) = &p.record.audit {
        append_audit(&tx, key, a)?;
    }
    if let Some(r) = &p.record.receipt {
        save_receipt(&tx, p.creation.as_ref().map_or(key, |c| &c.template_key), r)?;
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
/// Sidecar operations use the same audit and replay tables inside their own
/// checkpoint transaction, without advancing the document revision.
pub fn append_audit(db: &Connection, key: &str, entry: &Value) -> Result<()> {
    db.execute(
        "INSERT INTO audit(file,entry) VALUES (?1,?2)",
        params![key, entry.to_string()],
    )?;
    Ok(())
}
/// A workspace tool can fail before it has identified a document. Store its
/// audit in the workspace root, using the same lock and journal as snapshots.
pub fn audit_workspace(root: &Path, key: &str, entry: &Value) -> Result<()> {
    let _lock = directory_lock(root)?;
    let db = database(root, true)?.ok_or(Error::ReadOnly)?;
    append_audit(&db, key, entry)
}
pub fn save_receipt(db: &Connection, file: &str, r: &Receipt) -> Result<()> {
    db.execute(
        "INSERT INTO receipts VALUES (?1,?2,?3,?4,?5)",
        params![file, r.actor, r.key, r.fingerprint, r.result.to_string()],
    )?;
    Ok(())
}
pub fn issue_confirmation(
    db: &Connection,
    file: &str,
    binding: &str,
    new_token: &str,
    now_ms: i64,
) -> Result<(String, i64)> {
    db.execute("DELETE FROM confirmations WHERE expires<=?1", [now_ms])?;
    db.execute(
        "INSERT INTO confirmations VALUES (?1,?2,?3,?4) ON CONFLICT(file,binding) DO NOTHING",
        params![
            file,
            binding,
            new_token,
            now_ms + CONFIRMATION_SECONDS * 1000
        ],
    )?;
    Ok(db.query_row(
        "SELECT token,expires FROM confirmations WHERE file=?1 AND binding=?2",
        params![file, binding],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?)
}
pub fn matches_confirmation(
    db: &Connection,
    file: &str,
    binding: &str,
    token: &str,
    now_ms: i64,
) -> Result<bool> {
    Ok(db.query_row(
            "SELECT EXISTS(SELECT 1 FROM confirmations WHERE file=?1 AND binding=?2 AND token=?3 AND expires>?4)",
            params![file, binding, token, now_ms], |row| row.get(0))?)
}

pub fn read_receipt(
    db: &Connection,
    file: &str,
    actor: &str,
    key: &str,
) -> Result<Option<(String, Value)>> {
    let value: Option<(String, String)> = db
        .query_row(
            "SELECT fingerprint,result FROM receipts WHERE file=?1 AND actor=?2 AND key=?3",
            params![file, actor, key],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    value
        .map(|(fp, v)| Ok((fp, serde_json::from_str(&v)?)))
        .transpose()
}

// Opening the template after an interrupted creation must restore its receipt
// even when the new document has never been opened.
fn recover_creations(db: &mut Connection, parent: &Path) -> Result<()> {
    let entries = db
        .prepare("SELECT file,entry FROM pending")?
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (key, entry) in entries {
        let p: Pending = serde_json::from_str(&entry)?;
        let Some(c) = &p.creation else { continue };
        let name = Path::new(&c.filename);
        if name.file_name() != Some(name.as_os_str())
            || digest(name.as_os_str().as_encoded_bytes()) != key
        {
            return Err(Error::Other(
                "生成の保存記録に不正なファイル名があります。".into(),
            ));
        }
        let path = parent.join(name);
        let published = match path.symlink_metadata() {
            Ok(meta) => meta.is_file() && digest(&fs::read(path)?) == p.raw,
            Err(e) if e.kind() == io::ErrorKind::NotFound => false,
            Err(e) => return Err(e.into()),
        };
        if published {
            finalize(db, &key, &p)?;
        } else {
            db.execute("DELETE FROM pending WHERE file=?1", [key])?;
        }
    }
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

fn stage_document(
    source: &Path,
    parent: &Path,
    bytes: &[u8],
    creating: bool,
) -> Result<NamedTempFile> {
    let permissions = match fs::metadata(source) {
        Ok(meta) if !creating && meta.permissions().readonly() => return Err(Error::ReadOnly),
        Ok(meta) => Some(meta.permissions()),
        Err(_) if creating => None,
        Err(err) => return Err(err.into()),
    };
    let mut temp = match permissions {
        // Let the creation syscall apply the process umask. Reading or changing
        // the umask in this multi-client process would race other file creation.
        #[cfg(unix)]
        None => {
            use std::os::unix::fs::PermissionsExt;
            tempfile::Builder::new()
                .permissions(fs::Permissions::from_mode(0o666))
                .tempfile_in(parent)?
        }
        _ => NamedTempFile::new_in(parent)?,
    };
    temp.write_all(bytes)?;
    if let Some(permissions) = permissions {
        temp.as_file().set_permissions(permissions)?;
    }
    temp.as_file().sync_all()?;
    Ok(temp)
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
            recover_creations(db, parent)?;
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
        read_receipt(db, &self.key, actor, key)
    }
    pub fn ensure_current(&self) -> Result<()> {
        ensure_bytes(&self.path, &self.bytes, self.revision)
    }
    /// The generated document owns its validation data; uninstalling or updating
    /// a distribution cannot remove or change its original input requirements.
    pub fn pack_form(&self) -> Result<Option<Value>> {
        let Some(db) = &self.db else { return Ok(None) };
        if !db.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='pack_document_forms')",[],|r| r.get::<_,bool>(0))? {return Ok(None);}
        let form: Option<String> = db
            .query_row(
                "SELECT form FROM pack_document_forms WHERE file=? AND document_id=?",
                params![self.key, self.document.id().to_string()],
                |r| r.get(0),
            )
            .optional()?;
        form.map(|s| serde_json::from_str(&s).map_err(Into::into))
            .transpose()
    }
    pub fn audit(&self, entry: &Value) -> Result<()> {
        if let Some(db) = &self.db {
            append_audit(db, &self.key, entry)?;
        }
        Ok(())
    }
    pub fn issue_confirmation(
        &self,
        binding: &str,
        new_token: &str,
        now_ms: i64,
    ) -> Result<(String, i64)> {
        issue_confirmation(
            self.db.as_ref().ok_or(Error::ReadOnly)?,
            &self.key,
            binding,
            new_token,
            now_ms,
        )
    }
    pub fn matches_confirmation(&self, binding: &str, token: &str, now_ms: i64) -> Result<bool> {
        matches_confirmation(
            self.db.as_ref().ok_or(Error::ReadOnly)?,
            &self.key,
            binding,
            token,
            now_ms,
        )
    }
    pub fn commit(&mut self, next: Option<&[u8]>, operation: OperationRecord) -> Result<()> {
        let next = next.filter(|b| *b != self.bytes);
        let record = Pending {
            creation: None,
            revision: self.revision + u64::from(next.is_some()),
            raw: next.map(digest).unwrap_or_else(|| self.raw_hash.clone()),
            record: operation,
        };
        self.publish(self.path.clone(), next, record)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Publish a new sibling with no overwrite. The receipt belongs to the
    /// template, while the new file starts its own revision and audit history.
    pub fn create_sibling(
        &mut self,
        id: crate::Id,
        format: Format,
        bytes: &[u8],
        operation: OperationRecord,
    ) -> Result<()> {
        let filename = format!("{id}.{}", format.name());
        let path = self.path.with_file_name(&filename);
        let record = Pending {
            creation: Some(Creation {
                filename,
                template_key: self.key.clone(),
                number: None,
                form: None,
            }),
            revision: 1,
            raw: digest(bytes),
            record: operation,
        };
        if self.db.is_none() {
            return Err(Error::ReadOnly);
        }
        self.publish(path, Some(bytes), record)
    }

    fn publish(&mut self, target: PathBuf, next: Option<&[u8]>, record: Pending) -> Result<()> {
        let path = &self.path;
        let check = || ensure_bytes(path, &self.bytes, self.revision);
        publish(
            &self._lock,
            self.db.as_mut(),
            path,
            target,
            next,
            record,
            check,
        )
    }
}

fn ensure_bytes(path: &Path, bytes: &[u8], revision: u64) -> Result<()> {
    if fs::read(path)? != bytes {
        return Err(Error::Conflict {
            current_revision: revision + 1,
        });
    }
    Ok(())
}

fn publish(
    _lock: &File,
    db: Option<&mut Connection>,
    source: &Path,
    target: PathBuf,
    next: Option<&[u8]>,
    record: Pending,
    check: impl Fn() -> Result<()>,
) -> Result<()> {
    check()?;
    let key = digest(target.file_name().unwrap().as_encoded_bytes());
    if let Some(bytes) = next {
        let creating = record.creation.is_some();
        if creating && target.try_exists()? {
            return Err(Error::Other("同じ ID の生成先が既に存在します。".into()));
        }
        let temp = stage_document(source, target.parent().unwrap(), bytes, creating)?;
        if let Some(db) = db.as_deref() {
            db.execute(
                "INSERT INTO pending VALUES(?1,?2)",
                params![key, serde_json::to_string(&record)?],
            )?;
        }
        let result = check().and_then(|()| {
            #[cfg(all(feature = "stress-hooks", debug_assertions))]
            crate::stress_hooks::reach("publish-checked");
            let published = if creating {
                temp.persist_noclobber(&target)
            } else {
                temp.persist(&target)
            };
            published.map(|_| ()).map_err(|e| e.error.into())
        });
        if let Err(e) = result {
            if let Some(db) = db.as_deref() {
                db.execute("DELETE FROM pending WHERE file=?1", [&key])?;
            }
            return Err(e);
        }
        #[cfg(unix)]
        _lock.sync_all()?;
    }
    if let Some(db) = db {
        finalize(db, &key, &record)?;
    }
    Ok(())
}

/// The same directory lock, crash journal, audit and receipt machinery as a
/// file-based template. No template document is materialized in the workspace.
pub struct TemplateCreation<'a> {
    root: &'a Path,
    key: String,
    lock: File,
    db: Connection,
}
impl<'a> TemplateCreation<'a> {
    pub fn open(root: &'a Path, template_id: &str) -> Result<Self> {
        let lock = directory_lock(root)?;
        let mut db = database(root, true)?.ok_or(Error::ReadOnly)?;
        recover_creations(&mut db, root)?;
        Ok(Self {
            root,
            key: format!("template/{template_id}"),
            lock,
            db,
        })
    }
    pub fn replay(&self, actor: &str, key: &str) -> Result<Option<(String, Value)>> {
        read_receipt(&self.db, &self.key, actor, key)
    }
    pub fn preview_number(root: &Path) -> Result<i64> {
        let path = root.join(STATE_FILE);
        if !path.try_exists()? {
            return Ok(1);
        }
        let db = Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?;
        if !db.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='issued_numbers' AND type='table')",[],|r| r.get::<_,bool>(0))? { return Ok(1); }
        Ok(db.query_row(
            "SELECT COALESCE(MAX(number),0)+1 FROM issued_numbers",
            [],
            |r| r.get(0),
        )?)
    }
    pub fn next_number(&self) -> Result<i64> {
        self.db.execute_batch("CREATE TABLE IF NOT EXISTS issued_numbers(file TEXT PRIMARY KEY, number INTEGER NOT NULL UNIQUE)")?;
        Ok(self.db.query_row(
            "SELECT COALESCE(MAX(number),0)+1 FROM issued_numbers",
            [],
            |r| r.get(0),
        )?)
    }
    pub fn create(
        self,
        doc: &crate::forms::Generated,
        number: Option<i64>,
        form: Value,
        operation: OperationRecord,
    ) -> Result<()> {
        let filename = format!("{}.{}", doc.id, doc.format.name());
        let path = self.root.join(&filename);
        let record = Pending {
            creation: Some(Creation {
                filename,
                template_key: self.key,
                number,
                form: Some(form),
            }),
            revision: 1,
            raw: digest(&doc.bytes),
            record: operation,
        };
        let mut db = self.db;
        publish(
            &self.lock,
            Some(&mut db),
            &path,
            path.clone(),
            Some(&doc.bytes),
            record,
            || Ok(()),
        )
    }
}

#[cfg(test)]
mod tests;
