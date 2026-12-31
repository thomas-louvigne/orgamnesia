//! Links to a page written as org-mode writes them: by the `:ID:` of the page or
//! headline (`[[id:…][Dragon]]`, see `ids`), or by the file
//! (`[[file:Jeux/Dragon.org][Dragon]]`, `[[file:../Notes.org::*Titre]]`), the path
//! relative to the page holding the link. Both are always read as links to the
//! page. With the setting `org_compatible` the app writes its links so: by id
//! (`LinkStyle::Id`), which Emacs, Orgzly and Bloom all follow, but by file for what
//! has no id to give (a page not made yet, a `<<cible>>`); or all by file, with
//! `org_id_links` off (`LinkStyle::File`). It also turns the links of a
//! page from one style to the other.

use super::*;
use crate::{format::split_ext, pages::{file_name, Resolver}};

/// How the app writes a link to a page in an org-mode page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LinkStyle {
    /// `[[Dragon]]`, `[[Dragon::*Titre]]`: the page by its name.
    #[default]
    Wiki,
    /// `[[file:Jeux/Dragon.org][Dragon]]`: the page by its file, as org-mode does.
    File,
    /// `[[id:…][Dragon]]`: the page or headline by its `:ID:`, as org-mode does.
    Id,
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

/// Whether the page at a path has a headline of a title.
type Exists<'r> = &'r dyn Fn(&str, &str) -> bool;

/// Writes the links to pages from the page `from` (its path), as `style` says:
/// in org-mode's style only in an org-mode page (a Markdown page keeps its links).
/// The ids its links lead to and that no page holds yet are kept: the caller
/// writes them in their pages (`anchors`, `write_id`).
pub struct Writer<'r, 'a> {
    style: LinkStyle,
    pub(super) from: &'r str,
    pub(super) resolver: &'r Resolver<'a>,
    /// The folder of the pages (`<projet>/pages`), where a page not made yet goes.
    pages_root: &'r str,
    /// The TODO keywords, which the title of a headline leaves out.
    keywords: Option<&'r TodoKeywords>,
    /// Whether the page at a path has a headline of a title; without it, the
    /// headlines asked for are known to be there (the completion lists them).
    exists: Option<Exists<'r>>,
    pub(super) includes: IncludeStyle,
    anchors: std::cell::RefCell<Vec<Anchor>>,
}

impl<'r, 'a> Writer<'r, 'a> {
    pub fn new(style: LinkStyle, from: &'r str, resolver: &'r Resolver<'a>, pages_root: &'r str, keywords: Option<&'r TodoKeywords>) -> Self {
        Self { style, from, resolver, pages_root, keywords, exists: None, includes: IncludeStyle::Org, anchors: Default::default() }
    }

    /// The same, `exists` telling whether a page (its path) has a headline.
    pub fn checking(self, exists: Exists<'r>) -> Self {
        Self { exists: Some(exists), ..self }
    }

    /// The same, the includes written in the style `includes`.
    pub fn including(self, includes: IncludeStyle) -> Self {
        Self { includes, ..self }
    }

    /// The ids the links written lead to, to write in their pages.
    pub fn anchors(self) -> Vec<Anchor> {
        self.anchors.into_inner()
    }

    /// Whether the links go in org-mode's style.
    pub fn org(&self) -> bool {
        self.style != LinkStyle::Wiki && Format::of_page(self.from) == Format::Org
    }

    /// Whether there is a page `name`.
    pub fn knows(&self, name: &str) -> bool {
        self.resolver.resolve(name).is_some()
    }

    /// The path of the page `name` leads to; where it will be made when there is
    /// none (`Jeux/Dragon` in the pages folder, in the default format).
    fn path_of(&self, name: &str) -> String {
        if let Some(f) = self.resolver.resolve(name) { return f.path.clone(); }
        let name = name.trim();
        let file = if split_ext(name).is_some() { name.to_string() } else { format!("{name}.{}", self.resolver.default().ext()) };
        format!("{}/{file}", self.pages_root.trim_end_matches(['/', '\\']))
    }

    /// The target `id:…` of the page `name` (`""`: the page the link is in), or of
    /// its headline `place` (`*Titre`); its id, when it has none yet, joins
    /// `anchors`. `None` when there is no such org-mode page or headline, or when the
    /// links aren't by id.
    pub fn id_target(&self, name: &str, place: Option<&str>) -> Option<String> {
        if self.style != LinkStyle::Id { return None; }
        let name = name.trim();
        let file = if name.is_empty() { self.resolver.by_path(self.from) } else { self.resolver.resolve(name) }
            .filter(|f| Format::of_page(&f.path) == Format::Org)?;
        let title = match place {
            Some(p) => Some(p.trim().strip_prefix('*')?.split_whitespace().collect::<Vec<_>>().join(" ")),
            None => None,
        };
        if let (Some(t), Some(exists)) = (&title, self.exists) && !exists(&file.path, t) { return None; }
        let wanted = title.as_deref().map(fold);
        let title_of = |line: &str| headline_title(line, self.keywords, Format::Org).map(|t| fold(&t));
        if let Some(known) = file.ids.iter().find(|i| i.heading.as_deref().and_then(title_of) == wanted) {
            return Some(format!("id:{}", known.id));
        }
        let seed = format!("{}\n{}", file.name, wanted.unwrap_or_default());
        let id = mint(&seed, |id| self.resolver.by_id(id).is_some());
        let anchor = Anchor { path: file.path.clone(), title, id: id.clone() };
        let mut anchors = self.anchors.borrow_mut();
        if !anchors.iter().any(|a| a.path == anchor.path && a.id == anchor.id) { anchors.push(anchor); }
        Some(format!("id:{id}"))
    }

