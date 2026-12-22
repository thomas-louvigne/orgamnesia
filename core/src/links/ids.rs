//! Links by the `:ID:` of a page or a headline (`[[id:…][Dragon]]`), org-mode's
//! own: the only ones Emacs, Orgzly and Bloom all follow, wherever the page is.
//! The id is written in the property drawer at the top of the page, or under the
//! headline. Always read; written with the setting `org_compatible` (see `Writer`).

use super::*;
use crate::agenda::Edit;
use serde::{Deserialize, Serialize};

/// An `:ID:` written in a page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageId {
    pub id: String,
    /// The line of the headline it is under; `None`: the page's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading: Option<String>,
}

/// An id to write in a page, that a link just written leads to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anchor {
    pub path: String,
    /// The title of the headline it goes under; `None`: the top of the page.
    pub title: Option<String>,
    pub id: String,
}

/// The id a link target names: `X` for `id:X` (and for `id:X::*Titre`).
pub fn target_id(target: &str) -> Option<&str> {
    Some(split(target).0.strip_prefix("id:")?.trim()).filter(|id| !id.is_empty())
}

/// `line` without its spaces is the drawer mark `mark` (any case).
fn is_mark(line: &str, mark: &str) -> bool {
    line.trim().eq_ignore_ascii_case(mark)
}

/// `SCHEDULED: …`: what org-mode puts between a headline and its drawer.
fn is_planning(line: &str) -> bool {
    let t = line.trim_start();
    ["SCHEDULED:", "DEADLINE:", "CLOSED:"].iter().any(|k| t.starts_with(k))
}

/// The value of the property `:ID:` when `line` is one.
fn id_value(line: &str) -> Option<&str> {
    let t = line.trim();
    let value = t.get(..4).filter(|k| k.eq_ignore_ascii_case(":id:")).map(|_| t[4..].trim())?;
    (!value.is_empty()).then_some(value)
}

/// Each id of `text`, with the char range and the text of its headline's line
/// (`None`: the page's own, at its top).
fn scan_ids(text: &str) -> Vec<(&str, Option<(usize, &str)>)> {
    let mut out = Vec::new();
    let mut heading = None;
    // Whether a drawer here would hold the properties of the headline (of the page)
    let mut awaited = true;
    let mut inside = false;
    for (at, line) in lines(text) {
        if Format::Org.heading_level_of(line).is_some() {
            (heading, awaited, inside) = (Some((at, line)), true, false);
        } else if inside {
            if is_mark(line, ":END:") { inside = false; }
            else if let Some(id) = id_value(line) { out.push((id, heading)); }
        } else if awaited {
            inside = is_mark(line, ":PROPERTIES:");
            let before = if heading.is_some() { is_planning(line) } else { line.trim().is_empty() || line.starts_with("# ") };
            awaited = !inside && before;
        }
    }
    out
}

/// The ids written in the page `text`; a headline's line without the keyword a
/// `#+TODO:` line of the page gives it.
pub fn ids(text: &str, format: Format) -> Vec<PageId> {
    if format != Format::Org { return vec![]; }
    let found = scan_ids(text);
    if found.is_empty() { return vec![]; }
    let own = TodoKeywords::for_page(text, &TodoKeywords::default());
    let heading = |line: &str| if own.sequences.is_empty() { line.to_string() } else {
        format!("* {}", headline_title(line, Some(&own), Format::Org).unwrap_or_default())
    };
    found.into_iter().map(|(id, h)| PageId { id: id.to_string(), heading: h.map(|(_, line)| heading(line)) }).collect()
}

/// Where the id `id` is in `text`, as a char range: the line of its headline, or
/// the start of the page.
pub(super) fn find_id(text: &str, id: &str) -> Option<(usize, usize)> {
    scan_ids(text).into_iter().find(|(i, _)| *i == id)
        .map(|(_, h)| h.map_or((0, 0), |(at, line)| (at, at + line.chars().count())))
}

/// The char position after the property drawer at the top of `text` (its last line
/// break included); 0 when there is none.
pub fn top_drawer_end(text: &str) -> usize {
    let mut lines = lines(text);
    if !lines.next().is_some_and(|(_, l)| is_mark(l, ":PROPERTIES:")) { return 0; }
    lines.find(|(_, l)| is_mark(l, ":END:")).map_or(0, |(at, l)| (at + l.chars().count() + 1).min(text.chars().count()))
}

/// The change writing the id of `anchor` in the page `text`: in the drawer of its
/// headline (of the page), made when missing; `default`: the TODO keywords of the
/// settings, for a page without its own. `None` when it has one already, or
/// when the headline isn't there.
pub fn write_id(text: &str, anchor: &Anchor, default: Option<&TodoKeywords>) -> Option<Vec<Edit>> {
    let keywords = default.map(|d| TodoKeywords::for_page(text, d));
    let start = match &anchor.title {
        Some(title) => Some(find(text, &format!("*{title}"), keywords.as_ref(), Format::Org)?.0),
        None => None,
    };
    if scan_ids(text).iter().any(|(_, h)| h.map(|(at, _)| at) == start) { return None; }
    let id = format!(":ID:       {}\n", anchor.id);
    let after: Vec<(usize, &str)> = lines(text).skip_while(|(at, _)| start.is_some_and(|s| *at <= s)).collect();
    // Past the planning of a headline; a page's drawer is looked for past its first comments
    let skipped = after.iter().take_while(|(_, l)| match start {
        Some(_) => is_planning(l),
        None => l.trim().is_empty() || l.starts_with("# "),
    }).count();
    let insert = |at: usize, text: String| Some(vec![Edit { a: at, b: at, text }]);
    match after.get(skipped) {
        Some((at, line)) if is_mark(line, ":PROPERTIES:") && skipped + 1 < after.len() => insert(at + line.chars().count() + 1, id),
        Some((at, _)) if start.is_some() => insert(*at, format!(":PROPERTIES:\n{id}:END:\n")),
        // The headline ends the page, without a line break
        None if start.is_some() => insert(text.chars().count(), format!("\n:PROPERTIES:\n{id}:END:\n")),
        _ => insert(0, format!(":PROPERTIES:\n{id}:END:\n")),
    }
}

/// An id for what `seed` names, not one of those `taken`: always the same for the
/// same page or headline, so that two devices linking to it before they sync write
/// the same one. In the form of a UUID (version 8: made our own way).
pub fn mint(seed: &str, taken: impl Fn(&str) -> bool) -> String {
    (0u32..).map(|n| {
        // FNV-1a, 128 bits
        let salt = if n == 0 { String::new() } else { format!("\n{n}") };
        let hash = seed.bytes().chain(salt.bytes())
            .fold(0x6c62272e07bb014262b821756295c58d_u128, |h, b| (h ^ b as u128).wrapping_mul(0x0000000001000000000000000000013b));
        let hash = hash & !(0xf << 76) & !(0x3 << 62) | (8 << 76) | (2 << 62);
        let h = format!("{hash:032x}");
        format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
    }).find(|id| !taken(id)).unwrap_or_default()
}

#[cfg(test)]
#[path = "ids_tests.rs"]
mod tests;
