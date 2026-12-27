//! The mark of a page opened as a board: `#+VIEW: kanban` (org-mode), `view:
//! kanban` in the front matter (Markdown).

use super::Columns;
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

/// What the columns are when the page is marked as a board: its headlines with
/// `kanban headings`, else its TODO states.
pub fn mark(text: &str, format: Format) -> Option<Columns> {
    let value = match format {
        Format::Org => text.lines().find_map(org_value)?.to_string(),
        Format::Markdown => frontmatter::get(text, "view")?,
    };
    let mut words = value.split_whitespace();
    if !words.next()?.eq_ignore_ascii_case("kanban") { return None; }
    Some(if words.next().is_some_and(|w| w.eq_ignore_ascii_case("headings")) { Columns::Headings } else { Columns::States })
}

/// `text` marked as a board of `columns`, or its mark taken away (`None`).
pub fn set_mark(text: &str, format: Format, columns: Option<Columns>) -> String {
    let value = columns.map(|c| match c { Columns::States => "kanban", Columns::Headings => "kanban headings" });
    let mut lines: Vec<String> = text.split('\n').map(String::from).collect();
    match (format, value) {
        (Format::Markdown, Some(v)) => return frontmatter::set(text, "view", v),
        (Format::Markdown, None) => {
            let Some((fields, after)) = frontmatter::lines(text) else { return text.to_string() };
            let Some(n) = fields.iter().position(|l| l.split_once(':').is_some_and(|(k, _)| k.eq_ignore_ascii_case("view"))) else { return text.to_string() };
            // A front matter holding nothing else goes with it
            if fields.len() == 1 { lines.drain(..after); } else { lines.remove(n + 1); }
        }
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
