//! The commit, whole on one screen (in its tab): its message, the files to take,
//! what changed in the one chosen, then what came of it. Drawn by `commit/draw.rs`.

use orgamnesia_core::GitChange;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent};
use ratatui::layout::{Position, Rect};

use super::{editor::Editor, keys, prompt, screens::Screen, App, Mode};

mod draw;

pub struct Form {
    branch: String,
    /// The repository has a remote: the commit can be pushed.
    remote: bool,
    /// Pushed right after (`git_commit_push`).
    push: bool,
    changes: Vec<GitChange>,
    ticked: Vec<bool>,
    selected: usize,
    /// The first file shown of the list.
    top: usize,
    message: Editor,
    /// The message is the one proposed, untouched: what is typed takes its place.
    proposed: bool,
    /// The keys go to the files, not to the message.
    on_files: bool,
    /// What changed in the file chosen, and the first line shown of it.
    diff: Vec<String>,
    scroll: usize,
    step: Step,
    /// Where the message and the files were drawn, for the mouse.
    message_area: Rect,
    files_area: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Work { Commit, Push }

enum Step {
    /// The message and the files being chosen; why the last try failed.
    Write(Option<String>),
    /// To do once the screen saying so is drawn (see `commit_work`).
    Working(Work),
    /// The passphrase of the SSH key this needs; `again`: the one given was refused.
    Passphrase { field: Box<Editor>, work: Work, again: bool },
    Done(Done),
}

/// The commit made.
struct Done {
    hash: String,
    subject: String,
    files: usize,
    pushed: bool,
    /// Why the push failed.
    error: Option<String>,
}

impl Form {
    fn count(&self) -> usize { self.ticked.iter().filter(|t| **t).count() }

    /// The paths to commit, those before a rename too (`None`: everything).
    fn files(&self) -> Option<Vec<String>> {
        if self.ticked.iter().all(|t| *t) { return None; }
        let ticked = self.changes.iter().zip(&self.ticked).filter(|(_, t)| **t);
        Some(ticked.flat_map(|(c, _)| std::iter::once(c.path.clone()).chain(c.old_path.clone())).collect())
    }

    fn fail(&mut self, why: impl Into<String>) { self.step = Step::Write(Some(why.into())); }

    /// Enter: the commit, unless something misses.
    fn submit(&mut self) {
        if self.count() == 0 {
            self.fail("no file is ticked (Space ticks one)");
            self.on_files = true;
        } else if self.message.text().trim().is_empty() {
            self.fail("the message is empty");
            self.on_files = false;
        } else {
            self.step = Step::Working(Work::Commit);
        }
    }

    fn type_text(&mut self, text: &str) {
        match &mut self.step {
            Step::Passphrase { field, .. } => field.paste(text.lines().next().unwrap_or_default()),
            Step::Write(_) => {
                if std::mem::take(&mut self.proposed) { self.message = prompt::field(""); }
                self.on_files = false;
                self.message.paste(text);
            }
            _ => {}
        }
    }
}

impl App {
    /// The screen of the commit; the message and the ticks left there for another tab are back.
    pub(super) fn commit_form(&mut self) {
        if !self.save() || !self.save_other() { return; }
        let path = &self.project.path;
        let changes = match crate::git::changes(path) {
            Ok(changes) => changes,
            Err(e) => { self.status = e.to_string(); return; }
        };
        if changes.is_empty() { self.status = "nothing to commit".into(); return; }
        let state = crate::git::status(path).unwrap_or_default();
        let draft = self.draft.take();
        let unticked = |c: &GitChange| draft.as_ref().is_some_and(|d| d.changes.iter().zip(&d.ticked).any(|(o, t)| !t && o.path == c.path));
        let ticked = changes.iter().map(|c| !unticked(c)).collect();
        let (message, proposed) = match draft {
            Some(d) if !d.proposed => (d.message, false),
            _ => (prompt::field(&self.commit_message()), true),
        };
        self.screen_tab(Screen::Commit);
        self.mode = Mode::Commit(Box::new(Form {
            branch: state.branch.unwrap_or_else(|| "a detached HEAD".into()), remote: state.remote, push: self.prefs.git_commit_push,
            changes, ticked, selected: 0, top: 0, message, proposed, on_files: false, diff: vec![], scroll: 0,
            step: Step::Write(None), message_area: Rect::default(), files_area: Rect::default(),
        }));
        self.commit_diff();
    }

