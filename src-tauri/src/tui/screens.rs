//! The special screens in tabs, as the window shows them: the agenda, the
//! history of a page, the commit, a branch compared, the shortcuts, the
//! settings, the trash, a tag's headlines, a page's links, a link's preview. Each one a tab of the reserved path of `orgamnesia_core::special`,
//! drawn in the place of the page, made again when its tab is chosen.

use orgamnesia_core::special::Special;

use super::{frames::Popup, App, Mode};

/// What makes a screen again when its tab is chosen.
#[derive(Debug, Clone, PartialEq)]
pub enum Screen {
    /// The week from this day.
    Agenda(i64),
    /// The history of this page.
    History(String),
    Commit,
    /// The files changed since the last commit.
    Changes,
    /// This branch compared with this one.
    Branches(String),
    Shortcuts,
    /// `settings.yaml` in the editor.
    Settings,
    Trash,
    /// What this tag tags.
    Tag(String),
    /// The links of this page.
    Links(String),
    /// The page this link leads to.
    Preview(String),
}

impl Screen {
    pub fn special(&self) -> Special {
        match self {
            Self::Agenda(_) => Special::Agenda,
            Self::History(_) => Special::History,
            Self::Commit => Special::Commit,
            Self::Changes => Special::Changes,
            Self::Branches(_) => Special::Branches,
            Self::Shortcuts => Special::Shortcuts,
            Self::Settings => Special::Settings,
            Self::Trash => Special::Trash,
            Self::Tag(_) => Special::Tag,
            Self::Links(_) => Special::Links,
            Self::Preview(_) => Special::Preview,
        }
    }
}

/// The name of the tab of `path`: a page's name, or the screen's.
pub fn tab_name(path: &str) -> String {
    match Special::of(path) {
        Some(Special::Agenda) => "Agenda".into(),
        Some(Special::History) => "History".into(),
        Some(Special::Commit) => "Commit".into(),
        Some(Special::Changes) => "Git diff".into(),
        Some(Special::Branches) => "Branches".into(),
        Some(Special::Shortcuts) => "Shortcuts".into(),
        Some(Special::Settings) => "Settings".into(),
        Some(Special::Trash) => "Trash".into(),
        Some(Special::Tag) => "Tag".into(),
        Some(Special::Links) => "Links".into(),
        Some(Special::Preview) => "Preview".into(),
        Some(s) => s.id().into(),
        None => crate::project::files::page_name(path),
    }
}

impl App {
    /// The popup `p` shown as the screen `screen`, in its tab.
    pub(super) fn show_screen(&mut self, screen: Screen, mut p: Popup) {
        let special = screen.special();
        p.screen = Some(special);
        self.screen_tab(screen);
        self.mode = Mode::Popup(p);
    }

    /// The tab of `screen`, added when not open, and what makes it again.
    pub(super) fn screen_tab(&mut self, screen: Screen) {
        let path = screen.special().path();
        if !self.tabs.contains(&path) { self.tabs.push(path); }
        self.screens.insert(screen.special(), screen);
    }

    /// The screen in view (a diff opened from it still counts as it).
    pub(super) fn screen_shown(&self) -> Option<Special> {
        if let Mode::Commit(_) = self.mode { return Some(Special::Commit); }
        let mut p = self.popup()?;
        loop {
            if p.screen.is_some() { return p.screen; }
            p = p.parent.as_deref()?;
        }
    }

    /// The path of the tab in view: a screen's, the settings', the page edited.
    pub(super) fn tab_here(&self) -> Option<String> {
        if let Some(s) = self.screen_shown() { return Some(s.path()); }
        let e = self.editor.as_ref()?;
        Some(if !e.page && self.settings_path().as_deref() == Some(e.path.as_str()) { Special::Settings.path() } else { e.path.clone() })
    }

    /// The tab of `path` shown: its page edited, or its screen made again (its tab
    /// closed when there is nothing to show any more: nothing to commit…).
    pub(super) fn go_tab(&mut self, path: &str) {
        let Some(special) = Special::of(path) else {
            self.leave_screen();
            return self.edit(path);
        };
        let Some(screen) = self.screens.get(&special).cloned() else { return self.close_screen(special) };
        self.leave_screen();
        match screen {
            Screen::Agenda(from) => self.agenda(from, 0),
            Screen::History(page) => self.history_of(page),
            Screen::Commit => self.commit_form(),
            Screen::Changes => self.changed_files(),
            Screen::Branches(name) => self.compare_branch(&name),
            Screen::Shortcuts => self.show_shortcuts(),
            Screen::Settings => return self.open_settings(),
            Screen::Trash => self.trash_popup(),
            Screen::Tag(tag) => self.tag_panel(&tag),
            Screen::Links(page) => self.links_of(page),
            Screen::Preview(target) => self.preview_of(target),
        }
        if self.screen_shown() != Some(special) { self.close_screen(special); }
    }

    /// The tab of the screen `special` closed, the screen too when in view.
    pub(super) fn close_screen(&mut self, special: Special) {
        if self.screen_shown() == Some(special) { self.mode = Mode::Normal; }
        self.screens.remove(&special);
        if special == Special::Commit { self.draft = None; }
        let path = special.path();
        self.tabs.retain(|t| *t != path);
    }

    /// A tab closed: the page edited stays in view, else the last tab.
    pub(super) fn after_tab_closed(&mut self) {
        if self.editor.is_none() && let Some(last) = self.tabs.last().cloned() { self.go_tab(&last); }
    }
}
