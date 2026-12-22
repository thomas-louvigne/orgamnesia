//! Links to a page written as org-mode links to its file
//! (`[[file:Jeux/Dragon.org][Dragon]]`, `[[file:../Notes.org::*Titre]]`), the
//! links Emacs, Orgzly and Bloom follow. Such a link, the path relative to the
//! page holding it, is always read as a link to the page; the app writes its
//! links so with the setting `org_compatible` (`LinkStyle::Org`), and turns the
//! links of a page from one style to the other.

use super::*;
use crate::{format::split_ext, pages::{file_name, Resolver}};

/// How the app writes a link to a page in an org-mode page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LinkStyle {
    /// `[[Dragon]]`, `[[Dragon::*Titre]]`: the page by its name.
    #[default]
    Wiki,
    /// `[[file:Jeux/Dragon.org][Dragon]]`: the page by its file, as org-mode does.
    Org,
}

/// The path of the page a `file:` link target names, as written (relative to the
/// page holding the link): `../Jeux/Dragon.org` for `file:../Jeux/Dragon.org::*Titre`.
/// `None` for the other targets, an absolute path and a file that is not a page.
pub fn page_file(target: &str) -> Option<&str> {
    let rest = target.trim().strip_prefix("file:")?;
    let path = rest.split_once(SEPARATOR).map_or(rest, |(p, _)| p).trim();
    let absolute = path.starts_with('/') || path.starts_with('~') || path.contains(':') || path.contains('\\');
    (!absolute && split_ext(file_name(path)).is_some()).then_some(path)
}

/// The path from the pages folder a `file:` link to a page names, without the
/// `./` and `../` leading it: `Jeux/Dragon.org` for `file:../Jeux/Dragon.org`.
/// What a page the link leads to is found by (the end of its path), and the name
/// of the page following the link makes when there is none.
pub fn page_tail(target: &str) -> Option<&str> {
    let mut path = page_file(target)?;
    while let Some(rest) = path.strip_prefix("./").or_else(|| path.strip_prefix("../")) { path = rest; }
    Some(path)
}

/// The path of `to` written from the folder of the page `from` (two paths of the
/// same project): `Dragon.org`, `Jeux/Dragon.org`, `../Notes.org`.
pub fn relative(from: &str, to: &str) -> String {
    let (from, to) = (from.replace('\\', "/"), to.replace('\\', "/"));
    let mut dir: Vec<&str> = from.split('/').collect();
    dir.pop();
    let target: Vec<&str> = to.split('/').collect();
    let common = dir.iter().zip(&target).take_while(|(a, b)| a == b).count();
    let mut parts = vec![".."; dir.len() - common];
    parts.extend(&target[common..]);
    parts.join("/")
}

/// Writes the links to pages from the page `from` (its path), as `style` says:
/// in org-mode's style only in an org-mode page (a Markdown page keeps its links).
pub struct Writer<'r, 'a> {
    pub style: LinkStyle,
    pub from: &'r str,
    pub resolver: &'r Resolver<'a>,
    /// The folder of the pages (`<projet>/pages`), where a page not made yet goes.
    pub pages_root: &'r str,
}

impl Writer<'_, '_> {
    /// Whether the links go in org-mode's style.
    pub fn org(&self) -> bool {
        self.style == LinkStyle::Org && crate::Format::of_page(self.from) == crate::Format::Org
    }

    /// The path of the page `name` leads to; where it will be made when there is
    /// none (`Jeux/Dragon` in the pages folder, in the default format).
    fn path_of(&self, name: &str) -> String {
        if let Some(f) = self.resolver.resolve(name) { return f.path.clone(); }
        let name = name.trim();
        let file = if split_ext(name).is_some() { name.to_string() } else { format!("{name}.{}", self.resolver.default().ext()) };
        format!("{}/{file}", self.pages_root.trim_end_matches(['/', '\\']))
    }

    /// The target of a link to the page `name`, at `place` (`*Titre`) when given:
    /// `Dragon::*Titre`, or `file:Jeux/Dragon.org::*Titre`.
    pub fn target(&self, name: &str, place: Option<&str>) -> String {
        let page = if self.org() { format!("file:{}", relative(self.from, &self.path_of(name))) } else { name.trim().to_string() };
        match place { Some(p) => format!("{page}{SEPARATOR}{p}"), None => page }
    }

