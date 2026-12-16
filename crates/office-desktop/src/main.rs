#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use office_desktop::{Documents, OpenDocument};
use office_web::{Evaluation, SaveRequest};
use tauri::{Manager, State, WebviewWindow};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};

#[tauri::command]
async fn open_document(
    window: WebviewWindow,
    documents: State<'_, Documents>,
    has_changes: bool,
) -> Result<Option<OpenDocument>, String> {
    let dialog = window.dialog();
    let Some(file) = dialog
        .file()
        .set_parent(&window)
        .add_filter("文書", &["jmd", "jsheet", "jslide"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    if !may_replace(&window, has_changes) {
        return Ok(None);
    }
    let path = file.into_path().map_err(|e| e.to_string())?;
    documents.open(&path).map(Some)
}

fn may_replace(window: &WebviewWindow, has_changes: bool) -> bool {
    !has_changes
        || window
            .dialog()
            .message("開いている文書の未保存の変更を破棄しますか？")
            .parent(window)
            .buttons(MessageDialogButtons::OkCancel)
            .blocking_show()
}

#[tauri::command]
async fn open_sample(
    window: WebviewWindow,
    documents: State<'_, Documents>,
    has_changes: bool,
) -> Result<Option<OpenDocument>, String> {
    let Some(file) = window
        .dialog()
        .file()
        .set_parent(&window)
        .add_filter("表計算", &["jsheet"])
        .set_file_name("見積書サンプル.jsheet")
        .blocking_save_file()
    else {
        return Ok(None);
    };
    if !may_replace(&window, has_changes) {
        return Ok(None);
    }
    let path = file.into_path().map_err(|e| e.to_string())?;
    documents.open_sample(&path).map(Some)
}

#[tauri::command]
async fn evaluate_document(
    documents: State<'_, Documents>,
    selection: u64,
    request: SaveRequest,
) -> Result<Evaluation, String> {
    documents.evaluate(selection, &request)
}

#[tauri::command]
async fn current_document(documents: State<'_, Documents>) -> Result<Option<OpenDocument>, String> {
    documents.current()
}

#[tauri::command]
async fn save_document(
    documents: State<'_, Documents>,
    selection: u64,
    request: SaveRequest,
) -> Result<OpenDocument, String> {
    documents.save(selection, &request)
}

#[tauri::command]
fn body_font(app: tauri::AppHandle, name: String) -> Result<tauri::ipc::Response, String> {
    let font = office_web::FontFile::body_file(&name).ok_or("対応していない字体です。")?;
    let resources = app
        .path()
        .resource_dir()
        .map_err(|e| e.to_string())?
        .join("fonts");
    let bytes = if resources.is_dir() {
        std::fs::read(resources.join(font.name())).map_err(|e| e.to_string())?
    } else {
        font.bytes().map_err(|e| e.to_string())?.to_vec()
    };
    Ok(tauri::ipc::Response::new(bytes))
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Documents::default())
        .invoke_handler(tauri::generate_handler![
            body_font,
            open_document,
            open_sample,
            evaluate_document,
            current_document,
            save_document
        ])
        .run(tauri::generate_context!())
        .expect("文書エディターを起動できませんでした");
}
