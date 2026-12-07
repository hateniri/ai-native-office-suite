use office_core::{Document, Format, load, operations::Problem};
use std::{
    fs, io,
    path::{Component, Path, PathBuf},
};

pub struct Workspace {
    pub root: PathBuf,
    pdf_backend: office_pdf::Backend,
    pdf_profile: Option<PathBuf>,
    #[cfg(test)]
    pub after_render: Option<fn(&Path)>,
}
impl Workspace {
    pub fn new(path: &Path) -> std::io::Result<Self> {
        let root = path.canonicalize().map_err(|e| path_error(path, e))?;
        if !root.metadata().map_err(|e| path_error(path, e))?.is_dir() {
            return Err(path_error(
                path,
                io::Error::other("ワークスペースのディレクトリを指定してください。"),
            ));
        }
        let pdf_backend = match std::env::var_os("OFFICE_PDF_BACKEND") {
            None => office_pdf::Backend::default(),
            Some(name) => name
                .to_str()
                .unwrap_or("")
                .parse()
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?,
        };
        let pdf_profile = std::env::var_os("OFFICE_PDFA_SRGB_ICC").map(PathBuf::from);
        if let Some(path) = &pdf_profile {
            office_pdf::PdfAssets::validate_srgb_file(path).map_err(|e| {
                std::io::Error::new(
                    e.kind(),
                    format!("OFFICE_PDFA_SRGB_ICC ({}): {e}", path.display()),
                )
            })?;
        }
        Ok(Self {
            root,
            pdf_backend,
            pdf_profile,
            #[cfg(test)]
            after_render: None,
        })
    }

    pub fn render_archive(
        &self,
        doc: &Document,
        source: &office_pdf::ArchiveSource<'_>,
    ) -> Result<(Vec<u8>, usize), Box<dyn std::error::Error>> {
        if let Some(path) = &self.pdf_profile {
            office_pdf::PdfAssets::validate_srgb_file(path)
                .map_err(|e| format!("sRGB ICC プロファイル {}: {e}", path.display()))?;
        }
        let archive = self
            .pdf_backend
            .render(doc, office_pdf::PdfOutput::Finalized(source))?;
        #[cfg(test)]
        if let Some(after_render) = self.after_render {
            after_render(&self.root);
        }
        Ok(archive)
    }
    pub fn path(&self, name: &str) -> Result<PathBuf, Problem> {
        let mut result = self.root.clone();
        for part in Path::new(name).components() {
            match part {
                Component::CurDir => continue,
                Component::Normal(p) if !p.to_string_lossy().starts_with('.') => result.push(p),
                _ => return Err(denied()),
            }
            let meta = result
                .symlink_metadata()
                .map_err(|_| Problem::missing("/path", name))?;
            if meta.file_type().is_symlink() {
                return Err(denied());
            }
        }
        Ok(result)
    }
    pub fn startup_files(&self) -> io::Result<Vec<PathBuf>> {
        self.walk(&self.root, false)
            .map_err(|(path, error)| path_error(&path, error))
    }
    pub fn files(&self, dir: &Path) -> Result<Vec<PathBuf>, Problem> {
        self.walk(dir, false).map_err(listing_problem)
    }
    pub fn state_files(&self) -> Result<Vec<PathBuf>, Problem> {
        self.walk(&self.root, true).map_err(listing_problem)
    }
    fn walk(&self, dir: &Path, state_files: bool) -> Result<Vec<PathBuf>, (PathBuf, io::Error)> {
        if !dir.starts_with(&self.root) || !dir.is_dir() {
            return Err((
                dir.to_owned(),
                io::Error::other("ワークスペース内のディレクトリを指定してください。"),
            ));
        }
        let mut todo = vec![dir.to_path_buf()];
        let mut out = vec![];
        while let Some(folder) = todo.pop() {
            let folder_error = |e| (folder.clone(), e);
            for entry in fs::read_dir(&folder).map_err(folder_error)? {
                let entry = entry.map_err(folder_error)?;
                let path = entry.path();
                let kind = entry.file_type().map_err(|e| (path.clone(), e))?;
                if entry.file_name().to_string_lossy().starts_with('.') {
                    if state_files
                        && kind.is_file()
                        && entry.file_name() == office_core::snapshot::STATE_FILE
                    {
                        out.push(path);
                    }
                    continue;
                }
                if kind.is_dir() {
                    todo.push(path);
                } else if !state_files && kind.is_file() && format(&path).is_some() {
                    out.push(path);
                }
            }
        }
        out.sort();
        Ok(out)
    }
    pub fn identify(&self, args: &serde_json::Value) -> Result<PathBuf, Problem> {
        if let Some(id) = args["document_id"].as_str() {
            let target = id
                .parse::<office_core::Id>()
                .map_err(|e| Problem::invalid("/document_id", e))?;
            let mut found = None;
            for file in self.files(&self.root)? {
                if read(&file).is_some_and(|d| d.id() == target) && found.replace(file).is_some() {
                    return Err(Problem::invalid(
                        "/document_id",
                        "同じ文書 ID が複数あります。相対 path で指定してください。",
                    ));
                }
            }
            found.ok_or_else(|| Problem::missing("/document_id", id))
        } else {
            let p = self.path(args["path"].as_str().unwrap_or(""))?;
            if !p.is_file() || format(&p).is_none() {
                return Err(Problem::unsupported(
                    "文書の拡張子は .jmd、.jsheet、.jslide です。",
                ));
            }
            Ok(p)
        }
    }
}
pub(super) fn path_error(path: &Path, error: io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("{}: {error}", path.display()))
}
fn listing_problem((_, error): (PathBuf, io::Error)) -> Problem {
    Problem::invalid("/path", error)
}
fn denied() -> Problem {
    Problem {
        code: "permission_denied",
        kind: None,
        location: "/path".into(),
        message: "ワークスペース内の通常の相対パスを指定してください。".into(),
    }
}
fn format(path: &Path) -> Option<Format> {
    Format::from_extension(path.extension()?.to_str()?)
}
pub fn read(path: &Path) -> Option<Document> {
    let doc = load(&fs::read(path).ok()?).ok()?;
    (Some(doc.format()) == format(path)).then_some(doc)
}
