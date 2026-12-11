//! Branches in the terminal: one compared with this one (the files that differ,
//! Enter shows what in each), merged in with `m`, stopping on conflicts (the
//! first page in conflict then opened, resolved with the `conflict_*` actions),
//! and a merge given up.

use super::{frames::{Popup, Target}, App, Mode};

impl App {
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
        use orgamnesia_core::GitChangeKind as K;
        let items = changes.into_iter().map(|c| {
            let kind = match c.kind { K::Added => "added", K::Modified => "modified", K::Deleted => "deleted", K::Renamed => "renamed" };
            (format!("{kind}\t{}", c.path), Target::BranchChange { branch: name.to_string(), file: c.path, old: c.old_path })
        }).collect();
        let p = Popup { keys: Some("↑↓ · Enter: changes · m: merge it here · Esc"), table: true, ..Popup::pick(format!("Compared with {name} (beta)"), items) };
        self.show_screen(super::screens::Screen::Branches(name.to_string()), p);
    }

    /// The branch of the popup comparing it merged into this one.
    pub(super) fn merge_picked(&mut self) {
        let Some(Target::BranchChange { branch, .. }) = self.popup().and_then(|p| p.targets.first().cloned()) else { return };
        self.mode = Mode::Normal;
        let mut clean = true;
        self.git(|p, _| crate::git::merge(p, &branch).map(|ok| { clean = ok; format!("{branch} merged") }));
        if clean { return; }
        let files = crate::git::status(&self.project.path).map(|g| g.conflict_files).unwrap_or_default();
        self.status = format!("merge stopped: {} files in conflict; keep mine / theirs / both (conflict_* actions), then commit", files.len());
        // The first page in conflict, on its first block
        if let Some(path) = files.into_iter().find(|f| orgamnesia_core::Format::of_path(f).is_some()) {
            self.edit(&path);
            if let Some(e) = &mut self.editor && e.path == path {
                let line = e.text().lines().position(|l| l.starts_with("<<<<<<<")).unwrap_or(0);
                e.goto_line(line);
            }
        }
    }

    /// The merge in progress given up: the pages as before it.
    pub(super) fn merge_abort(&mut self) {
        self.git(|p, _| crate::git::merge_abort(p).map(|_| "merge given up".to_string()));
    }
}
