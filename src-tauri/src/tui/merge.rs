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
        let p = Popup { keys: Some("↑↓ · Enter: changes · e: edit · Esc"), table: true, ..Popup::pick("Changed since the last commit".into(), items) };
        self.show_screen(super::screens::Screen::Changes, p);
    }

    /// The file of the list of changes chosen, or whose changes are shown, edited at
    /// its first change.
    pub(super) fn edit_changed(&mut self) {
        let c = match self.popup().and_then(Popup::change).cloned() {
            Some(Target::Change(c)) => c,
            Some(Target::Commit { hash, file, page }) => return self.edit_committed(&hash, &file, page),
            _ => return,
        };
        let full = crate::git::full_path(&self.project.path, &c.path);
        let Some(page) = full.filter(|f| self.project.files().iter().any(|p| p.path == *f)) else {
            self.status = format!("{}: not a page to edit", c.path);
            return;
        };
        let diff = crate::git::diff(&self.project.path, &c.path, c.old_path.as_deref()).unwrap_or_default();
        let line = orgamnesia_core::diff::hunks(&diff).first().map_or(0, |h| h.line.saturating_sub(1));
        self.open(Target::Page(page, line));
    }

    /// The page `page` edited where the first change of `file` in the commit `hash` is now.
    fn edit_committed(&mut self, hash: &str, file: &str, page: String) {
        use orgamnesia_core::diff::{carried, hunks, new_lines};
        let root = &self.project.path;
        let diff = crate::git::commit_diff(root, hash, file).unwrap_or_default();
        // A page added has no blocks: its first line
        let line = hunks(&diff).first().map(|h| h.line.saturating_sub(1)).or_else(|| new_lines(&diff).into_iter().flatten().next()).unwrap_or(0);
        let then = crate::git::show(root, hash, file).unwrap_or_default();
        self.open(Target::Page(page.clone(), 0));
        if let Some(e) = &mut self.editor && e.path == page { let now = carried(&then, &e.text(), line); e.goto_line(now); }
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
