//! A folder of documents, offered as four tools on the entrance page.
use crate::document::{Editor, Error};
use crate::signing;
mod files;
pub use files::FileRequest;
use office_core::{Document, FileEdit, Format, Id, edit_file_grouped, load, save};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

/// A contract is a .jmd with a place for names and seals, so its tool is read
/// from the document rather than from the file name.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tool {
    Document,
    Sheet,
    Slides,
    Contract,
}

impl Tool {
    fn of(doc: &Document) -> Self {
        match doc {
            Document::Doc(_) if !signing::parties(doc).is_empty() => Self::Contract,
            Document::Doc(_) => Self::Document,
            Document::Sheet(_) => Self::Sheet,
            Document::Slides(_) => Self::Slides,
        }
    }
    fn extension(self) -> &'static str {
        match self {
            Self::Document | Self::Contract => "jmd",
            Self::Sheet => "jsheet",
            Self::Slides => "jslide",
        }
    }
    fn template(self) -> &'static str {
        match self {
            Self::Document => include_str!("../samples/report.jmd"),
            Self::Sheet => include_str!("../samples/estimate.jsheet"),
            Self::Slides => include_str!("../samples/proposal.jslide"),
            Self::Contract => include_str!("../samples/contract.jmd"),
        }
    }
}

const SAMPLES: [(&str, Tool); 4] = [
    ("週次報告サンプル", Tool::Document),
    ("見積書サンプル", Tool::Sheet),
    ("提案スライドサンプル", Tool::Slides),
    ("業務委託契約書サンプル", Tool::Contract),
];

