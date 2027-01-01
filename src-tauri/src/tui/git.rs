//! The git extension in the terminal (the commit: see `commit`): pull and push, the sync, the history of a page and its versions restored.

use ratatui::style::{Color, Style};

use super::{commands::Then, frames::{Popup, Target}, App, Mode};

/// The short form of a commit hash.
pub(super) fn short(hash: &str) -> &str {
    &hash[..hash.len().min(7)]
}

/// A git command that may need the passphrase of an SSH key.
pub enum Op { Pull, Push }

/// The passphrase held forgotten: refused, it is wrong. Whether there was one.
pub(super) fn forget_passphrase() -> bool {
    crate::lock(&crate::git::PASSPHRASE).replace(String::new()).is_some_and(|p| !p.is_empty())
}

impl App {
    /// Run a git command on the project, the page saved first; the pages read again after.
    /// Whether it was done (else why not, in the status).
    pub(super) fn git(&mut self, run: impl FnOnce(&str, &orgamnesia_core::Prefs) -> Result<String, crate::error::AppError>) -> bool {
        if !self.save() { return false; }
        let out = run(&self.project.path, &self.prefs);
        let done = out.is_ok();
        // GPG may have asked its passphrase over the screen
        self.repaint = true;
        self.status = match out {
            Ok(out) => out.lines().last().unwrap_or("done").to_string(),
            Err(e) => e.to_string(),
        };
        let _ = self.project.refresh(self.prefs.tags());
        self.folders_changed();
        self.reload();
        self.look_at_git();
        done
    }

    /// Do `op`; when the remote refuses the SSH key for want of its passphrase, ask it then do it again.
    pub(super) fn git_op(&mut self, op: Op) {
        let mut locked = false;
        let pull = matches!(op, Op::Pull);
        let done = self.git(|p, prefs| match op {
            Op::Pull => crate::git::pull(p, &prefs.git_ssh_key, prefs.git_pull_rebase),
            Op::Push => crate::git::push(p, &prefs.git_ssh_key),
        }.inspect_err(|e| locked = crate::git::needs_passphrase(e)));
        // Stopped on conflicts: the first one opened, to resolve in the page
        if pull && !done && !locked { self.stopped_on_conflicts("pull stopped"); }
        if !locked { return; }
        let what = match op { Op::Pull => "pull", Op::Push => "push" };
        self.ask(&format!("{}Passphrase of the SSH key (Esc: no {what}): ", if forget_passphrase() { "Refused. " } else { "" }), "", Then::Passphrase(op));
    }

    /// The passphrase typed: kept in memory, and what needed it done again.
    pub(super) fn passphrase_typed(&mut self, passphrase: String, op: Op) {
        *crate::lock(&crate::git::PASSPHRASE) = Some(passphrase);
        self.git_op(op);
    }

    /// The commit message proposed: the settings' template filled
    /// (`git_commit_template`), else how many files changed.
    pub(super) fn commit_message(&self) -> String {
        let changes = crate::git::changes(&self.project.path).unwrap_or_default();
        let now = jiff::Zoned::now();
        let template = self.prefs.git_commit_template.trim();
        if template.is_empty() { return format!("Orgamnesia: {} files", changes.len()); }
        orgamnesia_core::model::fill_template(template, &changes, &now.strftime("%Y-%m-%d").to_string(), &now.strftime("%H:%M").to_string())
    }

    /// Commit what changed, pull, push: the sync of `git_auto_sync_minutes` and
    /// `git_sync_on_quit`, on a project under git, the extension on, and no merge
    /// in progress (its conflicts are resolved by hand first, as in the window). False when some of it failed (why, in the status).
    pub(super) fn sync(&mut self) -> bool {
        // Nor under a commit being written
        if !self.prefs.git_ext || matches!(self.mode, Mode::Commit(_)) { return true; }
        let ready = crate::git::status(&self.project.path).is_some_and(|g| g.repo && !g.merging && g.conflicts == 0);
        if !ready { return true; }
        let message = self.commit_message();
        self.git(move |p, prefs| {
            // Nothing to commit is no failure; a commit refused is told, the rest done all the same
            let committed = if crate::git::changes(p)?.is_empty() { Ok(String::new()) } else { crate::git::commit(p, &message, None) };
            crate::git::pull(p, &prefs.git_ssh_key, prefs.git_pull_rebase)?;
            let pushed = crate::git::push(p, &prefs.git_ssh_key)?;
            committed.map(|_| pushed)
        })
    }

