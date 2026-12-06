use office_core::{Document, Format, load, operations::Problem};
use std::{
    fs,
    path::{Component, Path, PathBuf},
};

pub struct Workspace {
    pub root: PathBuf,
    pdf_assets: office_pdf::PdfAssets,
    pdf_profile: Option<PathBuf>,
}
impl Workspace {
    pub fn new(path: &Path) -> std::io::Result<Self> {
        let root = path.canonicalize()?;
        if !root.is_dir() {
            return Err(std::io::Error::other(
                "ワークスペースのディレクトリを指定してください。",
            ));
        }
        let office_pdf::Backend::Krilla(pdf_assets) = match std::env::var_os("OFFICE_PDF_BACKEND") {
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
            pdf_assets,
            pdf_profile,
        })
    }

    pub fn render_archive(
        &self,
        doc: &Document,
        source: &office_pdf::ArchiveSource<'_>,
    ) -> Result<(Vec<u8>, usize), Box<dyn std::error::Error>> {
        let mut assets = self.pdf_assets.clone();
        if let Some(path) = &self.pdf_profile {
            // Read at the action boundary so a repaired configuration can be retried.
            assets.srgb_profile = fs::read(path)
                .map_err(|e| format!("sRGB ICC プロファイル {}: {e}", path.display()))?
                .into();
        }
        office_pdf::Backend::Krilla(assets).render(doc, office_pdf::PdfOutput::Finalized(source))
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
    pub fn files(&self, dir: &Path) -> Result<Vec<PathBuf>, Problem> {
        self.walk(dir, false)
    }
    pub fn state_files(&self) -> Result<Vec<PathBuf>, Problem> {
        self.walk(&self.root, true)
    }
    fn walk(&self, dir: &Path, state_files: bool) -> Result<Vec<PathBuf>, Problem> {
        if !dir.starts_with(&self.root) || !dir.is_dir() {
            return Err(Problem::invalid(
                "/path",
                "ワークスペース内のディレクトリを指定してください。",
            ));
        }
        let mut todo = vec![dir.to_path_buf()];
        let mut out = vec![];
        while let Some(folder) = todo.pop() {
            for entry in fs::read_dir(folder).map_err(|e| Problem::invalid("/path", e))? {
                let e = entry.map_err(|e| Problem::invalid("/path", e))?;
                let kind = e.file_type().map_err(|e| Problem::invalid("/path", e))?;
                let path = e.path();
                if e.file_name().to_string_lossy().starts_with('.') {
                    if state_files
                        && kind.is_file()
                        && e.file_name() == office_core::snapshot::STATE_FILE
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