    /// The special screen in view left for another tab: what is written for a commit is kept.
    pub(super) fn leave_screen(&mut self) {
        if self.screen_shown().is_none() { return; }
        if let Mode::Commit(f) = self.normal() && matches!(f.step, Step::Write(_)) { self.draft = Some(f); }
    }

    /// What changed in the file chosen, read.
    fn commit_diff(&mut self) {
        let Mode::Commit(f) = &mut self.mode else { return };
        let Some(c) = f.changes.get(f.selected) else { return };
        let text = crate::git::diff(&self.project.path, &c.path, c.old_path.as_deref()).unwrap_or_else(|e| e.to_string());
        // From the first change: the header only says the name of the file again
        let body = text.lines().skip_while(|l| !l.starts_with("@@"));
        f.diff = if text.contains("\n@@") || text.starts_with("@@") { body.map(String::from).collect() } else { text.lines().map(String::from).collect() };
        f.scroll = 0;
    }

    /// Do what the screen just drawn says is being done. False when there is nothing to do.
    pub(super) fn commit_work(&mut self) -> bool {
        let Mode::Commit(f) = &self.mode else { return false };
        let Step::Working(work) = f.step else { return false };
        let (message, files) = (f.message.text(), f.files());
        let mut locked = false;
        let done = self.git(|p, prefs| match work {
            Work::Commit => crate::git::commit(p, &message, files.as_deref()),
            Work::Push => crate::git::push(p, &prefs.git_ssh_key),
        }.inspect_err(|e| locked = crate::git::needs_passphrase(e)));
        // Said on the screen, and shortly in the status back on the page
        let said = std::mem::take(&mut self.status);
        let last = crate::git::last_commit(&self.project.path).unwrap_or_default();
        let Mode::Commit(f) = &mut self.mode else { return true };
        if locked {
            f.step = Step::Passphrase { field: Box::new(prompt::field("")), work, again: super::git::forget_passphrase() };
            return true;
        }
        match work {
            Work::Commit if !done => f.fail(said),
            Work::Commit => {
                let (hash, subject) = last;
                self.status = format!("committed {hash}");
                f.step = if f.push { Step::Working(Work::Push) } else { Step::Done(Done { hash, subject, files: f.count(), pushed: false, error: None }) };
            }
            Work::Push => {
                self.status = format!("committed {}{}", last.0, if done { ", pushed" } else { ", not pushed" });
                f.pushed(last, done, (!done).then_some(said));
            }
        }
        true
    }