    /// The lines (from 0) changed since the last commit in the page of each window
    /// (the active one, the other one), when the settings mark them.
    pub(super) fn changed_lines(&mut self) -> [Vec<usize>; 2] {
        let on = self.prefs.git_ext && self.prefs.git_changed_lines && self.prefs.show_line_numbers;
        let committed = &mut self.committed;
        [&self.editor, &self.other].map(|e| {
            let Some(e) = e.as_ref().filter(|e| on && e.page) else { return vec![] };
            let old = committed.entry(e.path.clone()).or_insert_with(|| crate::git::committed(&e.path));
            old.as_ref().map(|old| orgamnesia_core::diff::changed_lines(old, &e.text())).unwrap_or_default()
        })
    }

    /// The commits of the page in view.
    /// The commits of the page in view: Enter shows what one changed, `e` edits
    /// the page there, `r` puts that version back in the editor (undo takes it back).
    pub(super) fn history(&mut self) {
        if let Some(path) = self.current_path() { self.history_of(path); }
    }

    /// The commits of the page `path`, in the tab of the history.
    pub(super) fn history_of(&mut self, path: String) {
        let title = format!("History: {}", crate::project::files::page_name(&path));
        let commits = match crate::git::log(&self.project.path, &path) {
            Ok(commits) if commits.is_empty() => vec![],
            Ok(commits) => commits,
            Err(e) => { self.mode = Mode::Popup(Popup::text(title, vec![e.to_string()])); return; }
        };
        // The commits made here, on no remote yet, in yellow
        let styles = commits.iter().map(|c| if c.local { Style::new().fg(Color::Yellow) } else { Style::new() }).collect();
        let items = commits.into_iter().map(|c| {
            let date = jiff::Timestamp::from_second(c.date).map(|d| d.to_zoned(jiff::tz::TimeZone::system()).strftime("%Y-%m-%d %H:%M").to_string()).unwrap_or_default();
            let line = format!("{date}\t{}{}\t{}\t{}", short(&c.hash), if c.local { " ↑" } else { "" }, c.author, c.subject);
            (line, Target::Commit { hash: c.hash, file: c.path, page: path.clone() })
        }).collect();
        let p = Popup { keys: Some("↑↓ · Enter: its changes · e: edit · r: put this version back · ↑ not pushed · Esc"), table: true, styles, ..Popup::pick(title, items) };
        self.show_screen(super::screens::Screen::History(path), p);
    }

    /// The version of the page of `Target::Commit` put back in the editor, as an
    /// edit: undo takes it back.
    pub(super) fn restore_version(&mut self) {
        let Some(Target::Commit { hash, file, page }) = self.popup().and_then(|p| p.targets.get(p.selected).cloned()) else { return };
        match crate::git::show(&self.project.path, &hash, &file) {
            Ok(text) => {
                self.mode = Mode::Normal;
                if self.editor.as_ref().is_none_or(|e| e.path != page) { self.edit(&page); }
                if let Some(e) = &mut self.editor && e.path == page {
                    e.set_text(&text);
                    self.status = format!("version {} put back (undo takes it back)", short(&hash));
                }
            }
            Err(e) => self.status = e.to_string(),
        }
    }

    /// A diff over the popup it comes from (back to it when closed).
    pub(super) fn diff_popup(&mut self, title: String, diff: Result<String, crate::error::AppError>) {
        let lines = match diff {
            Ok(text) if text.is_empty() => vec!["(no change)".into()],
            Ok(text) => text.lines().map(String::from).collect(),
            Err(e) => vec![e.to_string()],
        };
        // From the list of the changes, side by side at once
        let side = self.screen_shown() == Some(orgamnesia_core::special::Special::Changes);
        let parent = match std::mem::replace(&mut self.mode, Mode::Normal) { Mode::Popup(p) => Some(Box::new(p)), _ => None };
        self.mode = Mode::Popup(Popup { title, lines, diff: true, side, parent, ..Popup::default() });
    }
}
