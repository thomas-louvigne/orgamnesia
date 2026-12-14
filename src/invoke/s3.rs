//! The commands of the S3 extension (`src-tauri/src/commands/s3.rs`).

use super::*;

/// Event with the outcome of each sync.
pub const S3_SYNCED: &str = "s3-synced";

/// (Re)start the sync of the open project with these settings (stopped when off).
pub async fn s3_start(cfg: &orgamnesia_core::s3::S3) -> Result<(), String> {
    call("s3_start", serde_json::json!({ "cfg": cfg })).await
}

/// Sync now.
pub async fn s3_sync() -> Result<(), String> {
    call("s3_sync", serde_json::json!({})).await
}
