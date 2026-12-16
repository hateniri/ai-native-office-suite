#[cfg(target_os = "macos")]
use office_desktop::APP_NAME;
use tauri::{
    AppHandle,
    menu::{Menu, MenuItem, PredefinedMenuItem, Submenu},
};

pub struct Menus {
    pub play: MenuItem<tauri::Wry>,
    pub edit: Menu<tauri::Wry>,
}

pub fn build(app: &AppHandle) -> tauri::Result<(Menu<tauri::Wry>, Menus)> {
    let bar = Menu::new(app)?;
    #[cfg(target_os = "macos")]
    {
        let app_menu = Submenu::new(app, APP_NAME, true)?;
        app_menu.append(&PredefinedMenuItem::about(
            app,
            Some("JKオフィスについて"),
            Some(tauri::menu::AboutMetadata {
                name: Some(APP_NAME.into()),
                ..Default::default()
            }),
        )?)?;
        app_menu.append(&MenuItem::with_id(
            app,
            "quit",
            "JKオフィスを終了",
            true,
            Some("Cmd+Q"),
        )?)?;
        bar.append(&app_menu)?;
    }
    let file = Submenu::new(app, "ファイル", true)?;
    for (id, title, shortcut) in [
        ("new", "新規", Some("CmdOrCtrl+N")),
        ("open", "開く", Some("CmdOrCtrl+O")),
        ("folder", "フォルダーを選ぶ", None),
        ("save", "保存", Some("CmdOrCtrl+S")),
        ("save-as", "別名で保存", Some("CmdOrCtrl+Shift+S")),
        ("pdf", "PDF に書き出す", None),
        ("print", "印刷", Some("CmdOrCtrl+P")),
        ("close", "閉じる", Some("CmdOrCtrl+W")),
    ] {
        file.append(&MenuItem::with_id(app, id, title, true, shortcut)?)?;
    }
    let edit = Submenu::new(app, "編集", true)?;
    // Keyboard undo belongs to the focused input method or the document history.
    // Do not register a native accelerator which would consume that keystroke first.
    for (id, title) in [("undo", "元に戻す"), ("redo", "やり直し")] {
        edit.append(&MenuItem::with_id(app, id, title, true, None::<&str>)?)?;
    }
    let context = Menu::new(app)?;
    for item in [
        PredefinedMenuItem::cut(app, Some("切り取り"))?,
        PredefinedMenuItem::copy(app, Some("コピー"))?,
        PredefinedMenuItem::paste(app, Some("貼り付け"))?,
        PredefinedMenuItem::select_all(app, Some("すべて選択"))?,
    ] {
        edit.append(&item)?;
        context.append(&item)?;
    }
    let view = Submenu::new(app, "表示", true)?;
    let play = MenuItem::with_id(app, "play", "全画面再生", false, None::<&str>)?;
    view.append(&play)?;
    bar.append_items(&[&file, &edit, &view])?;
    Ok((
        bar,
        Menus {
            play,
            edit: context,
        },
    ))
}
