use office_core::{Block, DocHeader, Document, TextEdit, content_hash, edit_jmd_text, load};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fmt,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

#[derive(Debug)]
pub struct Error {
    pub status: u16,
    pub message: String,
}
impl Error {
    pub fn new(status: u16, message: impl ToString) -> Self {
        Self {
            status,
            message: message.to_string(),
        }
    }
    fn conflict() -> Self {
        Self::new(
            409,
            "ファイルが別の操作で更新されました。編集内容を控えてから、再読み込みしてください。",
        )
    }
}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::new(500, e)
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for Error {}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveRequest {
    pub base_revision: String,
    pub edits: Vec<TextEdit>,
}

#[derive(Debug, Serialize)]
pub struct View {
    pub file_name: String,
    pub header: DocHeader,
    pub blocks: Vec<Block>,
    /// SHA-256 of the actual file distinguishes external, formatting-only edits.
    pub revision: String,
    /// Canonical single-text hash, as reported by office-inspect.
    pub content_hash: String,
}

fn revision(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn decode(bytes: &[u8]) -> Result<Document, Error> {
    if bytes.starts_with(b"PK\x03\x04") {
        return Err(Error::new(
            422,
            "このエディターでは単体テキストの .jmd を開いてください。",
        ));
    }
    match load(bytes).map_err(|e| Error::new(422, e))? {
        doc @ Document::Doc(_) => Ok(doc),
        _ => Err(Error::new(
            422,
            "選択したファイルの形式が .jmd ではありません。",
        )),
    }
}

pub struct Editor {
    path: PathBuf,
    name: String,
}

impl Editor {
    pub fn open(path: &Path) -> Result<Self, Error> {
        let name = path
            .file_name()
            .ok_or_else(|| Error::new(422, "文書のファイル名を指定してください。"))?
            .to_string_lossy()
            .into_owned();
        let path = path.canonicalize()?;
        if !path.is_file() {
            return Err(Error::new(422, "通常の .jmd ファイルを指定してください。"));
        }
        let editor = Self { path, name };
        editor.get()?;
        Ok(editor)
    }

    fn view(&self, doc: Document, revision: String) -> Result<View, Error> {
        let digest = content_hash(&doc).map_err(|e| Error::new(422, e))?;
        let Document::Doc(doc) = doc else {
            unreachable!()
        };
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        Ok(View {
            file_name: self.name.clone(),
            header: doc.header,
            blocks: doc.blocks,
            revision,
            content_hash: format!("sha256:{hex}"),
        })
    }

    pub fn get(&self) -> Result<View, Error> {
        let bytes = fs::read(&self.path)?;
        self.view(decode(&bytes)?, revision(&bytes))
    }

    pub fn save(&self, request: &SaveRequest) -> Result<View, Error> {
        let original = fs::read(&self.path)?;
        let base = revision(&original);
        if base != request.base_revision {
            return Err(Error::conflict());
        }
        let doc = decode(&original)?;
        let Document::Doc(ref jmd) = doc else {
            unreachable!()
        };
        let Some(bytes) = edit_jmd_text(jmd, &request.edits).map_err(|e| Error::new(422, e))?
        else {
            return self.view(doc, base);
        };
        let next = self.view(decode(&bytes)?, revision(&bytes))?;
        self.replace(&bytes, &original)?;
        Ok(next)
    }

    fn replace(&self, bytes: &[u8], original: &[u8]) -> Result<(), Error> {
        // Concurrent saves, including other instances of this editor, take the
        // lock and recheck the path after any earlier writer's atomic rename.
        let guard = OpenOptions::new().read(true).write(true).open(&self.path)?;
        guard.lock()?;
        let permissions = guard.metadata()?.permissions();
        if permissions.readonly() {
            return Err(Error::new(403, "この文書は読み取り専用です。"));
        }
        let (temp, mut file) = self.temp_file()?;
        let result = (|| {
            file.write_all(bytes)?;
            file.set_permissions(permissions)?;
            file.sync_all()?;
            drop(file);
            if fs::read(&self.path)? != original {
                return Err(Error::conflict());
            }
            fs::rename(&temp, &self.path)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temp);
        }
        result
    }

    fn temp_file(&self) -> io::Result<(PathBuf, File)> {
        static SEQUENCE: AtomicU64 = AtomicU64::new(0);
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        loop {
            let n = SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let path = self
                .path
                .with_file_name(format!(".office-web-{}-{n}.tmp", std::process::id()));
            match options.open(&path) {
                Ok(file) => return Ok((path, file)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
    }
}
