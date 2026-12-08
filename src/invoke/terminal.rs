//! The commands of the terminal under the editor (`src-tauri/src/commands/terminal.rs`).

use super::*;

/// Event with what the shell wrote (text).
pub const TERMINAL_OUTPUT: &str = "terminal-output";
/// Event sent once the shell is gone (`exit`).
pub const TERMINAL_EXIT: &str = "terminal-exit";

/// Start the shell, `cols` × `rows`, in the project's folder.
pub async fn terminal_open(cols: u16, rows: u16) -> Result<(), String> {
    call("terminal_open", serde_json::json!({ "cols": cols, "rows": rows })).await
}

/// The keys typed, to the shell.
pub async fn terminal_write(data: &str) -> Result<(), String> {
    call("terminal_write", serde_json::json!({ "data": data })).await
}

pub async fn terminal_resize(cols: u16, rows: u16) -> Result<(), String> {
    call("terminal_resize", serde_json::json!({ "cols": cols, "rows": rows })).await
}

/// Stop the shell.
pub async fn terminal_close() -> Result<(), String> {
    call("terminal_close", serde_json::json!({})).await
}
