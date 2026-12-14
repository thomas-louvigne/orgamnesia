//! The S3 extension: its sync started for the open project with the settings the
//! window gives (stopped when they are not complete), each outcome sent to the
//! window as an event (`s3-synced`).

use tauri::{AppHandle, Emitter, State};

use crate::{lock, s3, AppState};

pub const S3_SYNCED: &str = "s3-synced";

/// (Re)start the sync of the open project with `cfg`; stop it when off, incomplete,
/// or for a page edited alone.
#[tauri::command]
pub fn s3_start(app: AppHandle, state: State<'_, AppState>, cfg: s3::S3) {
    let dir = lock(&state.project).as_ref().filter(|p| p.single_file().is_none()).map(|p| p.path.clone());
    let mut service = lock(&state.s3);
    // The one running stops first: never two syncs on the same folder
    *service = None;
    if let Some(dir) = dir.filter(|_| cfg.ready()) {
        *service = Some(s3::Service::start(dir.into(), cfg, move |r| { let _ = app.emit(S3_SYNCED, r); }));
    }
}

/// Sync now.
#[tauri::command]
pub fn s3_sync(state: State<'_, AppState>) {
    if let Some(s) = lock(&state.s3).as_ref() { s.now(); }
}
