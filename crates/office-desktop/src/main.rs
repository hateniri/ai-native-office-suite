#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use office_desktop::{Documents, OpenDocument};
use office_web::SaveRequest;
use tauri::{State, WebviewWindow};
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
    if has_changes
        && !dialog
            .message("開いている文書の未保存の変更を破棄しますか？")
            .parent(&window)
            .buttons(MessageDialogButtons::OkCancel)
            .blocking_show()
    {
        return Ok(None);
    }
    let path = file.into_path().map_err(|e| e.to_string())?;
    documents.open(&path).map(Some)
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

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Documents::default())
        .invoke_handler(tauri::generate_handler![
            open_document,
            current_document,
            save_document
        ])
        .run(tauri::generate_context!())
        .expect("文書エディターを起動できませんでした");
}
