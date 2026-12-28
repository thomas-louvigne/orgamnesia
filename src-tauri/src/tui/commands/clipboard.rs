//! Text put on the system's clipboard by the terminal itself (OSC 52), over SSH too;
//! the image it holds, pasted in the page.

use base64::prelude::{Engine, BASE64_STANDARD};
use orgamnesia_backend::error::AppError;

use super::App;

/// `text` on the system's clipboard, by the terminal (OSC 52: kitty, foot, WezTerm…).
pub fn to_clipboard(text: &str) {
    use std::io::Write;
    let _ = write!(std::io::stdout(), "\x1b]52;c;{}\x07", BASE64_STANDARD.encode(text));
    let _ = std::io::stdout().flush();
}

/// The image of the system's clipboard, as a PNG: asked to `wl-paste` (Wayland), then
/// `xclip` (X11), a terminal having no way to give one.
#[cfg(target_os = "linux")]
fn png() -> Option<Vec<u8>> {
    [("wl-paste", &["--type", "image/png"][..]), ("xclip", &["-selection", "clipboard", "-t", "image/png", "-o"])].iter()
        .filter_map(|(program, args)| std::process::Command::new(program).args(*args).stdin(std::process::Stdio::null()).output().ok())
        .map(|out| out.stdout)
        .find(|bytes| bytes.starts_with(b"\x89PNG"))
}

#[cfg(not(target_os = "linux"))]
use crate::commands::clipboard::png;

impl App {
    /// The image of the clipboard saved in the project and linked at the cursor;
    /// false when there is none.
    pub(in crate::tui) fn paste_image(&mut self) -> bool {
        let Some(png) = png() else { return false };
        let Some(link) = self.editor.as_ref().map(|e| self.project.paste_image(&e.path, &png)) else { return false };
        self.put_image(link);
        true
    }

    /// The link of an image just added to the project, on a line of its own.
    pub(in crate::tui) fn put_image(&mut self, link: Result<String, AppError>) {
        let Some(e) = &mut self.editor else { return };
        match link {
            Ok(link) => e.put_lines(&orgamnesia_core::images::SizeStyle::of(e.format(), self.prefs.image_size()).image_link(e.format(), &link)),
            Err(err) => self.status = err.to_string(),
        }
    }
}
