#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod dialogs;
mod menu;

use office_desktop::{APP_NAME, Workspace, launch_file, supported};
use office_web::{DESKTOP_ORIGIN, DESKTOP_WEB_ORIGIN, Response};
use std::{
    borrow::Cow,
    collections::{BTreeMap, VecDeque},
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};
use tauri::{
    AppHandle, DragDropEvent, Manager, RunEvent, State, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

struct Session {
    workspace: Workspace,
    pending: BTreeMap<u64, (PathBuf, bool)>,
    external: VecDeque<PathBuf>,
    serial: u64,
    last_pdf: Option<PathBuf>,
    fullscreen_before_play: Option<bool>,
    temporary: tempfile::TempDir,
}
struct Desktop(Mutex<Session>);
impl Desktop {
    fn lock(&self) -> Result<MutexGuard<'_, Session>, String> {
        self.0
            .lock()
            .map_err(|_| "文書の状態を取得できません。".into())
    }
}
fn send_menu(window: &WebviewWindow, command: &str) {
    if let Ok(detail) = serde_json::to_string(command) {
        let _ = window.eval(format!(
            "window.dispatchEvent(new CustomEvent('jk-menu',{{detail:{detail}}}))"
        ));
    }
}
fn external(app: &AppHandle, path: PathBuf) {
    let Some(state) = app.try_state::<Desktop>() else {
        return;
    };
    if let Ok(mut session) = state.lock() {
        session.external.push_back(path);
    }
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.set_focus();
        send_menu(&window, "external");
    }
}
#[tauri::command]
fn shell_ready(state: State<Desktop>) -> Result<bool, String> {
    Ok(!state.lock()?.external.is_empty())
}

#[tauri::command]
async fn pick_location(
    kind: String,
    window: WebviewWindow,
    state: State<'_, Desktop>,
) -> Result<Option<u64>, String> {
    let dir = kind == "folder";
    let path = if kind == "external" {
        state.lock()?.external.pop_front()
    } else {
        let folder = state.lock()?.workspace.folder().to_owned();
        let picker = match kind.as_str() {
            "open" => dialogs::Picker::Document,
            "folder" => dialogs::Picker::Folder,
            _ => return Err("選択方法が不正です。".into()),
        };
        dialogs::pick(&window, folder, picker).await?
    };
    let Some(path) = path else { return Ok(None) };
    if !dir && !supported(&path) {
        return Err("この種類のファイルは開けません。".into());
    }
    let mut session = state.lock()?;
    session.serial += 1;
    let token = session.serial;
    session.pending.insert(token, (path, dir));
    Ok(Some(token))
}
#[tauri::command]
fn finish_open(
    token: u64,
    approved: bool,
    generation: u64,
    state: State<Desktop>,
) -> Result<Option<String>, String> {
    let mut session = state.lock()?;
    let (path, dir) = session
        .pending
        .remove(&token)
        .ok_or("選択の有効期限が切れました。")?;
    if !approved {
        return Ok(None);
    }
    if session.workspace.generation() != generation {
        return Err("作業フォルダーが切り替わりました。".into());
    }
    let page = session.workspace.activate(&path, dir)?;
    session.last_pdf = None;
    Ok(Some(page))
}
#[tauri::command]
async fn confirm_leave(window: WebviewWindow, close: bool) -> Result<String, String> {
    let (yes, no) = if close {
        ("保存して閉じる", "保存せずに閉じる")
    } else {
        ("保存して開く", "保存せずに開く")
    };
    dialogs::confirm(&window, yes, no).await
}
#[tauri::command]
fn close_window(window: WebviewWindow) -> Result<(), String> {
    window.destroy().map_err(|e| e.to_string())
}

