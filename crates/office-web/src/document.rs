mod view;
use crate::signing;
use office_core::{
    Document, FileEdit, Format, content_hash, edit_file_grouped, edit_file_with_inverse, load,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fmt, fs, io,
    path::{Path, PathBuf},
};
use view::{Content, Figures, SheetView};

#[derive(Debug, Serialize)]
pub struct Error {
    #[serde(skip)]
    pub status: u16,
    #[serde(rename = "error")]
    pub message: String,
    #[serde(flatten)]
    pub details: Option<office_core::StructureError>,
}
impl Error {
    pub fn new(status: u16, message: impl ToString) -> Self {
        Self {
            status,
            details: None,
            message: message.to_string(),
        }
    }
    pub(crate) fn edit(error: office_core::SheetEditError) -> Self {
        Self {
            status: 422,
            message: error.to_string(),
            details: error.details().cloned(),
        }
    }
    fn conflict() -> Self {
        Self::new(
            409,
            "ファイルが別の操作で更新されました。編集内容を控えてから、再読み込みしてください。名前が変わった場合は入口から開き直してください。",
        )
    }
}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        if e.kind() == io::ErrorKind::NotFound {
            Self::new(404, "文書が見つかりません。入口から開き直してください。")
        } else {
            Self::new(500, e)
        }
    }
}
impl From<office_core::snapshot::Error> for Error {
    fn from(error: office_core::snapshot::Error) -> Self {
        use office_core::snapshot::Error as StoreError;
        match error {
            StoreError::Conflict { .. } => Self::conflict(),
            StoreError::ReadOnly => Self::new(403, error),
            StoreError::Invalid(_) => Self::new(422, error),
            StoreError::Other(_) => Self::new(500, error),
        }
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
pub enum Evaluation<H = NativeHistory> {
    Calculated {
        sheets: Vec<SheetView>,
        figures: Figures,
        #[serde(flatten)]
        history: H,
    },
    Document(Box<View<H>>),
    Rejected {
        rejected: String,
        #[serde(flatten)]
        details: Option<office_core::StructureError>,
    },
}

impl<H> Evaluation<H> {
    fn rejected(error: office_core::SheetEditError) -> Self {
        Self::Rejected {
            rejected: error.to_string(),
            details: error.details().cloned(),
        }
    }
}

#[derive(Debug, Default, Serialize)]
pub struct NativeHistory {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub inverse: Vec<FileEdit>,
}

#[derive(Debug, Default, Serialize)]
pub(crate) struct WebHistory {
    /// In submission order, with each group's inverse edits in application order.
    inverse: Vec<Vec<FileEdit>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unchanged: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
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
pub struct View<H = NativeHistory> {
    pub file_name: String,
    #[serde(flatten)]
    content: Content,
    /// SHA-256 of the actual file distinguishes external, formatting-only edits.
    pub revision: String,
    /// Canonical single-text hash, as reported by office-inspect.
    pub content_hash: String,
    #[serde(flatten)]
    pub history: H,
}

fn digest(doc: &Document) -> Result<String, Error> {
    let digest = content_hash(doc).map_err(|e| Error::new(422, e))?;
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    Ok(format!("sha256:{hex}"))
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
        let editor = Self::at(path)?;
        let view = editor.get()?;
        Ok((editor, view))
    }

    /// Select a file without reading it. Each request then reads it once.
    pub(crate) fn at(path: &Path) -> Result<Self, Error> {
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
        Ok(Self { path, name, format })
    }

    pub(crate) fn decode(&self, bytes: &[u8]) -> Result<Document, Error> {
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

    fn view<H>(&self, doc: Document, revision: String, history: H) -> Result<View<H>, Error> {
        let content_hash = digest(&doc)?;
        Ok(View {
            file_name: self.name.clone(),
            content: Content::from(doc),
            revision,
            content_hash,
            history,
        })
    }

    pub(crate) fn packs(&self) -> office_core::pack::Registry {
        office_core::pack::Registry::new(self.path.parent().expect("canonical document path"))
    }

    pub fn get(&self) -> Result<View, Error> {
        self.read_view(NativeHistory::default())
    }

    pub(crate) fn get_web(&self) -> Result<View<WebHistory>, Error> {
        self.read_view(WebHistory::default())
    }

    fn read_view<H>(&self, history: H) -> Result<View<H>, Error> {
        let bytes = fs::read(&self.path)?;
        self.view(self.decode(&bytes)?, revision(&bytes), history)
    }

    pub(crate) fn document(&self) -> Result<Document, Error> {
        self.decode(&fs::read(&self.path)?)
    }

    /// The stored bytes, provided they are still the ones the client has seen.
    pub(crate) fn unchanged(&self, base_revision: &str) -> Result<Vec<u8>, Error> {
        let bytes = fs::read(&self.path)?;
        if revision(&bytes) != base_revision {
            return Err(Error::conflict());
        }
        Ok(bytes)
    }

    pub fn signing(&self, action: Option<&signing::Action>) -> Result<signing::State, Error> {
        // Hold the same directory lock as a save through the sidecar update.
        let snapshot = office_core::snapshot::Snapshot::open(&self.path, false)?;
        let doc = &snapshot.document;
        let hash = snapshot.content_hash;
        match action {
            Some(action) => signing::act(&self.path, doc, hash, action),
            None => signing::state(&self.path, doc, hash),
        }
    }

    pub(crate) fn pdf_name(&self) -> String {
        let stem = Path::new(&self.name).file_stem().unwrap_or_default();
        format!("{}.pdf", stem.to_string_lossy())
    }

    fn pdf_program(&self) -> Result<std::process::Command, Error> {
        let program = std::env::current_exe()?
            .with_file_name(format!("office-pdf{}", std::env::consts::EXE_SUFFIX));
        if !program.is_file() {
            return Err(Error::new(
                503,
                "PDF の書き出しには、office-web と同じ場所に office-pdf が必要です。",
            ));
        }
        Ok(std::process::Command::new(program))
    }

    pub(crate) fn pdf_check(&self) -> Result<office_core::SlidePdfCheck, Error> {
        if self.format != Format::Jslide {
            return Ok(Default::default());
        }
        let run = self
            .pdf_program()?
            .arg("--check-slides")
            .arg(&self.path)
            .output()?;
        if !run.status.success() {
            return Err(Error::new(422, String::from_utf8_lossy(&run.stderr)));
        }
        serde_json::from_slice(&run.stdout).map_err(|e| Error::new(500, e))
    }

    /// Render the saved document with the same executable used by CLI callers.
    pub fn pdf(&self) -> Result<Vec<u8>, Error> {
        let mut program = self.pdf_program()?;
        let id = office_core::Id::generate().map_err(|e| Error::new(500, e))?;
        let output = std::env::temp_dir().join(format!("office-web-{id}.pdf"));
        let run = program.arg(&self.path).arg(&output).output()?;
        let bytes = fs::read(&output);
        let _ = fs::remove_file(&output);
        if !run.status.success() {
            let reason = String::from_utf8_lossy(&run.stderr);
            return Err(Error::new(
                422,
                format!("PDF を書き出せませんでした。{}", reason.trim()),
            ));
        }
        Ok(bytes?)
    }

    // The native picker keeps the pre-existing flat response. Only HTTP exposes
    // a history entry for each submitted edit, including scalar edits and no-ops.
    pub fn save(&self, request: &SaveRequest) -> Result<View, Error> {
        let original = self.unchanged(&request.base_revision)?;
        let (bytes, inverse) =
            edit_file_with_inverse(&original, &request.edits).map_err(Error::edit)?;
        self.saved_view(&original, bytes.as_deref(), NativeHistory { inverse })
    }

    pub(crate) fn save_web(&self, request: &SaveRequest) -> Result<View<WebHistory>, Error> {
        let original = self.unchanged(&request.base_revision)?;
        let (bytes, inverse) = edit_file_grouped(&original, &request.edits).map_err(Error::edit)?;
        self.saved_view(
            &original,
            bytes.as_deref(),
            WebHistory {
                inverse,
                ..Default::default()
            },
        )
    }

    fn saved_view<H>(
        &self,
        original: &[u8],
        edited: Option<&[u8]>,
        history: H,
    ) -> Result<View<H>, Error> {
        let bytes = edited.unwrap_or(original);
        let view = self.view(self.decode(bytes)?, revision(bytes), history)?;
        if let Some(bytes) = edited {
            self.replace(bytes, original)?;
        }
        Ok(view)
    }

    /// Recalculate the native spreadsheet preview without writing the file.
    pub fn evaluate(&self, request: &SaveRequest) -> Result<Evaluation, Error> {
        let original = self.unchanged(&request.base_revision)?;
        let (edited, inverse) = match edit_file_with_inverse(&original, &request.edits) {
            Ok(result) => result,
            Err(error) => return Ok(Evaluation::rejected(error)),
        };
        let Document::Sheet(book) = self.decode(edited.as_deref().unwrap_or(&original))? else {
            return Err(Error::new(422, "表計算の文書を指定してください。"));
        };
        let (sheets, figures) = view::calculate(&book);
        Ok(Evaluation::Calculated {
            sheets,
            figures,
            history: NativeHistory { inverse },
        })
    }

    pub(crate) fn evaluate_web(
        &self,
        request: &SaveRequest,
    ) -> Result<Evaluation<WebHistory>, Error> {
        let original = self.unchanged(&request.base_revision)?;
        let (edited, inverse) = match edit_file_grouped(&original, &request.edits) {
            Ok(result) => result,
            Err(error @ office_core::SheetEditError::Restore(_)) => return Err(Error::edit(error)),
            Err(error) => return Ok(Evaluation::rejected(error)),
        };
        let history = WebHistory {
            inverse,
            unchanged: Some(edited.is_none()),
            title: None,
        };
        match self.decode(edited.as_deref().unwrap_or(&original))? {
            Document::Sheet(book) => {
                let (sheets, figures) = view::calculate(&book);
                Ok(Evaluation::Calculated {
                    sheets,
                    figures,
                    history: WebHistory {
                        title: Some(book.meta.title),
                        ..history
                    },
                })
            }
            doc => Ok(Evaluation::Document(Box::new(self.view(
                doc,
                revision(&original),
                history,
            )?))),
        }
    }

    fn replace(&self, bytes: &[u8], original: &[u8]) -> Result<(), Error> {
        #[cfg(all(feature = "stress-hooks", debug_assertions))]
        office_core::stress_hooks::reach("editor-checked");
        let mut snapshot =
            office_core::snapshot::Snapshot::open(&self.path, false).map_err(|err| {
                // The library can rename or trash a document after the initial revision check.
                if matches!(self.path.try_exists(), Ok(false)) {
                    Error::from(io::Error::from(io::ErrorKind::NotFound))
                } else {
                    Error::from(err)
                }
            })?;
        if snapshot.bytes != original {
            return Err(Error::conflict());
        }
        Ok(snapshot.commit(Some(bytes), Default::default())?)
    }
}
