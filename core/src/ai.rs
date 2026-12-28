//! The file telling an AI assistant how the notes are written, put at the root of
//! the project on request: `docs/CLAUDE.template.md`.

/// The names it may take: Claude Code's, and the one the other assistants read.
pub const FILES: [&str; 2] = ["CLAUDE.md", "AGENTS.md"];

const TEMPLATE: &str = include_str!("../../docs/CLAUDE.template.md");

/// Its text, without the comment telling to copy it by hand.
pub fn text() -> String {
    match (TEMPLATE.find("<!--"), TEMPLATE.find("-->")) {
        (Some(a), Some(b)) => format!("{}{}", &TEMPLATE[..a], TEMPLATE[b + 3..].trim_start()),
        _ => TEMPLATE.to_string(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn without_the_comment() {
        let text = super::text();
        assert!(text.starts_with("# Notes project (Orgamnesia)\n\nThis folder") && !text.contains("<!--"), "{text}");
    }
}
