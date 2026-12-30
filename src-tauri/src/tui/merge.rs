//! Branches in the terminal: one compared with this one (the files that differ,
//! Enter shows what in each), merged in with `m`, stopping on conflicts (the
//! first file in conflict then opened, see `conflicts`), and a merge given up. The
//! files changed since the last commit, listed the same way.

use orgamnesia_core::{GitChange, GitChangeKind as K};

use super::{frames::{Popup, Target}, App, Mode};

/// A file of a list of changes: what happened to it, its path.
fn row(c: &GitChange) -> String {
    let kind = match c.kind { K::Added => "added", K::Modified => "modified", K::Deleted => "deleted", K::Renamed => "renamed" };
    format!("{kind}\t{}", c.path)
}

impl App {
    /// The files changed since the last commit, the pages saved first: Enter
    /// shows what changed in one, side by side.
    pub(super) fn changed_files(&mut self) {
        if !self.save() || !self.save_other() { return; }
        let changes = match crate::git::changes(&self.project.path) {
            Ok(c) if c.is_empty() => { self.status = "no change since the last commit".into(); return; }
            Ok(c) => c,
            Err(e) => { self.status = e.to_string(); return; }
        };
        let items = changes.into_iter().map(|c| (row(&c), Target::Change(c))).collect();
        let p = Popup { keys: Some("↑↓ · Enter: changes · Esc"), table: true, ..Popup::pick("Changed since the last commit".into(), items) };
        self.show_screen(super::screens::Screen::Changes, p);
    }

    /// The branches to compare with, for Tab: the local and remote ones.
    pub(super) fn branch_names(&self) -> Vec<String> {
        crate::git::branches(&self.project.path).unwrap_or_default()
    }

    /// The files that differ between this branch and `name`.
    pub(super) fn compare_branch(&mut self, name: &str) {
        let changes = match crate::git::branch_changes(&self.project.path, name) {
            Ok(c) if c.is_empty() => { self.status = format!("the pages are the same on {name}"); return; }
            Ok(c) => c,
            Err(e) => { self.status = e.to_string(); return; }
        };
        let items = changes.into_iter().map(|c| (row(&c), Target::BranchChange { branch: name.to_string(), file: c.path, old: c.old_path })).collect();
        let p = Popup { keys: Some("↑↓ · Enter: changes · m: merge it here · Esc"), table: true, ..Popup::pick(format!("Compared with {name} (beta)"), items) };
        self.show_screen(super::screens::Screen::Branches(name.to_string()), p);
    }

    /// The branch of the popup comparing it merged into this one.
    pub(super) fn merge_picked(&mut self) {
        let Some(Target::BranchChange { branch, .. }) = self.popup().and_then(|p| p.targets.first().cloned()) else { return };
        self.mode = Mode::Normal;
        let mut clean = true;
        self.git(|p, _| crate::git::merge(p, &branch).map(|ok| { clean = ok; format!("{branch} merged") }));
        if !clean { self.stopped_on_conflicts("merge stopped"); }
    }

    /// The merge in progress given up: the pages as before it.
    pub(super) fn merge_abort(&mut self) {
        self.git(|p, _| crate::git::merge_abort(p).map(|_| "merge given up".to_string()));
    }
}
