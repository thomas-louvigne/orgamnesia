//! The terminal under the editor: the user's shell started in the project's
//! folder, what it writes sent to the window as events (`terminal-output`, then
//! `terminal-exit`), the keys typed and the size given back to it.

use tauri::{AppHandle, Emitter, State};

use super::Cmd;
use crate::{lock, terminal::Terminal, AppState};

pub const TERMINAL_OUTPUT: &str = "terminal-output";
pub const TERMINAL_EXIT: &str = "terminal-exit";

/// The number of the last shell started: the end of one replaced since (killed
/// by `terminal_open`) is not told, else it would close the new one's terminal.
static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Start the shell of the settings (the one running before is stopped), in their
/// folder of the project (its root by default), else the home folder.
#[tauri::command]
pub async fn terminal_open(app: AppHandle, state: State<'_, AppState>, cols: u16, rows: u16) -> Cmd<()> {
    let prefs = state.prefs();
    let dir = lock(&state.project).as_ref().map(|p| prefs.terminal_dir(std::path::Path::new(&p.path)))
        .or_else(crate::home_dir)
        .unwrap_or_else(|| ".".into());
    use std::sync::atomic::Ordering;
    let out = app.clone();
    let this = LAST.fetch_add(1, Ordering::Relaxed) + 1;
    // Sent as text (bytes would be a JSON array of numbers, several times bigger),
    // a character cut at the end of a read kept for the next one
    let mut rest = Vec::new();
    let terminal = Terminal::start(&prefs.terminal_shell, &dir, cols, rows,
        move |bytes| {
            rest.extend_from_slice(bytes);
            let whole = whole_chars(&rest);
            let _ = out.emit(TERMINAL_OUTPUT, String::from_utf8_lossy(&rest[..whole]));
            rest.drain(..whole);
        },
        move || if LAST.load(Ordering::Relaxed) == this { let _ = app.emit(TERMINAL_EXIT, ()); })?;
    *lock(&state.terminal) = Some(terminal);
    Ok(())
}

/// How many bytes of `bytes` are whole characters: all, but a UTF-8 character
/// cut at the end.
pub(crate) fn whole_chars(bytes: &[u8]) -> usize {
    let n = bytes.len();
    for back in 1..=n.min(3) {
        let b = bytes[n - back];
        // The first byte of the last character: as long as the bytes after it?
        if b & 0xC0 != 0x80 {
            let len = match b { 0xC0..=0xDF => 2, 0xE0..=0xEF => 3, 0xF0..=0xF7 => 4, _ => 1 };
            return if len > back { n - back } else { n };
        }
    }
    n
}

/// The keys typed in the terminal.
#[tauri::command]
pub async fn terminal_write(state: State<'_, AppState>, data: String) -> Cmd<()> {
    if let Some(t) = lock(&state.terminal).as_mut() { t.write(data.as_bytes())?; }
    Ok(())
}

#[tauri::command]
pub async fn terminal_resize(state: State<'_, AppState>, cols: u16, rows: u16) -> Cmd<()> {
    if let Some(t) = lock(&state.terminal).as_ref() { t.resize(cols, rows)?; }
    Ok(())
}

/// Stop the shell (the extension turned off).
#[tauri::command]
pub async fn terminal_close(state: State<'_, AppState>) -> Cmd<()> {
    *lock(&state.terminal) = None;
    Ok(())
}
