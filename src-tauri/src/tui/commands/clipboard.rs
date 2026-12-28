//! Text put on the system's clipboard by the terminal itself (OSC 52), over SSH too.

use base64::prelude::{Engine, BASE64_STANDARD};

/// `text` on the system's clipboard, by the terminal (OSC 52: kitty, foot, WezTerm…).
pub fn to_clipboard(text: &str) {
    use std::io::Write;
    let _ = write!(std::io::stdout(), "\x1b]52;c;{}\x07", BASE64_STANDARD.encode(text));
    let _ = std::io::stdout().flush();
}
