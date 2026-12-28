//! The system clipboard, read and written by the application rather than by the
//! page: the webview only lets the page read a text it copied itself, not one
//! copied in another application.

use tauri::{AppHandle, State};

use super::Cmd;
use crate::AppState;

/// The text of the system clipboard; `None` when it holds none (or can't be read).
#[tauri::command]
pub async fn read_clipboard(app: AppHandle) -> Option<String> {
    let (tx, rx) = tokio::sync::oneshot::channel::<Option<String>>();
    imp::read(&app, tx);
    rx.await.ok().flatten()
}

/// Put `text` in the system clipboard; whether it went there.
#[tauri::command]
pub async fn write_clipboard(app: AppHandle, text: String) -> bool {
    let (tx, rx) = tokio::sync::oneshot::channel::<bool>();
    imp::write(&app, text, tx);
    rx.await.unwrap_or(false)
}

/// Save the image of the system clipboard in the project's assets; returns the link
/// to it from the page `page`, `None` when the clipboard holds no image.
#[tauri::command]
pub async fn paste_image(app: AppHandle, state: State<'_, AppState>, page: String) -> Cmd<Option<String>> {
    let (tx, rx) = tokio::sync::oneshot::channel::<Option<Vec<u8>>>();
    imp::read_image(&app, tx);
    let Some(png) = rx.await.ok().flatten() else { return Ok(None) };
    state.with_project(|p| p.paste_image(&page, &png)).map(Some)
}

/// The image of the clipboard, as a PNG (the terminal reads it so too).
#[cfg(not(target_os = "linux"))]
pub fn png() -> Option<Vec<u8>> {
    let found = arboard::Clipboard::new().ok()?.get_image().ok()?;
    let picture = image::RgbaImage::from_raw(found.width as u32, found.height as u32, found.bytes.into_owned())?;
    let mut png = std::io::Cursor::new(vec![]);
    picture.write_to(&mut png, image::ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

#[cfg(target_os = "linux")]
mod imp {
    use gtk::{gdk, Clipboard};
    use tauri::AppHandle;
    use tokio::sync::oneshot::Sender;

    // GTK is used from its own (main) thread only.
    pub fn read(app: &AppHandle, tx: Sender<Option<String>>) {
        let _ = app.run_on_main_thread(move || {
            Clipboard::get(&gdk::SELECTION_CLIPBOARD).request_text(move |_, text| {
                let _ = tx.send(text.map(str::to_string));
            });
        });
    }

    pub fn read_image(app: &AppHandle, tx: Sender<Option<Vec<u8>>>) {
        let _ = app.run_on_main_thread(move || {
            Clipboard::get(&gdk::SELECTION_CLIPBOARD).request_image(move |_, image| {
                let _ = tx.send(image.and_then(|i| i.save_to_bufferv("png", &[]).ok()));
            });
        });
    }

    pub fn write(app: &AppHandle, text: String, tx: Sender<bool>) {
        let _ = app.run_on_main_thread(move || {
            Clipboard::get(&gdk::SELECTION_CLIPBOARD).set_text(&text);
            let _ = tx.send(true);
        });
    }
}

#[cfg(not(target_os = "linux"))]
mod imp {
    use tauri::AppHandle;
    use tokio::sync::oneshot::Sender;

    // macOS' pasteboard (AppKit) is used from the main thread only.
    pub fn read(app: &AppHandle, tx: Sender<Option<String>>) {
        let _ = app.run_on_main_thread(move || {
            let _ = tx.send(arboard::Clipboard::new().and_then(|mut c| c.get_text()).ok());
        });
    }

    pub fn read_image(app: &AppHandle, tx: Sender<Option<Vec<u8>>>) {
        let _ = app.run_on_main_thread(move || { let _ = tx.send(super::png()); });
    }

    pub fn write(app: &AppHandle, text: String, tx: Sender<bool>) {
        let _ = app.run_on_main_thread(move || {
            let _ = tx.send(arboard::Clipboard::new().and_then(|mut c| c.set_text(text)).is_ok());
        });
    }
}