    /// The targets `names` (`Page`, `Page::*Titre`, as the blocks of links list
    /// them) written as links from this page say (see `target`).
    pub fn targets(&self, names: &[String]) -> Vec<String> {
        names.iter().map(|n| match split(n) {
            (page, place) if !page.is_empty() && is_page_target(n) => self.target(page, place),
            _ => n.clone(),
        }).collect()
    }

    /// The link to the page `name` showing `text` (none when empty, or the name
    /// in org-mode's style, which would show the file): `[[Dragon]]`,
    /// `[[file:Jeux/Dragon.org][Dragon]]`.
    pub fn link(&self, name: &str, text: &str) -> String {
        let (name, text) = (name.trim(), text.trim());
        let target = self.target(name, None);
        let text = if text.is_empty() && self.org() { leaf_name(name) } else { text };
        if text.is_empty() || text == target { format!("[[{target}]]") } else { format!("[[{target}][{text}]]") }
    }
}

/// What a link to `target` shows when it is a `file:` link to a page (else
/// `None`): the headline it leads to (`Titre` for `file:Dragon.org::*Titre`),
/// else the page's name (`Dragon`); org-mode would show the file.
pub fn file_link_text(target: &str) -> Option<String> {
    let path = page_file(target)?;
    Some(match split(target).1 {
        Some(place) => place.trim_start_matches(['*', '#']).trim().to_string(),
        None => leaf_name(path).to_string(),
    })
}

/// `Dragon` for `Jeux/Dragon.org`: what a link shows of a page.
fn leaf_name(name: &str) -> &str {
    let leaf = name.rsplit('/').next().unwrap_or(name);
    split_ext(leaf).map_or(leaf, |(stem, _)| stem)
}

/// The links to pages of the org-mode page `text` (that `writer` writes from)
/// written in its style: `[[Dragon::*Titre][x]]` becomes
/// `[[file:Jeux/Dragon.org::*Titre][x]]` and back. Only the links to a page that
/// exists change (a link written again would lead elsewhere); `None` when none does.
pub fn restyle(text: &str, writer: &Writer) -> Option<Vec<crate::agenda::Edit>> {
    if crate::Format::of_page(writer.from) != crate::Format::Org { return None; }
    let chars: Vec<char> = text.chars().collect();
    let mut edits = Vec::new();
    for f in scan(&chars, LinkSyntax::NONE) {
        let Some(link) = link_at(&chars, f.start) else { continue };
        let (page, place) = split(&f.target);
        let is_file = page_file(page).is_some();
        if page.is_empty() || !is_page_target(&f.target) || is_file == writer.org() { continue }
        let Some(file) = writer.resolver.resolve(page) else { continue };
        let name = writer.resolver.link_name(file);
        let target = writer.target(&name, place);
        let shown = link.description(&chars).map(|d| d.trim().to_string()).filter(|d| !d.is_empty());
        let text = match shown {
            Some(d) if d != target && (writer.org() || Some(&d) != file_link_text(&f.target).as_ref()) => format!("[[{target}][{d}]]"),
            // `[[file:Dragon.org][Dragon]]` back to `[[Dragon]]`
            _ if !writer.org() => format!("[[{target}]]"),
            _ => format!("[[{target}][{}]]", file_link_text(&target).unwrap_or_default()),
        };
        edits.push(crate::agenda::Edit { a: f.start, b: f.end, text });
    }
    (!edits.is_empty()).then_some(edits)
}

/// The `file:` links to pages of the page `text`, moved from `old` to `new` (two
/// paths), written again from its new folder: `None` when none had to.
pub fn rebase(text: &str, old: &str, new: &str) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut changed = false;
    let mut i = 0;
    for f in scan(&chars, LinkSyntax::NONE) {
        let (Some((a, b)), Some(path)) = (f.page, page_file(&f.target)) else { continue };
        let moved = relative(new, &crate::images::resolve(&old.replace('\\', "/"), path));
        if moved == path { continue }
        out.extend(&chars[i..a]);
        out.push_str(&moved);
        i = b;
        changed = true;
    }
    out.extend(&chars[i..]);
    changed.then_some(out)
}

#[cfg(test)]
#[path = "files_tests.rs"]
mod tests;
