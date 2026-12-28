//! The files added to the project: images, other files, the one for AI assistants.

use super::*;

/// A file picker for images.
pub async fn pick_image() -> Result<Option<String>, String> {
    call("pick_image", serde_json::json!({})).await
}

/// Copy the image `source` into the project's assets; returns the link to it from
/// the page `page` (`../assets/photo_1759520598218_0.png`).
pub async fn import_image(page: &str, source: &str) -> Result<String, String> {
    call("import_image", serde_json::json!({ "page": page, "source": source })).await
}

/// Copy the file `source` into the project's assets; returns the link to it from
/// the page `page`.
pub async fn import_file(page: &str, source: &str) -> Result<String, String> {
    call("import_file", serde_json::json!({ "page": page, "source": source })).await
}

/// Save the clipboard's image in the project's assets; returns the link to it from
/// the page `page`, `None` when the clipboard holds none.
pub async fn paste_image(page: &str) -> Result<Option<String>, String> {
    call("paste_image", serde_json::json!({ "page": page })).await
}

/// Write the file for AI assistants, `CLAUDE.md` or `AGENTS.md`, at the root of the project.
pub async fn prepare_for_ai(name: &str) -> Result<(), String> {
    call("prepare_for_ai", serde_json::json!({ "name": name })).await
}
