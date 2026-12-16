use office_web::{DESKTOP_ORIGIN, Editor, Library, Request, Response, desktop_request};
use std::{
    borrow::Cow,
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

pub const APP_NAME: &str = "JKオフィス";
pub type SchemeResponse = Response<Cow<'static, [u8]>>;

pub struct Workspace {
    library: Library,
    folder: PathBuf,
    config: PathBuf,
    generation: u64,
}

impl Workspace {
    pub fn restore(documents: &Path, config: &Path) -> Result<Self, String> {
        let location = config.join("workspace.json");
        let saved = fs::read(&location)
            .ok()
            .and_then(|b| serde_json::from_slice::<PathBuf>(&b).ok());
        let folder = saved
            .filter(|dir| dir.is_dir())
            .unwrap_or_else(|| documents.join(APP_NAME));
        let library = Library::open(&folder).map_err(|e| e.to_string())?;
        Ok(Self {
            library,
            folder: folder.canonicalize().map_err(|e| e.to_string())?,
            config: location,
            generation: 1,
        })
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// A picker, OS association or drop supplies this path. Validate the
    /// document before replacing the current folder or its persisted location.
    pub fn activate(&mut self, selected: &Path, directory: bool) -> Result<String, String> {
        let path = selected
            .canonicalize()
            .map_err(|e| format!("{} を開けませんでした。{e}", selected.display()))?;
        let (folder, page) = if directory {
            if !path.is_dir() {
                return Err("フォルダーを選んでください。".into());
            }
            (path.as_path(), "/".into())
        } else {
            if !supported(&path) {
                return Err("この種類のファイルは開けません。".into());
            }
            let parent = path
                .parent()
                .ok_or("ファイルの親フォルダーがありません。")?;
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .ok_or("ファイル名を読み取れません。")?;
            Editor::open_with_view(&path).map_err(|e| e.to_string())?;
            let mut url = url::Url::parse(DESKTOP_ORIGIN).expect("fixed application origin");
            url.path_segments_mut()
                .expect("hierarchical URL")
                .extend(["files", name, ""]);
            (parent, url.path().to_owned())
        };
        if self.folder != folder {
            let next = Library::open(folder).map_err(|e| e.to_string())?;
            self.remember(folder)?;
            self.library = next;
            self.folder = folder.to_owned();
        } else if !self.config.is_file() {
            self.remember(folder)?;
        }
        self.generation += 1;
        Ok(page)
    }

    fn remember(&self, folder: &Path) -> Result<(), String> {
        let parent = self
            .config
            .parent()
            .ok_or("設定の保存先を取得できません。")?;
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        let mut file = NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
        serde_json::to_writer(&mut file, folder).map_err(|e| e.to_string())?;
        file.flush().map_err(|e| e.to_string())?;
        file.persist(&self.config).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn handle(&self, request: Request<Vec<u8>>) -> SchemeResponse {
        desktop_request(&self.library, self.generation, request)
    }

    pub fn pdf(&self, generation: u64, name: &str) -> Result<Vec<u8>, String> {
        if self.generation != generation {
            return Err("開いている文書が切り替わりました。".into());
        }
        self.library
            .editor(name)
            .and_then(|editor| editor.pdf())
            .map_err(|e| e.to_string())
    }
}

pub fn supported(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| matches!(ext, "jmd" | "jsheet" | "jslide"))
}
/// The first argument names the executable. A relative association path is
/// resolved in the sender's working directory, including on second launch.
pub fn launch_file(
    args: impl IntoIterator<Item = std::ffi::OsString>,
    cwd: &Path,
) -> Option<PathBuf> {
    args.into_iter()
        .skip(1)
        .find(|arg| !arg.to_string_lossy().starts_with('-'))
        .map(|arg| cwd.join(arg))
}
