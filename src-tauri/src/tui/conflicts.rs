//! Git conflicts in the terminal, resolved without leaving it: the next file in
//! conflict opened (a page on its first block, resolved with the `conflict_*`
//! actions; another file, a side to keep asked), a pull or a commit stopped on
//! conflicts, and the changes left in git's stash put back or thrown away.

use orgamnesia_core::ConflictChoice;

use super::{commands::Then, App};

/// The question for a file in conflict as a whole.
fn whole_question(name: &str) -> String {
    format!("“{name}” in conflict, not resolved in a page (deleted on one side, not text…): keep mine (m), theirs (t), or delete it (d)? ")
}

impl App {
    /// The files in conflict, in order: the pages of the project and the files to
    /// resolve as a whole (the latter, too).
    fn conflicts(&self) -> (Vec<String>, Vec<String>) {
        let Some(g) = crate::git::status(&self.project.path) else { return (vec![], vec![]) };
        let mut all = g.conflict_files.clone();
        all.extend(g.conflict_whole.iter().filter(|f| !g.conflict_files.contains(f)).cloned());
        (all, g.conflict_whole)
    }

    /// Open the file in conflict after the page shown (cycling through them): a
    /// page on its first conflict block, else which side to keep asked. Said when
    /// there is none.
    pub(super) fn open_next_conflict(&mut self) {
        // The pages saved without their markers are resolved
        if !self.save() { return; }
        crate::git::mark_resolved(&self.project.path);
        self.look_at_git();
        let (files, whole) = self.conflicts();
        if files.is_empty() {
            self.status = "no file in conflict".into();
            return;
        }
        let shown = self.current_path().and_then(|p| files.iter().position(|f| *f == p));
        let path = files[shown.map_or(0, |i| (i + 1) % files.len())].clone();
        self.open_conflict(&path, whole.contains(&path));
    }

    /// The file in conflict `path` opened: a page on its first block, else (`whole`)
    /// which side to keep asked.
    fn open_conflict(&mut self, path: &str, whole: bool) {
        if whole {
            self.ask(&whole_question(&crate::project::files::page_name(path)), "", Then::WholeConflict(path.to_string()));
            return;
        }
        self.edit(path);
        if let Some(e) = &mut self.editor && e.path == path {
            let line = e.text().lines().position(|l| l.starts_with("<<<<<<<")).unwrap_or(0);
            e.goto_line(line);
        }
    }

    /// After a git command: when it left files in conflict, the first is opened,
    /// `what` said in the status. Whether it did.
    pub(super) fn stopped_on_conflicts(&mut self, what: &str) -> bool {
        let (files, whole) = self.conflicts();
        let Some(first) = files.first().cloned() else { return false };
        self.open_conflict(&first, whole.contains(&first));
        if !matches!(self.mode, super::Mode::Prompt(_)) {
            self.status = format!("{what}: {} files in conflict; keep mine / theirs / both (conflict_* actions), save, then commit", files.len());
        }
        true
    }

    /// The side typed for the file in conflict as a whole `path`: kept (or the file
    /// deleted), then the next file in conflict opened.
    pub(super) fn whole_typed(&mut self, path: String, input: &str) {
        let choice = match input.trim().to_lowercase().chars().next() {
            Some('m') => ConflictChoice::Mine,
            Some('t') => ConflictChoice::Theirs,
            Some('d') => ConflictChoice::Delete,
            _ => { self.status = "left in conflict".into(); return; }
        };
        let name = crate::project::files::page_name(&path);
        if self.git(|p, _| crate::git::resolve_whole(p, &path, choice).map(|_| format!("{name}: resolved"))) {
            self.stopped_on_conflicts("next");
        }
    }

    /// Put back the changes left in the stash; in conflict with the pages, the
    /// first one opened.
    pub(super) fn stash_pop(&mut self) {
        if self.git.as_ref().is_none_or(|g| g.stashes == 0) { self.status = "no changes set aside".into(); return; }
        let mut clean = true;
        self.git(|p, _| crate::git::stash_pop(p).map(|ok| { clean = ok; "changes put back".to_string() }));
        if !clean { self.stopped_on_conflicts("the changes put back change the same lines"); }
    }

    /// Ask before throwing away the changes left in the stash.
    pub(super) fn ask_stash_drop(&mut self) {
        match self.git.as_ref().map_or(0, |g| g.stashes) {
            0 => self.status = "no changes set aside".into(),
            n => self.ask(&format!("Throw away the {n} changes set aside, for good? (y/n) "), "", Then::StashDrop),
        }
    }

    pub(super) fn stash_drop(&mut self) {
        self.git(|p, _| crate::git::stash_drop(p).map(|_| "changes set aside thrown away".to_string()));
    }
}
