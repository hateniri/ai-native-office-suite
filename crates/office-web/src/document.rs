mod view;
use office_core::{Document, FileEdit, Format, content_hash, edit_file, load};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fmt, fs, io,
    path::{Path, PathBuf},
};
use view::{Content, Figures, SheetView};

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
    pub edits: Vec<FileEdit>,
}

/// Calculated values with unsaved edits applied. `rejected` names the reason an
/// edit cannot be stored, so a client can return the cell to the person typing.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Evaluation {
    Calculated {
        sheets: Vec<SheetView>,
        figures: Figures,
    },
    Rejected {
        rejected: String,
    },
}

/// The estimate offered as a starting point by the local applications.
const SAMPLE: &str = include_str!("../samples/estimate.jsheet");
const SAMPLE_ID: &str = "01KCB0E0000000000000000000";

/// Write a new estimate with its own document ID. An existing file is kept.
pub fn create_sample(path: &Path) -> Result<(), Error> {
    use std::io::Write;
    let id = office_core::Id::generate().map_err(|e| Error::new(500, e))?;
    let mut file = fs::File::create_new(path)?;
    Ok(file.write_all(SAMPLE.replacen(SAMPLE_ID, &id.to_string(), 1).as_bytes())?)
}

#[derive(Debug, Serialize)]
pub struct View {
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
        Self::open_with_view(path).map(|(editor, _)| editor)
    }

    pub fn open_with_view(path: &Path) -> Result<(Self, View), Error> {
        let name = path
            .file_name()
            .ok_or_else(|| Error::new(422, "文書のファイル名を指定してください。"))?
            .to_string_lossy()
            .into_owned();
        let ext = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
        let format = Format::from_extension(ext)
            .ok_or_else(|| Error::new(422, "対応する拡張子は .jmd、.jsheet、.jslide です。"))?;
        let path = path.canonicalize()?;
        if !path.is_file() {
            return Err(Error::new(422, "文書の通常ファイルを指定してください。"));
        }
        let editor = Self { path, name, format };
        let view = editor.get()?;
        Ok((editor, view))
    }

    fn decode(&self, bytes: &[u8]) -> Result<Document, Error> {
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

    pub(crate) fn packs(&self) -> office_core::pack::Registry {
        office_core::pack::Registry::new(self.path.parent().expect("canonical document path"))
    }

    pub fn get(&self) -> Result<View, Error> {
        let bytes = fs::read(&self.path)?;
        self.view(self.decode(&bytes)?, revision(&bytes))
    }

    pub fn save(&self, request: &SaveRequest) -> Result<View, Error> {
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

    /// Recalculate with the pending edits. Nothing is written.
    pub fn evaluate(&self, request: &SaveRequest) -> Result<Evaluation, Error> {
        let original = fs::read(&self.path)?;
        if revision(&original) != request.base_revision {
            return Err(Error::conflict());
        }
        let edited = match edit_file(&original, &request.edits) {
            Ok(bytes) => bytes,
            Err(e) => {
                return Ok(Evaluation::Rejected {
                    rejected: e.to_string(),
                });
            }
        };
        match self.decode(edited.as_deref().unwrap_or(&original))? {
            Document::Sheet(book) => {
                let (sheets, figures) = view::calculate(&book);
                Ok(Evaluation::Calculated { sheets, figures })
            }
            _ => Err(Error::new(422, "表計算の文書を指定してください。")),
        }
    }

    fn replace(&self, bytes: &[u8], original: &[u8]) -> Result<(), Error> {
        use office_core::snapshot::{Error as StoreError, Snapshot};
        let from_store = |e| match e {
            StoreError::Conflict { .. } => Error::conflict(),
            StoreError::ReadOnly => Error::new(403, e),
            _ => Error::new(500, e),
        };
        let mut snapshot = Snapshot::open(&self.path, false).map_err(from_store)?;
        if snapshot.bytes != original {
            return Err(Error::conflict());
        }
        snapshot
            .commit(Some(bytes), Default::default())
            .map_err(from_store)
    }
}