#[derive(Debug, Serialize)]
pub struct Entry {
    name: String,
    title: String,
    /// Milliseconds since 1970, from the file itself.
    modified: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool: Option<Tool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateRequest {
    tool: Tool,
    title: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CopyRequest {
    name: String,
    base_revision: String,
    edits: Vec<FileEdit>,
}

#[derive(Debug, Serialize)]
pub struct CopyReceipt {
    pub name: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub inverse: Vec<Vec<FileEdit>>,
}

pub struct Library {
    directory: PathBuf,
}

impl Library {
    /// Open a folder. The samples are added only to a folder without documents,
    /// so one that has been removed stays removed.
    pub fn open(directory: &Path) -> Result<Self, Error> {
        fs::create_dir_all(directory)?;
        let library = Self {
            directory: directory.canonicalize()?,
        };
        if library.names()?.is_empty() && library.trash_entries()?.is_empty() {
            for (name, tool) in SAMPLES {
                library.write_new(name, tool.extension(), load_template(tool)?)?;
            }
        }
        Ok(library)
    }

    fn names(&self) -> Result<Vec<String>, Error> {
        let mut names = Vec::new();
        for entry in fs::read_dir(&self.directory)? {
            let entry = entry?;
            if let Ok(name) = entry.file_name().into_string()
                && is_document(&name)
                && entry.path().is_file()
            {
                names.push(name);
            }
        }
        names.sort();
        Ok(names)
    }

    pub fn entries(&self) -> Result<Vec<Entry>, Error> {
        let entry = |name: String| {
            let path = self.directory.join(&name);
            let modified = fs::metadata(&path)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_millis() as u64);
            let (title, tool, error) = match self.editor(&name).and_then(|e| e.document()) {
                Ok(doc) => (doc.meta().title.clone(), Some(Tool::of(&doc)), None),
                // A damaged file stays visible with its reason.
                Err(e) => (name.clone(), None, Some(e.to_string())),
            };
            Entry {
                name,
                title,
                modified,
                tool,
                error,
            }
        };
        Ok(self.names()?.into_iter().map(entry).collect())
    }

    /// The editor for one file directly inside the folder.
    pub fn editor(&self, name: &str) -> Result<Editor, Error> {
        let missing = || {
            Error::new(
                404,
                format!("「{name}」はこの一覧にありません。入口から開き直してください。"),
            )
        };
        if !is_document(name) {
            return Err(missing());
        }
        let path = self.directory.join(name);
        // A link must not lead outside the folder being shared.
        match path.canonicalize() {
            Ok(real) if real.parent() == Some(&self.directory) => Editor::at(&path),
            Ok(_) => Err(missing()),
            Err(e) if e.kind() == ErrorKind::NotFound => Err(missing()),
            Err(e) => Err(e.into()),
        }
    }

    /// Start a document from the sample of its tool.
    pub fn create(&self, request: &CreateRequest) -> Result<String, Error> {
        let mut doc = load_template(request.tool)?;
        let title = request.title.trim();
        let now = chrono::Utc::now().fixed_offset();
        let meta = doc.meta_mut();
        meta.title = title.into();
        meta.tags.retain(|tag| tag != "サンプル");
        (meta.created_at, meta.updated_at) = (now, now);
        self.write_new(title, request.tool.extension(), doc)
    }

    /// Save the open document, with its pending edits, under another name.
    /// The original is unchanged and the copy is a document of its own.
    pub fn copy(&self, editor: &Editor, request: &CopyRequest) -> Result<CopyReceipt, Error> {
        let original = editor.unchanged(&request.base_revision)?;
        let (edited, inverse) =
            edit_file_grouped(&original, &request.edits).map_err(Error::edit)?;
        let doc = editor.decode(edited.as_deref().unwrap_or(&original))?;
        let extension = doc.format().name().to_owned();
        let name = request.name.trim();
        let name = name
            .strip_suffix(&format!(".{extension}"))
            .unwrap_or(name)
            .to_owned();
        Ok(CopyReceipt {
            name: self.write_new(&name, &extension, doc)?,
            inverse,
        })
    }

    fn write_new(&self, stem: &str, extension: &str, mut doc: Document) -> Result<String, Error> {
        check_stem(stem)?;
        let id = Id::generate().map_err(|e| Error::new(500, e))?;
        match &mut doc {
            Document::Doc(d) => d.header.id = id,
            Document::Sheet(s) => s.id = id,
            Document::Slides(s) => s.id = id,
        }
        let bytes = save(&doc, doc.save_mode()).map_err(|e| Error::new(422, e))?;
        let name = format!("{stem}.{extension}");
        let path = self.directory.join(&name);
        let _lock = office_core::snapshot::directory_lock(&self.directory)?;
        #[cfg(all(feature = "stress-hooks", debug_assertions))]
        office_core::stress_hooks::reach("library-checked");
        let mut file = fs::File::create_new(&path).map_err(|e| match e.kind() {
            ErrorKind::AlreadyExists => Error::new(
                409,
                format!("「{name}」は既にあります。別の名前を付けてください。"),
            ),
            _ => e.into(),
        })?;
        if let Err(e) = file.write_all(&bytes).and_then(|()| file.sync_all()) {
            let _ = fs::remove_file(&path);
            return Err(e.into());
        }
        Ok(name)
    }
}

fn load_template(tool: Tool) -> Result<Document, Error> {
    load(tool.template().as_bytes()).map_err(|e| Error::new(500, e))
}

fn is_document(name: &str) -> bool {
    let extension = Path::new(name).extension().and_then(|e| e.to_str());
    !name.starts_with('.')
        && !name.contains(['/', '\\'])
        && extension.and_then(Format::from_extension).is_some()
}

/// Names must also work when the folder is copied to Windows or macOS.
fn check_stem(stem: &str) -> Result<(), Error> {
    let problem = if stem.is_empty() {
        "名前を入力してください。"
    } else if stem.chars().count() > 60 {
        "名前は60文字以内にしてください。"
    } else if stem.starts_with('.')
        || stem.ends_with('.')
        || stem.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        || stem.chars().any(char::is_control)
    {
        "名前の先頭と末尾の「.」と、/ \\ : * ? \" < > | は使えません。"
    } else {
        return Ok(());
    };
    Err(Error::new(422, problem))
}
