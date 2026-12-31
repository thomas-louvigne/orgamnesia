//! Includes: a line asking for the text of another page, or of a section of it,
//! without copying it (org-bloom writes it in place when it builds the site).
//! As org-mode does, `#+INCLUDE: "Jeux/Dragon.org::*Titre"`, the path relative to
//! the page; or as Obsidian does, `![[Dragon#Titre]]`, in both formats. Both are
//! links to the page. The setting `include_format` says which one the app writes in
//! an org-mode page; a Markdown page has only Obsidian's.

use super::*;
use crate::{agenda::Edit, complete};

/// How the app writes an include in an org-mode page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IncludeStyle {
    /// `#+INCLUDE: "Dragon.org::*Titre"`
    #[default]
    Org,
    /// `![[Dragon#Titre]]`
    Obsidian,
}

const KEYWORD: &str = "#+include:";

/// The page the `#+INCLUDE: "Dragon.org::*Titre"` whose `#` is at `at` asks for:
/// a link, from quote to quote. `None` for a file that is not a page.
pub fn org_include(chars: &[char], at: usize) -> Option<Found> {
    let n = KEYWORD.len();
    if chars.get(at) != Some(&'#') || !chars.get(at..at + n)?.iter().map(char::to_ascii_lowercase).eq(KEYWORD.chars()) { return None; }
    if !blank(&chars[line(chars, at).0..at]) { return None; }
    let start = (at + n..chars.len()).find(|&i| !matches!(chars[i], ' ' | '\t')).filter(|&i| chars[i] == '"')?;
    let close = (start + 1..chars.len()).find(|&i| matches!(chars[i], '"' | '\n')).filter(|&i| chars[i] == '"')?;
    let inner: String = chars[start + 1..close].iter().collect();
    let path = inner.strip_prefix("file:").unwrap_or(&inner);
    let target = format!("file:{path}");
    let page = page_file(&target)?;
    let a = close - path.chars().count();
    let page = (a, a + page.chars().count());
    Some(Found { start, end: close + 1, target, page: Some(page), kind: Kind::Include })
}

/// Whether the link starting at `at` is an include of Obsidian (`![[…`).
pub(super) fn marked(chars: &[char], at: usize) -> bool {
    at > 0 && chars[at - 1] == '!'
}

/// The target of the include at `pos`, in either form.
pub fn include_at(chars: &[char], pos: usize) -> Option<String> {
    scan(chars, LinkSyntax::NONE).into_iter()
        .find(|f| (f.start..f.end).contains(&pos) && (f.kind == Kind::Include || marked(chars, f.start)))
        .map(|f| f.target)
}

/// Whether `[[Page#Titre` is read in the link whose target starts at `start`.
pub fn reads_hash(chars: &[char], start: usize, syntax: LinkSyntax) -> bool {
    syntax.hash || (start >= 2 && marked(chars, start - 2))
}

/// The line of `at`, without its line break.
fn line(chars: &[char], at: usize) -> (usize, usize) {
    let start = chars[..at].iter().rposition(|&c| c == '\n').map_or(0, |i| i + 1);
    (start, chars[at..].iter().position(|&c| c == '\n').map_or(chars.len(), |i| at + i))
}

fn blank(chars: &[char]) -> bool {
    chars.iter().all(|c| c.is_whitespace())
}

/// The include of `target` (`Dragon::*Titre`) as Obsidian writes it; `None` for a
/// place it can't name.
fn obsidian(page: &str, place: Option<&str>) -> Option<String> {
    match place {
        None => Some(format!("![[{page}]]")),
        Some(p) => p.strip_prefix('*').map(str::trim).filter(|t| !t.contains(['[', ']', '|', '#'])).map(|t| format!("![[{page}#{t}]]")),
    }
}

