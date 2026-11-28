//! Images added to a page: the files go to the `assets/` folder of the project.

/// Extensions of the files drawn as images.
pub const EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "avif", "ico"];

/// Extensions of the video files played in the page (setting `video_files`).
pub const VIDEOS: &[&str] = &["webm", "mp4", "ogv"];

/// Whether the file `name` is shown in the page (an image or a video), by its extension.
pub fn embeds(name: &str) -> bool {
    has_extension(name, EXTENSIONS) || has_extension(name, VIDEOS)
}

/// Whether the extension of the file `name` is one of `extensions` (lowercase).
pub fn has_extension(name: &str, extensions: &[&str]) -> bool {
    let name = name.rsplit(['/', '\\']).next().unwrap_or(name);
    name.rsplit_once('.').is_some_and(|(_, ext)| extensions.contains(&ext.to_ascii_lowercase().as_str()))
}

/// Name of the file an image `name` is saved under in the assets folder, as Logseq
/// names them: its name, the time (ms) and `_0` (`photo_1759520598218_0.png`), what
/// is neither a letter, a digit, `-` nor `_` turned into `_`.
pub fn asset_name(name: &str, millis: u64) -> String {
    let (stem, ext) = match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => (stem, Some(ext)),
        _ => (name, None),
    };
    let stem: String = stem.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    let stem = if stem.is_empty() { "file".to_string() } else { stem };
    match ext {
        Some(ext) => format!("{stem}_{millis}_0.{}", ext.to_ascii_lowercase()),
        None => format!("{stem}_{millis}_0"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn images_and_videos_are_embedded() {
        assert!(embeds("a/b.PNG") && embeds("c:\\x\\clip.webm") && !embeds("a.pdf") && !embeds("webm"));
    }

    #[test]
    fn assets_are_named_as_logseq_names_them() {
        assert_eq!(asset_name("Photo de vacances.JPG", 42), "Photo_de_vacances_42_0.jpg");
        assert_eq!(asset_name("ramchard.png", 1759520598218), "ramchard_1759520598218_0.png");
        assert_eq!(asset_name("Compte rendu.PDF", 42), "Compte_rendu_42_0.pdf");
        assert_eq!(asset_name("Makefile", 42), "Makefile_42_0");
        assert_eq!(asset_name(".bashrc", 42), "_bashrc_42_0");
    }
}
