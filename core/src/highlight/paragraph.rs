//! The lines of a page cut into pieces, those of a paragraph read together: an
//! emphasis opened on a line may close on another (`**gras` / `suite**`).

use super::{line, Draw, Node};
use crate::{motion, Format};

/// Each of `lines` cut into its pieces, as `line` does. The lines `alone` tells
/// are left empty: the caller draws them its own way (code, table…).
pub fn lines(lines: &[&str], d: &Draw, alone: impl Fn(usize) -> bool) -> Vec<Vec<Node>> {
    let mut out: Vec<Vec<Node>> = Vec::with_capacity(lines.len());
    let code = if d.format == Format::Org { code_blocks(lines) } else { vec![false; lines.len()] };
    let kind = |n: usize| if alone(n) || code[n] { Kind::Other } else { kind(lines[n], d.format) };
    while out.len() < lines.len() {
        let n = out.len();
        if alone(n) { out.push(vec![]); continue; }
        let next = match kind(n) { Kind::Other => None, Kind::Item => Some(Kind::Text), k => Some(k) };
        let mut end = n + 1;
        while end < lines.len() && next == Some(kind(end)) { end += 1; }
        if end == n + 1 { out.push(line(lines[n], d)); } else { out.extend(split(line(&lines[n..end].join("\n"), d))); }
    }
    out
}

#[derive(PartialEq, Clone, Copy)]
enum Kind {
    Text,
    /// The first line of a list item or of a footnote: text may follow it, not precede it.
    Item,
    /// A line of a Markdown quote.
    Quote,
    /// Blank, a headline, a table, a keyword…: never read with the lines around it.
    Other,
}

fn kind(l: &str, format: Format) -> Kind {
    let t = l.trim();
    let md = format == Format::Markdown;
    let chars: Vec<char> = l.chars().collect();
    let at = motion::indent_of(&chars, 0);
    if t.is_empty() || at == chars.len() || t.starts_with('|') || crate::conflict::is_marker(l) || format.heading_level(&chars).is_some() {
        return Kind::Other;
    }
    if md && t.starts_with('>') { return Kind::Quote; }
    if md && super::is_rule_line(t) { return Kind::Other; }
    // `#+…`, comments, `: verbatim`, drawers, `-----`
    if !md && (t.starts_with("#+") || t.starts_with("# ") || t.starts_with(':') || (t.len() >= 5 && t.chars().all(|c| c == '-'))) {
        return Kind::Other;
    }
    let item = motion::item_contents(&chars, 0).is_some() || (md && t.starts_with("* "))
        || crate::footnotes::at(&chars, at, format).is_some_and(|n| n.definition);
    if item { Kind::Item } else { Kind::Text }
}

/// Which lines are in an org-mode block of code or of text as is.
fn code_blocks(lines: &[&str]) -> Vec<bool> {
    let mut inside = false;
    lines.iter().map(|l| {
        let t = l.trim().to_lowercase();
        if t.starts_with("#+end_") { inside = false; }
        if ["src", "example", "export"].iter().any(|k| t.starts_with(&format!("#+begin_{k}"))) { inside = true; }
        inside
    }).collect()
}

/// `nodes` cut at each line break, a span over several lines made one on each.
fn split(nodes: Vec<Node>) -> Vec<Vec<Node>> {
    let mut out = vec![vec![]];
    for node in nodes {
        let parts: Vec<Option<Node>> = match node {
            Node::Text(t) => t.split('\n').map(|t| (!t.is_empty()).then(|| Node::Text(t.to_string()))).collect(),
            Node::Span { class, data, children } => split(children).into_iter()
                .map(|children| (!children.is_empty()).then(|| Node::Span { class: class.clone(), data: data.clone(), children })).collect(),
        };
        for (k, part) in parts.into_iter().enumerate() {
            if k > 0 { out.push(vec![]); }
            if let Some(last) = out.last_mut() { last.extend(part); }
        }
    }
    out
}
