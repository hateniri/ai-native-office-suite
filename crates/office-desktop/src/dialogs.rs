use std::path::PathBuf;
use tauri::WebviewWindow;

pub enum Picker {
    Document,
    Folder,
    Pdf(String),
}

#[cfg(target_os = "linux")]
mod platform {
    use super::*;
    use gtk::{FileChooserAction, ResponseType, prelude::*};
    use std::future::Future;

    // A Tauri window already owns GTK's main context. Create, show and finish
    // each transient dialog on that context while the WebView stays responsive.
    async fn on_gtk<T, F, Fut>(window: &WebviewWindow, action: F) -> Result<T, String>
    where
        T: Send + 'static,
        F: FnOnce(gtk::ApplicationWindow) -> Fut + Send + 'static,
        Fut: Future<Output = T> + 'static,
    {
        let owner = window.clone();
        let (tx, mut rx) = tauri::async_runtime::channel(1);
        window
            .run_on_main_thread(move || match owner.gtk_window() {
                Ok(parent) => {
                    gtk::glib::MainContext::default().spawn_local(async move {
                        let _ = tx.try_send(Ok(action(parent).await));
                    });
                }
                Err(e) => {
                    let _ = tx.try_send(Err(e.to_string()));
                }
            })
            .map_err(|e| e.to_string())?;
        rx.recv()
            .await
            .ok_or("ダイアログを表示できませんでした。")?
    }

    pub async fn pick(
        window: &WebviewWindow,
        folder: PathBuf,
        kind: Picker,
    ) -> Result<Option<PathBuf>, String> {
        on_gtk(window, move |parent| async move {
            let (title, action) = match &kind {
                Picker::Document => ("文書を開く", FileChooserAction::Open),
                Picker::Folder => ("フォルダーを選ぶ", FileChooserAction::SelectFolder),
                Picker::Pdf(_) => ("PDF に書き出す", FileChooserAction::Save),
            };
            let chooser =
                gtk::FileChooserNative::new(Some(title), Some(&parent), action, None, None);
            chooser.set_modal(true);
            chooser.set_current_folder(folder);
            let filter = gtk::FileFilter::new();
            match kind {
                Picker::Document => {
                    filter.set_name(Some("JKオフィスの文書"));
                    for ext in ["*.jmd", "*.jsheet", "*.jslide"] {
                        filter.add_pattern(ext);
                    }
                    chooser.add_filter(filter);
                }
                Picker::Pdf(name) => {
                    filter.set_name(Some("PDF"));
                    filter.add_pattern("*.pdf");
                    chooser.add_filter(filter);
                    chooser.set_current_name(&name);
                    chooser.set_do_overwrite_confirmation(true);
                }
                Picker::Folder => {}
            }
            let reply = chooser.run_future().await;
            chooser.hide();
            if reply == ResponseType::Accept {
                chooser.filename()
            } else {
                None
            }
        })
        .await
    }

    pub async fn confirm(
        window: &WebviewWindow,
        yes: &'static str,
        no: &'static str,
    ) -> Result<String, String> {
        on_gtk(window, move |parent| async move {
            let dialog = gtk::MessageDialog::new(
                Some(&parent),
                gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT,
                gtk::MessageType::Question,
                gtk::ButtonsType::None,
                "保存していない変更があります。",
            );
            dialog.set_title(office_desktop::APP_NAME);
            dialog.add_button(no, ResponseType::No);
            dialog.add_button("キャンセル", ResponseType::Cancel);
            dialog.add_button(yes, ResponseType::Yes);
            dialog.set_default_response(ResponseType::Cancel);
            let action = match dialog.run_future().await {
                ResponseType::Yes => "save",
                ResponseType::No => "discard",
                _ => "cancel",
            };
            dialog.close();
            action.to_owned()
        })
        .await
    }
}
#[cfg(not(target_os = "linux"))]
mod platform {
    use super::*;
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogResult};
    pub async fn pick(
        window: &WebviewWindow,
        folder: PathBuf,
        kind: Picker,
    ) -> Result<Option<PathBuf>, String> {
        let dialog = window
            .dialog()
            .file()
            .set_parent(window)
            .set_directory(folder);
        let (tx, mut rx) = tauri::async_runtime::channel(1);
        let done = move |result| {
            let _ = tx.try_send(result);
        };
        match kind {
            Picker::Document => dialog
                .add_filter("JKオフィスの文書", &["jmd", "jsheet", "jslide"])
                .pick_file(done),
            Picker::Folder => dialog.pick_folder(done),
            Picker::Pdf(name) => dialog
                .add_filter("PDF", &["pdf"])
                .set_file_name(name)
                .save_file(done),
        };
        rx.recv()
            .await
            .ok_or("選択を受け取れませんでした。")?
            .map(|file| file.into_path().map_err(|e| e.to_string()))
            .transpose()
    }
    pub async fn confirm(
        window: &WebviewWindow,
        yes: &'static str,
        no: &'static str,
    ) -> Result<String, String> {
        let (tx, mut rx) = tauri::async_runtime::channel(1);
        window
            .dialog()
            .message("保存していない変更があります。")
            .parent(window)
            .title(office_desktop::APP_NAME)
            .buttons(MessageDialogButtons::YesNoCancelCustom(
                yes.into(),
                no.into(),
                "キャンセル".into(),
            ))
            .show_with_result(move |r| {
                let _ = tx.try_send(r);
            });
        Ok(match rx.recv().await {
            Some(MessageDialogResult::Yes) => "save",
            Some(MessageDialogResult::No) => "discard",
            Some(MessageDialogResult::Custom(s)) if s == yes => "save",
            Some(MessageDialogResult::Custom(s)) if s == no => "discard",
            _ => "cancel",
        }
        .into())
    }
}
pub use platform::{confirm, pick};
