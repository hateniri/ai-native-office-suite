mod view;
use office_core::{Document, FileEdit, Format, content_hash, edit_file, load};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fmt,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
use view::Content;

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
pub(crate) struct SaveRequest {
    pub base_revision: String,
    pub edits: Vec<FileEdit>,
}

#[derive(Debug, Serialize)]
pub(crate) struct View {
    pub file_name: String,
    #[serde(flatten)]
    content: Content,
    /// SHA-256 of the actual file distinguishes external, formatting-only edits.
    pub revision: String,
    /// Canonical single-text hash, as reported by office-inspect.
    pub content_hash: String,
}

fn revision(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub struct Editor {
    path: PathBuf,
    name: String,
    format: Format,
}

impl Editor {
    pub fn open(path: &Path) -> Result<Self, Error> {
        let name = path
            .file_name()
            .ok_or_else(|| Error::new(422, "文書のファイル名を指定してください。"))?
            .to_string_lossy()
            .into_owned();
        let ext = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
        let format = [Format::Jmd, Format::Jsheet, Format::Jslide]
            .into_iter()
            .find(|f| ext.eq_ignore_ascii_case(f.name()))
            .ok_or_else(|| Error::new(422, "対応する拡張子は .jmd、.jsheet、.jslide です。"))?;
        let path = path.canonicalize()?;
        if !path.is_file() {
            return Err(Error::new(
                422,
                "単体テキストの通常ファイルを指定してください。",
            ));
        }
        let editor = Self { path, name, format };
        editor.get()?;
        Ok(editor)
    }

    fn decode(&self, bytes: &[u8]) -> Result<Document, Error> {
        if bytes.starts_with(b"PK\x03\x04") {
            return Err(Error::new(
                422,
                "ZIP パッケージは再保存できません。単体テキストを開いてください。",
            ));
        }
        let doc = load(bytes).map_err(|e| Error::new(422, e))?;
        if doc.format() != self.format {
            return Err(Error::new(
                422,
                format!(
                    "拡張子 .{} と内容の形式 {} が一致しません。",
                    self.format.name(),
                    doc.format().name()
                ),
            ));
        }
        Ok(doc)
    }

    fn view(&self, doc: Document, revision: String) -> Result<View, Error> {
        let digest = content_hash(&doc).map_err(|e| Error::new(422, e))?;
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        Ok(View {
            file_name: self.name.clone(),
            content: Content::from(doc),
            revision,
            content_hash: format!("sha256:{hex}"),
        })
    }

    pub(crate) fn get(&self) -> Result<View, Error> {
        let bytes = fs::read(&self.path)?;
        self.view(self.decode(&bytes)?, revision(&bytes))
    }

    pub(crate) fn save(&self, request: &SaveRequest) -> Result<View, Error> {
        let original = fs::read(&self.path)?;
        let base = revision(&original);
        if base != request.base_revision {
            return Err(Error::conflict());
        }
        let Some(bytes) = edit_file(&original, &request.edits).map_err(|e| Error::new(422, e))?
        else {
            return self.view(self.decode(&original)?, base);
        };
        let next = self.view(self.decode(&bytes)?, revision(&bytes))?;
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