    /// A key on the screen of the commit.
    pub(super) fn commit_key(&mut self, key: KeyEvent) {
        let cancel = key.code == KeyCode::Esc || keys::bound(&self.kb, &key, "keyboard_quit");
        let (next, previous) = (keys::bound(&self.kb, &key, "next_line"), keys::bound(&self.kb, &key, "previous_line"));
        let Mode::Commit(f) = &mut self.mode else { return };
        match &mut f.step {
            Step::Working(_) => {}
            Step::Done(d) => match key.code {
                KeyCode::Char('p') if !d.pushed && f.remote => f.step = Step::Working(Work::Push),
                KeyCode::Enter | KeyCode::Char('q') => self.commit_close(),
                _ if cancel => self.commit_close(),
                _ => {}
            },
            Step::Passphrase { field, work, .. } => match key.code {
                _ if cancel && *work == Work::Commit => f.fail("the SSH key signing it needs its passphrase"),
                _ if cancel => {
                    let last = crate::git::last_commit(&self.project.path).unwrap_or_default();
                    f.pushed(last, false, Some("the SSH key needs its passphrase".into()));
                }
                KeyCode::Enter => {
                    *crate::lock(&crate::git::PASSPHRASE) = Some(field.text());
                    f.step = Step::Working(*work);
                }
                _ => { prompt::line_key(&self.kb, field, key); }
            },
            // What was typed is kept, for the next time
            Step::Write(_) if cancel => {
                self.leave_screen();
                let draft = self.draft.take();
                self.commit_close();
                self.draft = draft;
            }
            Step::Write(_) => {
                let last_line = f.message.line() + 1 >= f.message.text().split('\n').count();
                let before = f.selected;
                let page = f.files_area.height.max(5) as usize;
                match key.code {
                    KeyCode::Enter => f.submit(),
                    KeyCode::Tab | KeyCode::BackTab => f.on_files = !f.on_files,
                    KeyCode::PageDown => f.scroll = (f.scroll + page).min(f.diff.len().saturating_sub(1)),
                    KeyCode::PageUp => f.scroll = f.scroll.saturating_sub(page),
                    KeyCode::Char(' ') if f.on_files => f.ticked[f.selected] = !f.ticked[f.selected],
                    _ if f.on_files && (key.code == KeyCode::Down || next) => f.selected = (f.selected + 1).min(f.changes.len() - 1),
                    // Up from the first file, down from the message: from one to the other
                    _ if f.on_files && (key.code == KeyCode::Up || previous) => match f.selected { 0 => f.on_files = false, n => f.selected = n - 1 },
                    _ if f.on_files => {}
                    _ if key.code == KeyCode::Down || next => {
                        f.proposed = false;
                        if last_line { f.on_files = true; } else { f.message.action("next_line", 1, None); }
                    }
                    _ if key.code == KeyCode::Up || previous => { f.proposed = false; f.message.action("previous_line", 1, None); }
                    _ => {
                        let typed = match key.code {
                            KeyCode::Char(_) => !key.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT),
                            KeyCode::Backspace | KeyCode::Delete => true,
                            _ => false,
                        };
                        if std::mem::take(&mut f.proposed) && typed { f.message = prompt::field(""); }
                        prompt::line_key(&self.kb, &mut f.message, key);
                    }
                }
                if f.selected != before { self.commit_diff(); }
            }
        }
    }

    /// The screen of the commit closed, its tab too.
    fn commit_close(&mut self) {
        self.close_screen(orgamnesia_core::special::Special::Commit);
        self.after_tab_closed();
    }

    /// A click on the screen of the commit: the message, a file (its tick, or the file chosen).
    pub(super) fn commit_click(&mut self, m: MouseEvent) {
        let Mode::Commit(f) = &mut self.mode else { return };
        if !matches!(f.step, Step::Write(_)) { return; }
        let at = Position::new(m.column, m.row);
        if f.message_area.contains(at) { f.on_files = false; }
        if !f.files_area.contains(at) { return; }
        let i = f.top + (m.row - f.files_area.y) as usize;
        if i >= f.changes.len() { return; }
        (f.on_files, f.selected) = (true, i);
        if m.column < f.files_area.x + draw::TICK { f.ticked[i] = !f.ticked[i]; }
        self.commit_diff();
    }

    /// The wheel on the screen of the commit: the changes shown move.
    pub(super) fn commit_wheel(&mut self, n: isize) {
        let Mode::Commit(f) = &mut self.mode else { return };
        f.scroll = f.scroll.saturating_add_signed(n).min(f.diff.len().saturating_sub(1));
    }

    pub(super) fn commit_paste(&mut self, text: &str) {
        if let Mode::Commit(f) = &mut self.mode { f.type_text(text); }
    }
}

impl Form {
    /// What came of the push after the commit.
    fn pushed(&mut self, (hash, subject): (String, String), pushed: bool, error: Option<String>) {
        self.step = Step::Done(Done { hash, subject, files: self.count(), pushed, error });
    }
}

#[cfg(test)]
impl Form {
    /// The message written, and how many files are ticked.
    pub fn written(&self) -> (String, usize) { (self.message.text(), self.count()) }
}