fn write_pdf(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = tempfile::NamedTempFile::new_in(path.parent().ok_or("保存先がありません。")?)
        .map_err(|e| e.to_string())?;
    file.write_all(bytes).map_err(|e| e.to_string())?;
    file.persist(path).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn save_pdf(
    window: WebviewWindow,
    state: State<'_, Desktop>,
    generation: u64,
    name: String,
    print: bool,
) -> Result<bool, String> {
    let (bytes, folder) = {
        let session = state.lock()?;
        (
            session.workspace.pdf(generation, &name)?,
            session.workspace.folder().to_owned(),
        )
    };

    let mut file_name = PathBuf::from(&name);
    file_name.set_extension("pdf");
    let file_name = file_name
        .file_name()
        .ok_or("PDF の名前が不正です。")?
        .to_string_lossy();
    if print {
        let session = state.lock()?;
        let directory = tempfile::tempdir_in(session.temporary.path())
            .map_err(|e| e.to_string())?
            .keep();
        let path = directory.join(file_name.as_ref());
        fs::write(&path, bytes).map_err(|e| e.to_string())?;
        open::that_detached(&path).map_err(|e| e.to_string())?;
    } else {
        let Some(path) = dialogs::pick(
            &window,
            folder,
            dialogs::Picker::Pdf(file_name.into_owned()),
        )
        .await?
        else {
            return Ok(false);
        };
        if path
            .extension()
            .and_then(|s| s.to_str())
            .is_none_or(|s| !s.eq_ignore_ascii_case("pdf"))
        {
            return Err("拡張子 .pdf で保存してください。".into());
        }
        write_pdf(&path, &bytes)?;
        let mut session = state.lock()?;
        if session.workspace.generation() == generation {
            session.last_pdf = Some(path);
        }
    }
    Ok(true)
}
#[tauri::command]
fn open_pdf(state: State<Desktop>) -> Result<(), String> {
    let session = state.lock()?;
    open::that_detached(
        session
            .last_pdf
            .as_ref()
            .ok_or("先に PDF を書き出してください。")?,
    )
    .map_err(|e| e.to_string())
}
#[tauri::command]
fn edit_context(window: WebviewWindow, menus: State<menu::Menus>) -> Result<(), String> {
    window.popup_menu(&menus.edit).map_err(|e| e.to_string())
}

#[tauri::command]
fn presentation_window(
    window: WebviewWindow,
    state: State<Desktop>,
    active: bool,
) -> Result<(), String> {
    let mut session = state.lock()?;
    if active && session.fullscreen_before_play.is_none() {
        let previous = window.is_fullscreen().map_err(|e| e.to_string())?;
        window.set_fullscreen(true).map_err(|e| e.to_string())?;
        #[cfg(not(target_os = "macos"))]
        if let Err(error) = window.hide_menu() {
            let _ = window.set_fullscreen(previous);
            return Err(error.to_string());
        }
        session.fullscreen_before_play = Some(previous);
    } else if !active && let Some(previous) = session.fullscreen_before_play {
        #[cfg(not(target_os = "macos"))]
        window.show_menu().map_err(|e| e.to_string())?;
        window.set_fullscreen(previous).map_err(|e| e.to_string())?;
        session.fullscreen_before_play = None;
    }
    Ok(())
}

fn own(url: &tauri::Url) -> bool {
    let origin = &url[..url::Position::BeforePath];
    origin == DESKTOP_ORIGIN || origin == DESKTOP_WEB_ORIGIN
}

fn main() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            if let Some(path) = launch_file(args.into_iter().map(Into::into), Path::new(&cwd)) {
                external(app, path);
            } else if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .register_asynchronous_uri_scheme_protocol("jkoffice", |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            tauri::async_runtime::spawn_blocking(move || {
                let state = app.state::<Desktop>();
                let response = match state.lock() {
                    Ok(session) => session.workspace.handle(request),
                    Err(e) => Response::builder()
                        .status(500)
                        .body(Cow::Owned(e.into_bytes()))
                        .unwrap(),
                };
                responder.respond(response);
            });
        })
        .setup(|app| {
            let paths = app.path();
            let documents = paths
                .document_dir()
                .or_else(|_| paths.home_dir().map(|dir| dir.join("Documents")))?;
            let workspace = Workspace::restore(&documents, &paths.app_config_dir()?)?;
            let mut external = VecDeque::new();
            if let Some(path) = launch_file(std::env::args_os(), &std::env::current_dir()?) {
                external.push_back(path);
            }
            app.manage(Desktop(Mutex::new(Session {
                workspace,
                pending: BTreeMap::new(),
                external,
                serial: 0,
                last_pdf: None,
                fullscreen_before_play: None,
                temporary: tempfile::tempdir()?,
            })));
            let (menu, items) = menu::build(app.handle())?;
            app.set_menu(menu)?;
            app.manage(items);
            WebviewWindowBuilder::new(
                app,
                "main",
                WebviewUrl::CustomProtocol(DESKTOP_ORIGIN.parse()?),
            )
            .title(APP_NAME)
            .inner_size(1280., 800.)
            .min_inner_size(1280., 640.)
            .devtools(cfg!(debug_assertions))
            .zoom_hotkeys_enabled(false)
            .on_navigation(own)
            .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
            .on_document_title_changed(|window, title| {
                if let Ok(url) = window.url() {
                    let _ = window
                        .state::<menu::Menus>()
                        .play
                        .set_enabled(url.path().trim_end_matches('/').ends_with(".jslide"));
                    let name = if url.path() == "/" { APP_NAME } else { &title };
                    let _ = window.set_title(name);
                }
            })
            .build()?;
            Ok(())
        })
        .on_menu_event(|app, event| {
            if let Some(window) = app.get_webview_window("main") {
                match event.id().as_ref() {
                    "quit" => send_menu(&window, "close"),
                    id @ ("new" | "open" | "folder" | "save" | "save-as" | "pdf" | "print"
                    | "close" | "undo" | "redo" | "play") => send_menu(&window, id),
                    _ => {}
                }
            }
        })
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                if let Some(view) = window.get_webview_window("main") {
                    api.prevent_close();
                    send_menu(&view, "close");
                }
            }
            // Wry dispatches a drop on the single main WebView as a window event.
            WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) => {
                if let Some(path) = paths.first() {
                    external(window.app_handle(), path.to_owned());
                }
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            pick_location,
            finish_open,
            confirm_leave,
            close_window,
            save_pdf,
            open_pdf,
            edit_context,
            presentation_window,
            shell_ready
        ])
        .build(tauri::generate_context!())
        .expect("JKオフィスを起動できませんでした");
    app.run(|app, event| match event {
        #[cfg(target_os = "macos")]
        RunEvent::Opened { urls } => {
            for url in urls {
                if let Ok(path) = url.to_file_path() {
                    external(app, path);
                }
            }
        }
        RunEvent::ExitRequested { api, .. } => {
            if let Some(w) = app.get_webview_window("main") {
                api.prevent_exit();
                send_menu(&w, "close");
            }
        }
        _ => {}
    });
}