/// The line `text`, an org-mode include with no options, as a Markdown page writes it.
pub fn to_markdown(text: &str) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    let at = chars.iter().position(|c| !c.is_whitespace())?;
    let f = org_include(&chars, at).filter(|f| blank(&chars[f.end..]))?;
    let page = page_tail(&f.target)?;
    let include = obsidian(crate::format::split_ext(page).map_or(page, |(stem, _)| stem), split(&f.target).1)?;
    Some(chars[..at].iter().collect::<String>() + &include)
}

/// Whether the line `text` is an include of a page as Obsidian writes it.
pub fn is_obsidian(text: &str) -> bool {
    let chars: Vec<char> = text.trim().chars().collect();
    chars.first() == Some(&'!') && link_starting(&chars, 1, LinkSyntax::ALL).is_some_and(|f| f.end == chars.len() && f.page.is_some() && is_page_target(&f.target))
}

impl Writer<'_, '_> {
    /// The org-mode include of the page `name`, at `place` (`*Titre`): `None` when it
    /// is not written so from this page, or can't be.
    fn org_include(&self, name: &str, place: Option<&str>) -> Option<String> {
        let page = self.resolver.resolve(name)?;
        let org = |path: &str| Format::of_page(path) == Format::Org;
        if self.includes != IncludeStyle::Org || !org(self.from) || !org(&page.path) { return None; }
        let path = relative(self.from, &page.path);
        let place = match place { Some(p) => format!("{SEPARATOR}{p}"), None => String::new() };
        (!path.contains('"') && !place.contains('"')).then(|| format!("#+INCLUDE: \"{path}{place}\""))
    }
}

/// The include `f`, alone on its line, written as the settings say: `None` when it
/// is already, or can't be (its page is not found, it has options only org-mode has).
pub(super) fn restyled(chars: &[char], f: &Found, writer: &Writer) -> Option<Edit> {
    let (start, end) = line(chars, f.start);
    let at = start + chars[start..end].iter().take_while(|c| c.is_whitespace()).count();
    if f.end > end || !blank(&chars[f.end..end]) { return None; }
    let (page, place) = split(&f.target);
    let text = match f.kind {
        Kind::Include if writer.includes == IncludeStyle::Obsidian =>
            obsidian(&writer.resolver.link_name(writer.resolver.resolve(page)?), place)?,
        Kind::Org if at + 1 == f.start && marked(chars, f.start) => writer.org_include(page, place)?,
        _ => return None,
    };
    Some(Edit { a: at, b: f.end, text })
}

/// Accepting the page (or headline) `name` in `![[Dra`, alone on its line, when
/// org-mode's include is the one written: it takes the place of the line. `None`:
/// accepted as in a link.
pub(crate) fn accepted(chars: &[char], start: usize, caret: usize, kind: complete::Kind, name: &str, writer: &Writer) -> Option<complete::Accepted> {
    let open = start - chars[..start].iter().rev().take_while(|&&c| !matches!(c, '[' | '\n')).count();
    let from = open.checked_sub(3).filter(|&b| chars[b..open] == ['!', '[', '['])?;
    let (first, last) = line(chars, from);
    let to = caret + chars[caret..last].iter().take_while(|c| !matches!(c, ']' | '[')).count();
    let to = if chars[to..last].starts_with(&[']', ']']) { to + 2 } else { to };
    if !blank(&chars[first..from]) || !blank(&chars[to..last]) { return None; }
    let typed: String = chars[open..start].iter().collect();
    let typed = typed.trim_end_matches([':', '#']).trim();
    let insert = match kind {
        complete::Kind::Link => writer.org_include(name, None),
        complete::Kind::Place => writer.org_include(typed, Some(name)),
        complete::Kind::HashPlace => writer.org_include(typed, Some(&format!("*{name}"))),
        _ => None,
    }?;
    let cursor = from + insert.chars().count();
    Some(complete::Accepted { from, to, insert, cursor })
}

#[cfg(test)]
#[path = "include_tests.rs"]
mod tests;
