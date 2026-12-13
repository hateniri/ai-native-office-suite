use office_web::{Editor, Evaluation, SaveRequest, View};
use serde::Serialize;
use std::{
    path::Path,
    sync::{Mutex, MutexGuard},
};

#[derive(Debug, Serialize)]
pub struct OpenDocument {
    selection: u64,
    #[serde(flatten)]
    view: View,
}

#[derive(Default)]
struct ActiveFile {
    selection: u64,
    editor: Option<Editor>,
}

/// The single editor window may save only the file selected by its native picker.
#[derive(Default)]
pub struct Documents(Mutex<ActiveFile>);

impl Documents {
    fn active(&self) -> Result<MutexGuard<'_, ActiveFile>, String> {
        self.0
            .lock()
            .map_err(|_| "文書の状態を取得できませんでした。".into())
    }

    pub fn open(&self, path: &Path) -> Result<OpenDocument, String> {
        let (editor, view) = Editor::open_with_view(path)
            .map_err(|e| format!("{} を開けませんでした。{e}", path.display()))?;
        let mut active = self.active()?;
        active.selection += 1;
        active.editor = Some(editor);
        Ok(OpenDocument {
            selection: active.selection,
            view,
        })
    }

    pub fn current(&self) -> Result<Option<OpenDocument>, String> {
        let active = self.active()?;
        active
            .editor
            .as_ref()
            .map(|editor| {
                let view = editor.get().map_err(|e| e.to_string())?;
                Ok(OpenDocument {
                    selection: active.selection,
                    view,
                })
            })
            .transpose()
    }

    /// Create the bundled estimate and make it the active file.
    pub fn open_sample(&self, path: &Path) -> Result<OpenDocument, String> {
        office_web::create_sample(path)
            .map_err(|e| format!("{} を作成できませんでした。{e}", path.display()))?;
        self.open(path)
    }

    pub fn evaluate(&self, selection: u64, request: &SaveRequest) -> Result<Evaluation, String> {
        self.selected(selection, |editor| editor.evaluate(request))
    }

    pub fn save(&self, selection: u64, request: &SaveRequest) -> Result<OpenDocument, String> {
        let view = self.selected(selection, |editor| editor.save(request))?;
        Ok(OpenDocument { selection, view })
    }

    fn selected<T>(
        &self,
        selection: u64,
        run: impl FnOnce(&Editor) -> Result<T, office_web::EditorError>,
    ) -> Result<T, String> {
        let active = self.active()?;
        let editor = active.editor.as_ref().ok_or("先に文書を開いてください。")?;
        // Two different files can have the same base revision (identical bytes).
        if selection != active.selection {
            return Err("開いている文書が切り替わりました。再読み込みしてください。".into());
        }
        run(editor).map_err(|e| e.to_string())
    }
}
