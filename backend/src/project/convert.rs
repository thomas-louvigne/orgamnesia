//! The links of the whole project written in the other style (see `links::restyle`),
//! the ids they lead to written in their pages.

use std::collections::BTreeMap;

use orgamnesia_core::{agenda, links, Format, Prefs, TodoKeywords};

use super::Project;
use crate::error::AppError;

impl Project {
    /// The links to pages of every org-mode page written in the style of the
    /// settings: `[[id:…][Dragon]]` with `org_compatible`, else `[[Dragon]]`. The
    /// pages and headlines they lead to get their `:ID:` first: a page that can't be
    /// written stops there, no link leading to an id that isn't. Returns how many
    /// pages had links to change.
    pub fn convert_links(&mut self, prefs: &Prefs) -> Result<usize, AppError> {
        let tags = prefs.tags();
        self.refresh(tags)?;
        let todo = prefs.todo();
        let mut texts: BTreeMap<String, String> = BTreeMap::new();
        let mut anchors: Vec<links::Anchor> = Vec::new();
        {
            let resolver = self.resolver(prefs.case_insensitive_links);
            let root = resolver.pages_root(&self.path);
            let exists = |path: &str, title: &str| self.pages.get(path).is_some_and(|text| {
                let keywords = todo.as_ref().map(|d| TodoKeywords::for_page(text, d));
                links::find(text, &format!("*{title}"), keywords.as_ref(), Format::Org).is_some()
            });
            for (path, text) in self.pages.iter().filter(|(p, _)| Format::of_page(p) == Format::Org) {
                let writer = links::Writer::new(prefs.link_style(), path, &resolver, &root, todo.as_ref())
                    .checking(&exists).including(prefs.include_style());
                if let Some(edits) = links::restyle(text, &writer) { texts.insert(path.clone(), agenda::apply(text, &edits)); }
                for a in writer.anchors() { if !anchors.contains(&a) { anchors.push(a); } }
            }
        }
        let changed = texts.len();
        for a in &anchors {
            let Some(text) = texts.get(&a.path).or_else(|| self.pages.get(&a.path)) else { continue };
            if let Some(edits) = links::write_id(text, a, todo.as_ref()) {
                let text = agenda::apply(text, &edits);
                texts.insert(a.path.clone(), text);
            }
        }
        let (first, then): (Vec<_>, Vec<_>) = texts.into_iter().partition(|(p, _)| anchors.iter().any(|a| a.path == *p));
        for (path, text) in first.into_iter().chain(then) { self.write(&path, text, tags)?; }
        Ok(changed)
    }
}