    /// The target of a link to the page `name`, at `place` (`*Titre`) when given:
    /// `Dragon::*Titre`, or `id:…` (else `file:Jeux/Dragon.org::cible`).
    pub fn target(&self, name: &str, place: Option<&str>) -> String {
        if self.org() && let Some(target) = self.id_target(name, place) { return target; }
        let page = if self.org() { format!("file:{}", relative(self.from, &self.path_of(name))) } else { name.trim().to_string() };
        match place { Some(p) => format!("{page}{SEPARATOR}{p}"), None => page }
    }

    /// The targets `names` (`Page`, `Page::*Titre`, as the blocks of links list
    /// them) written as links from this page say (see `target`), an id with the
    /// text it shows (`id:…][Dragon`).
    pub fn targets(&self, names: &[String]) -> Vec<String> {
        names.iter().map(|n| match split(n) {
            (page, place) if !page.is_empty() && is_page_target(n) => {
                let target = self.target(page, place);
                if target_id(&target).is_some() { format!("{target}][{}", shown_text(page, place)) } else { target }
            }
            _ => n.clone(),
        }).collect()
    }

    /// The link to the page `name` showing `text` (none when empty, or the name
    /// in org-mode's style, which would show the id): `[[Dragon]]`,
    /// `[[id:…][Dragon]]`.
    pub fn link(&self, name: &str, text: &str) -> String {
        let (name, text) = (name.trim(), text.trim());
        let target = self.target(name, None);
        let text = if text.is_empty() && self.org() { leaf_name(name) } else { text };
        if text.is_empty() || text == target { format!("[[{target}]]") } else { format!("[[{target}][{text}]]") }
    }
}

/// What a link to the page `name`, at `place`, shows when nothing says it: the
/// headline (`Titre`), else the page's own name (`Dragon`).
pub(crate) fn shown_text<'t>(name: &'t str, place: Option<&'t str>) -> &'t str {
    place.map_or_else(|| leaf_name(name.trim()), |p| p.trim_start_matches(['*', '#']).trim())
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
/// written in its style: `[[Dragon::*Titre][x]]` becomes `[[id:…][x]]` and back, and
/// so do the links to the headlines of the page itself (`[[*Titre]]`). Only the
/// links to a page that exists change (a link written again would lead elsewhere),
/// its includes too, written as the settings say (see `include`);
/// `None` when none does.
pub fn restyle(text: &str, writer: &Writer) -> Option<Vec<crate::agenda::Edit>> {
    if Format::of_page(writer.from) != Format::Org { return None; }
    let chars: Vec<char> = text.chars().collect();
    let mut edits = Vec::new();
    for f in scan(&chars, LinkSyntax::NONE) {
        if let Some(edit) = include::restyled(&chars, &f, writer) { edits.push(edit); continue; }
        let Some(link) = link_at(&chars, f.start) else { continue };
        let Some((target, default)) = (if writer.org() { to_org(&f.target, writer) } else { to_wiki(&f.target, writer) }) else { continue };
        if target == f.target { continue }
        let shown = link.description(&chars).map(|d| d.trim().to_string()).filter(|d| !d.is_empty());
        let text = match shown {
            Some(d) if writer.org() || (d != target && d != default) => format!("[[{target}][{d}]]"),
            // `[[id:…][Dragon]]` back to `[[Dragon]]`
            _ if !writer.org() => format!("[[{target}]]"),
            _ => format!("[[{target}][{default}]]"),
        };
        edits.push(crate::agenda::Edit { a: f.start, b: f.end, text });
    }
    (!edits.is_empty()).then_some(edits)
}

/// The link target `target` in org-mode's style, and what it shows without a
/// description; `None` for the links to leave as they are.
fn to_org(target: &str, writer: &Writer) -> Option<(String, String)> {
    let (page, place) = split(target);
    if let Some(id) = target_id(page) {
        return if writer.style == LinkStyle::Id { None } else { by_name(id, place, writer) };
    }
    if page.is_empty() { return Some((writer.id_target("", place)?, shown_text("", place).to_string())); }
    if !is_page_target(target) { return None; }
    let name = writer.resolver.link_name(writer.resolver.resolve(page)?);
    Some((writer.target(&name, place), shown_text(&name, place).to_string()))
}

/// The same, by the name of the page.
fn to_wiki(target: &str, writer: &Writer) -> Option<(String, String)> {
    let (page, place) = split(target);
    if let Some(id) = target_id(page) { return by_name(id, place, writer); }
    page_file(page)?;
    let name = writer.resolver.link_name(writer.resolver.resolve(page)?);
    Some((writer.target(&name, place), file_link_text(target)?))
}

/// The target of a link to what has the `:ID:` `id`, without that id (by the name
/// or by the file, as `writer` says; `*Titre` in the page itself), and what it shows.
fn by_name(id: &str, place: Option<&str>, writer: &Writer) -> Option<(String, String)> {
    let (file, id) = writer.resolver.by_id(id)?;
    let title = id.heading.as_deref().and_then(|line| headline_title(line, writer.keywords, Format::Org)).map(|t| format!("*{t}"));
    let place = place.or(title.as_deref());
    let name = writer.resolver.link_name(file);
    let to = match place {
        Some(place) if file.path == writer.from => place.to_string(),
        _ => writer.target(&name, place),
    };
    Some((to, shown_text(&name, place).to_string()))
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
