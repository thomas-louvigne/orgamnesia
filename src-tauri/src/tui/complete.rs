//! Completion in the terminal, as in the window's editor (the same
//! `orgamnesia_core::complete`): the names completing a `[[link`, a `#tag`, an
//! org-mode `:tag`, a person `@al`, the file of a Markdown link or a headline (`[[Page::*Ti`),
//! under the cursor; and in the lines typed at the bottom (a tag, a link), Tab.

use orgamnesia_core::complete::{accepted_page, being_typed, complete_page, place_prefix, Kind};
use orgamnesia_core::links::headlines;
use orgamnesia_core::pages::file_name;

use super::{App, Mode};

/// Names shown at most.
const MAX: usize = 8;

/// The names completing what is typed between `start` and `caret` of the page edited.
pub struct Suggest {
    pub start: usize,
    pub caret: usize,
    pub kind: Kind,
    pub items: Vec<String>,
    pub selected: usize,
}

impl App {
    /// The page names the links of the project use (a twin page by its file
    /// name), and their aliases.
    pub(super) fn link_names(&self) -> Vec<String> {
        self.resolver().link_names()
    }

    /// The tags of the project.
    pub(super) fn tag_names(&self) -> Vec<String> {
        self.project.tags(self.prefs.tags().org).into_iter().map(|t| t.name).collect()
    }

    /// What is typed at the cursor of the page edited: the names completing it, or none.
    pub(super) fn refresh_suggest(&mut self) {
        match self.suggestions() {
            Some(s) => self.mode = Mode::Suggest(s),
            None => if matches!(self.mode, Mode::Suggest(_)) { self.mode = Mode::Normal; },
        }
    }

    fn suggestions(&self) -> Option<Suggest> {
        let e = self.editor.as_ref().filter(|e| e.page && e.mark.is_none())?;
        let chars: Vec<char> = e.text().chars().collect();
        let (caret, format, tags) = (e.cursor, e.format(), self.prefs.tags());
        let (start, prefix, kind) = being_typed(&chars, caret, tags, format)?;
        // A headline of a page: `[[Page::*Ti`, `[[*Ti`, `[[Page#Ti`
        let place = match kind {
            Kind::Link => place_prefix(&prefix).map(|(page, typed, at)| (page, typed, at, Kind::Place))
                .or_else(|| orgamnesia_core::links::include::reads_hash(&chars, start, tags.links(format)).then(|| prefix.split_once('#')).flatten()
                    .filter(|(page, _)| !page.trim().is_empty())
                    .map(|(page, typed)| (page.trim().to_string(), typed.to_string(), page.chars().count() + 1, Kind::HashPlace))),
            _ => None,
        };
        if let Some((page, typed, at, kind)) = place {
            let text = if page.is_empty() { e.text() } else {
                let file = self.resolver().resolve(&page).cloned()?;
                self.project.read(&file.path).ok()?
            };
            let titles = headlines(&text, self.prefs.todo().as_ref(), orgamnesia_core::Format::of_page(&e.path));
            let typed = typed.strip_prefix('*').unwrap_or(&typed);
            let titles = if typed.trim().is_empty() { titles.into_iter().take(MAX).collect() } else { complete_page(&titles, typed, None, MAX) };
            let star = if kind == Kind::Place { "*" } else { "" };
            let items: Vec<String> = titles.into_iter().map(|t| format!("{star}{t}")).collect();
            return (!items.is_empty()).then_some(Suggest { start: start + at, caret, kind, items, selected: 0 });
        }
        let items = match kind {
            Kind::MdLink => {
                let files: Vec<String> = self.project.files().iter().map(|f| file_name(&f.path).to_string()).collect();
                complete_page(&files, &orgamnesia_core::links::percent_decode(&prefix), None, MAX)
            }
            Kind::OrgTag | Kind::QueryTag => complete_page(&self.tag_names(), &prefix, None, MAX),
            Kind::Hashtag => complete_page(&self.link_names(), &prefix, Some(tags.hashtags), MAX),
            Kind::Person => orgamnesia_core::people::complete_in_text(&self.project.people(), &e.text(), format, &prefix, MAX),
            _ => complete_page(&self.link_names(), &prefix, None, MAX),
        };
        (!items.is_empty()).then_some(Suggest { start, caret, kind, items, selected: 0 })
    }

    /// The name chosen put in place of what was typed of it (the link closed).
    pub(super) fn accept_suggest(&mut self) {
        if !matches!(self.mode, Mode::Suggest(_)) { return; }
        let Mode::Suggest(s) = self.normal() else { return };
        let Some(from) = self.editor.as_ref().map(|e| e.path.clone()) else { return };
        let chars: Vec<char> = self.editor.as_ref().map(|e| e.text().chars().collect()).unwrap_or_default();
        let edit = self.with_link_writer(&from, |w| accepted_page(&chars, s.start, s.caret, s.kind, &s.items[s.selected], w));
        let Some(e) = &mut self.editor else { return };
        e.put(edit.from, edit.to, &edit.insert);
        e.cursor = edit.cursor;
    }

    /// `[` typed on the region of the editor: the link to the page it names, as the
    /// settings write it (see `edit::link_of`); false when there is no region.
    pub(super) fn link_region(&mut self) -> bool {
        let Some(from) = self.editor.as_ref().filter(|e| e.region().is_some()).map(|e| e.path.clone()) else { return false };
        let resolver = self.resolver();
        let pages_root = resolver.pages_root(&self.project.path);
        let todo = self.prefs.todo();
        let w = orgamnesia_core::links::Writer::new(self.prefs.link_style(), &from, &resolver, &pages_root, todo.as_ref());
        let done = self.editor.as_mut().is_some_and(|e| e.link_region(|s| orgamnesia_core::edit::link_of("[", s, &w)));
        self.anchors.borrow_mut().extend(w.anchors());
        done
    }

    /// The ids the links just written lead to (see `with_link_writer`), written in
    /// their pages; those edited are saved, so that the links find them.
    pub(super) fn write_anchors(&mut self) {
        let anchors = std::mem::take(&mut *self.anchors.borrow_mut());
        let todo = self.prefs.todo();
        for a in anchors {
            self.change_page(&a.path, |text| orgamnesia_core::links::write_id(text, &a, todo.as_ref()));
            let on = |e: &Option<super::editor::Editor>| e.as_ref().is_some_and(|e| e.path == a.path);
            if on(&self.editor) { self.save(); } else if on(&self.other) { self.save_other(); }
        }
    }

    /// Tab in a line typed at the bottom: the next name completing what is typed
    /// (`names`), the same Tab again giving the one after.
    pub(super) fn complete_prompt(&mut self, names: impl FnOnce(&App) -> Vec<String>) {
        let names = names(self);
        let Mode::Prompt(p) = &mut self.mode else { return };
        if p.choices.is_empty() {
            p.choices = complete_page(&names, &p.input(), None, MAX);
            // What is typed is a name already: the others after it
            if p.choices.is_empty() { return; }
            p.choice = 0;
        } else {
            p.choice = (p.choice + 1) % p.choices.len();
        }
        let choice = p.choices[p.choice].clone();
        p.set_input(&choice);
    }
}
