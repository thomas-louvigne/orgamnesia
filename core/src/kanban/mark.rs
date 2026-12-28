//! The mark of a page opened as a board: `#+VIEW: kanban` (org-mode),
//! `kanban-plugin: board` in the front matter (Markdown), as Obsidian's Kanban
//! plugin writes it (`view: kanban`, of older pages, still read).

use crate::{frontmatter, Format};

fn org_value(line: &str) -> Option<&str> {
    let line = line.trim_start();
    line.get(..7).filter(|k| k.eq_ignore_ascii_case("#+view:")).map(|_| line[7..].trim())
}

/// The line where a `#+KEYWORD:` is added: after those at the top of the page (its
/// title…), or its front matter.
pub(super) fn keyword_place(text: &str, format: Format) -> usize {
    let top = match format {
        Format::Org => crate::org::drawer_lines(text),
        Format::Markdown => frontmatter::lines(text).map_or(0, |(_, after)| after),
    };
    top + text.split('\n').skip(top).take_while(|l| l.starts_with("#+") && !l.to_ascii_lowercase().starts_with("#+begin")).count()
}

/// Whether the page is marked to open as a board (what follows `kanban`, as
/// older pages wrote `kanban headings`, is left alone).
pub fn mark(text: &str, format: Format) -> bool {
    let value = match format {
        Format::Org => text.lines().find_map(org_value).map(str::to_string),
        Format::Markdown if frontmatter::get(text, PLUGIN).is_some() => return true,
        Format::Markdown => frontmatter::get(text, "view"),
    };
    value.is_some_and(|v| v.split_whitespace().next().is_some_and(|w| w.eq_ignore_ascii_case("kanban")))
}

/// The key of the front matter Obsidian's Kanban plugin reads.
const PLUGIN: &str = "kanban-plugin";

/// `text` without the field `key` of its front matter; a front matter holding
/// nothing else goes with it.
fn without_field(text: &str, key: &str) -> String {
    let mut lines: Vec<String> = text.split('\n').map(String::from).collect();
    let Some((fields, after)) = frontmatter::lines(text) else { return text.to_string() };
    let Some(n) = fields.iter().position(|l| l.split_once(':').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key))) else { return text.to_string() };
    if fields.len() == 1 { lines.drain(..after); } else { lines.remove(n + 1); }
    lines.join("\n")
}

/// `text` marked to open as a board, or its mark taken away.
pub fn set_mark(text: &str, format: Format, on: bool) -> String {
    let value = on.then_some("kanban");
    let mut lines: Vec<String> = text.split('\n').map(String::from).collect();
    match (format, value) {
        (Format::Markdown, Some(_)) => return frontmatter::set(&without_field(text, "view"), PLUGIN, "board"),
        (Format::Markdown, None) => return without_field(&without_field(text, "view"), PLUGIN),
        (Format::Org, value) => match (lines.iter().position(|l| org_value(l).is_some()), value) {
            (Some(n), Some(v)) => lines[n] = format!("#+VIEW: {v}"),
            (Some(n), None) => { lines.remove(n); }
            (None, Some(v)) => {
                lines.insert(keyword_place(text, format), format!("#+VIEW: {v}"));
            }
            (None, None) => {}
        },
    }
    lines.join("\n")
}
