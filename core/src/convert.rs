//! A page's text written in the other format: org-mode to Markdown and back, for
//! a page renamed with the other extension. What only one format has (drawers,
//! `#+TODO:` lines, `SCHEDULED:`…) stays as it is written: the app reads it in both.

use crate::{links::{Found, Kind, LinkSyntax}, Format, TagSyntax};

mod header;
mod inline;
mod markdown;
mod org;
mod table;

/// `text`, a page of the format `from`, written in the format `to`. `tags`: how
/// links are read in the pages of each format, and so written.
pub fn convert(text: &str, from: Format, to: Format, tags: TagSyntax) -> String {
    if from == to { return text.to_string(); }
    if text.contains("\r\n") { return convert(&text.replace("\r\n", "\n"), from, to, tags).replace('\n', "\r\n"); }
    let links = Links { from: tags.links(from), to: tags.links(to) };
    match to {
        Format::Markdown => {
            let (front, body) = header::to_markdown(text);
            front + &markdown::body(&body.split('\n').collect::<Vec<_>>(), links).join("\n")
        }
        Format::Org => {
            let (head, body) = header::to_org(text);
            head + &org::body(&body.split('\n').collect::<Vec<_>>(), links).join("\n")
        }
    }
}

/// The links read beside org-mode's own, in the page converted and once it is.
#[derive(Clone, Copy)]
struct Links {
    from: LinkSyntax,
    to: LinkSyntax,
}

/// The text shown by the link `f`, when it has one.
fn description(chars: &[char], f: &Found, syntax: LinkSyntax) -> Option<String> {
    let text = |a: usize, b: usize| chars[a..b].iter().collect::<String>();
    match f.kind {
        Kind::Org => {
            let inside = f.start + 2..f.end - 2;
            inside.clone().find(|&j| chars[j] == ']' && chars[j + 1] == '[').map(|j| j + 2)
                .or_else(|| syntax.pipe.then(|| inside.clone().find(|&j| chars[j] == '|').map(|j| j + 1)).flatten())
                .map(|j| text(j, f.end - 2))
        }
        Kind::Markdown => (f.start + 1..f.end).find(|&j| chars[j] == ']').map(|j| text(f.start + 1, j)),
        Kind::Include => None,
    }.filter(|d| !d.trim().is_empty())
}

/// The spaces starting `line`, and the rest.
fn indent(line: &str) -> (&str, &str) {
    line.split_at(line.len() - line.trim_start().len())
}

/// The lines of the drawer starting `lines` (`:PROPERTIES:` … `:END:`), 0 when there is none.
fn drawer(lines: &[&str]) -> usize {
    let name = lines[0].trim();
    let opens = name.len() > 2 && name.starts_with(':') && name.ends_with(':') && !name.eq_ignore_ascii_case(":end:")
        && name[1..name.len() - 1].chars().all(|c| c.is_alphanumeric() || "-_".contains(c));
    if !opens { return 0; }
    lines[1..].iter().take_while(|l| !l.starts_with(['*', '#'])).position(|l| l.trim().eq_ignore_ascii_case(":end:")).map_or(0, |n| n + 2)
}

/// Whether `line` is one the app reads the same in both formats: the dates under a
/// headline, a clock line.
fn kept(line: &str) -> bool {
    line.trim_start().starts_with("CLOCK:") || crate::agenda::planning(&line.chars().collect::<Vec<_>>()).is_some()
}

/// The list item `line` starts: its bullet (`-`, `2.`), and where its text starts.
fn item(line: &str) -> Option<(&str, usize)> {
    let (space, t) = indent(line);
    let digits = t.len() - t.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let bullet = match t[digits..].chars().next()? {
        '-' | '+' if digits == 0 => 1,
        '*' if digits == 0 => 1,
        '.' | ')' if digits > 0 => digits + 1,
        _ => return None,
    };
    if !t[bullet..].starts_with(' ') { return None; }
    let gap = t[bullet..].len() - t[bullet..].trim_start().len();
    Some((&t[..bullet], space.len() + bullet + gap))
}

#[cfg(test)]
mod tests;
