use leptos::prelude::*;

use crate::{i18n::{t, Lang}, keybindings::Keybindings};

pub use orgamnesia_core::special::Special;
pub use orgamnesia_core::{BrokenLink, FileEntry, GitChange, GitChangeKind, GitCommit, GitStatus, UpdateInfo, VersionNotes, Prefs, ReplaceOutcome, ReplaceSkip, SearchOptions, SearchResults, Session, Settings, SiteConfig, SplitKind, TagCount, TagHit, TodoHit, VaultChanges};
mod ctx;

/// The changes of a file in their tab: its title, and them (None while read).
pub type DiffShown = (String, Option<Result<String, String>>);

/// Where to put the cursor in a page being opened.
#[derive(Debug, Clone, PartialEq)]
pub enum Goto {
    /// Select the first link to this page.
    Link(String),
    /// Start of this line (0-based).
    Line(usize),
    /// Select this char range (a match of the project search).
    Range(usize, usize),
    /// The place a link names in the page: `*Titre` (a headline), `cible` (a `<<cible>>`).
    Place(String),
    /// Where it already is: only the keyboard goes to the editor.
    Focus,
    /// Where it already is, then this editing action (from the command list).
    Action(crate::keybindings::EditorAction),
    /// Where it already is, its lines made a list or headlines, or plain again (the formatting bar).
    Lines(orgamnesia_core::edit::LineKind),
    /// A new note at the end of the page (quick capture), at this time.
    Capture(orgamnesia_core::templates::Now),
    /// Where it already is, this text put in (a template): over the whole page
    /// (`whole`, or when it is blank or holds only its title), else at the cursor.
    Insert { text: String, whole: bool },
    /// The screen just split: the cursor goes on in the other pane, where it is here.
    Twin,
}

/// What the project search pop-in shows; kept while it is closed.
#[derive(Clone, Copy)]
pub struct ProjectSearch {
    /// Open, and with the replace field (`Some(true)`).
    pub open: RwSignal<Option<bool>>,
    pub query: RwSignal<String>,
    pub replacement: RwSignal<String>,
    pub options: RwSignal<SearchOptions>,
    pub results: RwSignal<SearchResults>,
    /// Matches left out of the replacement: the pages, and single matches (path, start).
    pub skip: RwSignal<ReplaceSkip>,
    /// The last project replacement can be undone.
    pub can_undo: RwSignal<bool>,
}

#[derive(Clone, Debug)]
pub struct Tab {
    pub path: String,
    pub name: String,
    pub content: RwSignal<String>,
    pub dirty: RwSignal<bool>,
    /// The page's undo history, kept by the editor (see `history`).
    pub history: StoredValue<crate::history::History>,
    /// Where the page was left, for when its tab is shown again: the caret, and how far it was scrolled.
    pub place: StoredValue<(Option<usize>, i32)>,
    /// Shown as a kanban board, in the place of its text.
    pub kanban: RwSignal<bool>,
}

impl Tab {
    /// A tab showing `file`. Its signals belong to the current reactive owner:
    /// create it before any `.await`.
    pub fn new(file: &FileEntry, content: String, dirty: bool) -> Self {
        Self {
            path: file.path.clone(),
            name: file.name.clone(),
            kanban: RwSignal::new(orgamnesia_core::kanban::mark(&content, orgamnesia_core::Format::of_page(&file.path))),
            content: RwSignal::new(content),
            dirty: RwSignal::new(dirty),
            history: StoredValue::new(Default::default()),
            place: StoredValue::new(Default::default()),
        }
    }

    /// The tab of the special screen `special`, named `name`.
    pub fn special(special: Special, name: String) -> Self {
        Self::new(&FileEntry { path: special.path(), name, ..Default::default() }, String::new(), false)
    }

    /// Its special screen, when it is not a page.
    pub fn special_screen(&self) -> Option<Special> {
        Special::of(&self.path)
    }

    pub fn is_special(&self) -> bool {
        self.special_screen().is_some()
    }
}

/// A question shown in the in-app confirmation dialog.
#[derive(Clone)]
pub struct ConfirmReq {
    pub message: String,
    pub on_yes: Callback<()>,
    /// A destructive action: the label key of its (red) button, and Cancel has the focus.
    pub danger: Option<&'static str>,
    /// The label key of the button that confirms, when it says more than "Confirm".
    pub yes: Option<&'static str>,
    /// Only a message to read: a single OK button, nothing to confirm.
    pub info: bool,
    /// A choice between two actions: the label keys of the buttons, and what
    /// the first one does (it replaces Cancel; the second one runs `on_yes`).
    pub choice: Option<(&'static str, Callback<()>, &'static str)>,
    /// A choice that also shows Cancel, to do neither.
    pub cancel: bool,
}

/// A value asked in a small dialog (see `AppCtx::ask_text`).
#[derive(Clone)]
pub struct PromptReq {
    pub label: String,
    pub value: String,
    /// Offered while typing (the folders…).
    pub choices: Vec<String>,
    pub on_ok: Callback<String>,
}

/// A git command of the git extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitOp { Pull, Commit, Push, Sync, Setup }

/// Which resize bar is being dragged.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Drag {
    /// Width of the left column.
    Sidebar,
    /// Width of the right column.
    Panel,
    /// Height of the "pages not created" block; `above`: its bar is above it.
    Broken { above: bool },
    /// Height of the terminal under the editor.
    Terminal,
}

const CHORD_MARK: &str = "⌨ ";

/// The open project, as the interface knows it.
#[derive(Clone, Copy)]
pub struct ProjectState {
    /// Folder of the open project.
    pub vault_path: RwSignal<Option<String>>,
    /// Every project opened, most recent first.
    pub projects: RwSignal<Vec<String>>,
    pub files: RwSignal<Vec<FileEntry>>,
    /// The folders of the pages (`Jeux/Quêtes`), empty ones too.
    pub folders: RwSignal<Vec<String>>,
    /// Finds the page a link names, among `files`, per the settings (ignoring
    /// case, default format); built again when they change.
    pub resolver: Memo<orgamnesia_core::pages::Resolver<'static>>,
    /// Org-mode tags of the project (refreshed when pages change).
    pub tags: RwSignal<Vec<TagCount>>,
    /// People its tasks are given to, to complete their names (refreshed with the tags).
    pub people: RwSignal<Vec<String>>,
    /// Tag search shown in the tags panel (`projet+urgent-perso`).
    pub tag_query: RwSignal<String>,
    /// Last git state read for the project; `None` until read or when git is missing.
    pub git: RwSignal<Option<GitStatus>>,
    /// The git command running (pull, commit, push): one at a time.
    pub git_busy: RwSignal<Option<GitOp>>,
    /// The automatic sync stopped on a failure (a conflict…): it starts again
    /// after a pull or a push that works, or in another project.
    pub git_sync_paused: RwSignal<bool>,
    /// Org-bloom is building the site.
    pub bloom_busy: RwSignal<bool>,
    /// When the site of the project was last built (seconds since the epoch);
    /// `None` when it never was.
    pub bloom_built: RwSignal<Option<u64>>,
    /// Bumped after every write to disk, so link-derived views can refresh.
    pub links_version: RwSignal<u32>,
    /// Single-file editing: the page given on the command line, edited alone
    /// outside any project (see `actions::single`).
    pub single_file: RwSignal<Option<String>>,
    /// The "preference" project is shown in place of the open project (see `preferences`).
    pub preference: RwSignal<bool>,
    /// The open project, put aside meanwhile.
    pub aside: StoredValue<Option<crate::preferences::Aside>>,
}

/// The open pages and how the editor shows them.
#[derive(Clone, Copy)]
pub struct Workspace {
    pub tabs: RwSignal<Vec<Tab>>,
    /// Tab of the focused pane.
    pub active_tab: RwSignal<Option<usize>>,
    /// Editor split in two panes, if any; `other_path` is the page shown in the other one.
    pub split: RwSignal<Option<SplitKind>>,
    pub other_path: RwSignal<Option<String>>,
    /// Whether the focused pane is the second one (right / bottom).
    pub focus_second: RwSignal<bool>,
    /// The quick capture is open in the second pane; `true` when it split the editor itself.
    pub capture: RwSignal<Option<bool>>,
    /// The tabs in the order they were last shown (most recent last).
    pub recent: StoredValue<Vec<String>>,
    /// (page path, target): the editor showing that page moves the cursor there.
    pub goto: RwSignal<Option<(String, Goto)>>,
    /// Text of the last Emacs kill, for yank.
    pub kill_ring: RwSignal<String>,
    /// Pages visited before the current one (most recent last), and the ones left
    /// by going back, for Alt+← / Alt+→.
    pub history_back: RwSignal<Vec<String>>,
    pub history_forward: RwSignal<Vec<String>>,
    /// Page being reached by going back or forward: not recorded as a new visit.
    pub history_arriving: RwSignal<Option<String>>,
}

/// Dialogs, menus and messages.
#[derive(Clone, Copy)]
pub struct Ui {
    pub show_projects: RwSignal<bool>,
    /// Counts the changes to the user's theme files on disk (to list them again).
    pub themes_version: RwSignal<u32>,
    /// The system is set to light (else dark), followed as it changes.
    pub system_light: RwSignal<bool>,
    /// The theme tried in the settings while they are open, before it is applied.
    pub theme_tried: RwSignal<Option<String>>,
    /// The SSH passphrase is asked, to run this again; `true` when the last one was refused.
    pub git_passphrase: RwSignal<Option<(GitOp, bool)>>,
    /// The app holds a passphrase: a refusal now means it is not the right one.
    pub git_passphrase_sent: RwSignal<bool>,
    pub show_new_page: RwSignal<bool>,
    /// The name the new page window opens with (a link followed to a page not
    /// created yet, when the format of new pages is asked).
    pub new_page_name: RwSignal<String>,
    /// The window of the first run (format of the pages, shortcuts).
    pub show_welcome: RwSignal<bool>,
    pub show_quick_open: RwSignal<bool>,
    /// The terminal under the editor (terminal extension), shown.
    pub terminal: RwSignal<bool>,
    /// Zen mode: only the page, full screen.
    pub zen: RwSignal<bool>,
    /// The history window of this page (git extension).
    pub git_history: RwSignal<Option<FileEntry>>,
    /// The diffs shown side by side, not unified.
    pub diff_split: RwSignal<bool>,
    /// The window adding a remote to the project's repository.
    pub show_git_remote: RwSignal<bool>,
    /// The window naming a new branch.
    pub show_git_branch: RwSignal<bool>,
    /// The new version offered, in its window.
    pub update: RwSignal<Option<UpdateInfo>>,
    /// The new version found, even skipped or closed: told on the empty editor.
    pub new_version: RwSignal<Option<UpdateInfo>>,
    /// Asked to rename the active page (its title's field opens): counts the times.
    pub rename_request: RwSignal<u32>,
    /// The page just made (`Sans titre`) whose title's field opens, to name it.
    pub rename_new: RwSignal<Option<String>>,
    /// The video played in the app: the address of the site's player, and the
    /// link to it (to open it in the browser).
    pub video: RwSignal<Option<(String, String)>>,
    /// The changes of a file shown in their tab: its title, and them (None while read).
    pub diff: RwSignal<Option<DiffShown>>,
    /// The file chosen in the git diff page, by its path in the repository.
    pub diff_file: RwSignal<Option<String>>,
    pub search: ProjectSearch,
    /// Open pages changed on disk while they have unsaved changes: which version
    /// to keep is asked for each, one after the other.
    pub disk_conflicts: RwSignal<Vec<String>>,
    /// A file in conflict as a whole (deleted on one side, not text): which side
    /// to keep is asked.
    pub git_whole: RwSignal<Option<String>>,
    /// The file in conflict the next one asked for opens (cycling through them).
    pub git_conflict_next: StoredValue<usize>,
    /// The field to add a tag to the page, over the focused pane.
    pub tag_add: RwSignal<bool>,
    /// Pending confirmation (the webview's own `window.confirm` shows nothing here).
    pub confirm: RwSignal<Option<ConfirmReq>>,
    /// A value asked (a folder's name…).
    pub prompt: RwSignal<Option<PromptReq>>,
    /// Message of the status bar.
    pub status: RwSignal<Option<String>>,
    /// The message of the status bar tells a failure: the one it holds, while shown.
    pub status_error: RwSignal<Option<String>>,
    /// The settings being edited have changes not applied.
    pub settings_pending: RwSignal<bool>,
    /// The message typed for a commit not made yet, and its project.
    pub commit_draft: StoredValue<Option<(String, String)>>,
    /// A message of the status bar with an "Undo" button, and what the button does.
    /// The button shows while the status bar shows that message.
    pub status_undo: RwSignal<Option<(String, Callback<()>)>>,
    /// The shortcut recalled in a toast (numbered, so a timer hides only its own): the action's label and its keys.
    pub key_toast: RwSignal<Option<(u32, Option<String>, String)>>,
    /// Resize bar being dragged.
    pub drag: RwSignal<Option<Drag>>,
    /// Last files dropped on the window, numbered so that the same drop twice is seen:
    /// the editor they fall on adds the images among them.
    pub dropped: RwSignal<Option<(u32, crate::invoke::Dropped)>>,
    /// An S3 sync was asked for (its action): its outcome is told, even when nothing changed.
    pub s3_asked: RwSignal<bool>,
}

/// Global app context — Copy because signals are Copy.
#[derive(Clone, Copy)]
pub struct AppCtx {
    /// The settings in effect.
    pub prefs: RwSignal<Prefs>,
    /// Interface language (from `prefs`).
    pub lang: Memo<Lang>,
    pub keybindings: RwSignal<Keybindings>,
    /// Changes when a word is added to the spelling dictionary: pages are checked again.
    pub spell_words: RwSignal<u32>,
    pub project: ProjectState,
    pub work: Workspace,
    pub ui: Ui,
}

impl Workspace {
    /// The page of the active tab: none when that tab is a special screen (the settings…).
    pub fn active_tab_data(&self) -> Option<Tab> {
        self.active_tab_any().filter(|t| !t.is_special())
    }

    /// The active tab, a page or a special screen.
    pub fn active_tab_any(&self) -> Option<Tab> {
        let idx = self.active_tab.get()?;
        self.tabs.with(|tabs| tabs.get(idx).cloned())
    }

    /// Index of the tab showing the page at `path`.
    pub fn tab_index(&self, path: &str) -> Option<usize> {
        self.tabs.with_untracked(|tabs| tabs.iter().position(|t| t.path == path))
    }

    pub fn has_unsaved_tabs(&self) -> bool {
        self.tabs.with_untracked(|tabs| tabs.iter().any(|t| t.dirty.get_untracked()))
    }

    /// Give the focus to a pane; the tab bar and page opening then act on it.
    pub fn focus_pane(&self, second: bool) {
        if self.split.get_untracked().is_none() || self.focus_second.get_untracked() == second {
            return;
        }
        let current = self.active_tab_any().map(|t| t.path);
        let idx = self.other_path.get_untracked().and_then(|p| self.tab_index(&p));
        if idx.is_some() {
            self.active_tab.set(idx);
            self.other_path.set(current);
        }
        self.focus_second.set(second);
    }

    /// Path of the page shown in a pane (`second`: right / bottom one).
    pub fn pane_path(&self, second: bool) -> Option<String> {
        if self.focus_second.get() == second {
            self.active_tab_any().map(|t| t.path)
        } else {
            self.other_path.get()
        }
    }

    /// Show the tab `idx`, the keyboard in its page.
    pub fn show_tab(&self, idx: usize) {
        self.active_tab.set(Some(idx));
        let page = self.tabs.with_untracked(|tabs| tabs.get(idx).filter(|t| !t.is_special()).map(|t| t.path.clone()));
        if let Some(path) = page { self.goto.set(Some((path, Goto::Focus))); }
    }

    /// Show the tab `idx` in a pane, giving it the focus.
    pub fn show_in_pane(&self, second: bool, idx: usize) {
        self.focus_pane(second);
        self.show_tab(idx);
    }

    /// Emacs `C-x o`.
    pub fn other_window(&self) {
        self.focus_pane(!self.focus_second.get_untracked());
    }

    /// Emacs `C-x 1`: keep only the focused pane.
    pub fn single_window(&self) {
        self.split.set(None);
        self.other_path.set(None);
        self.focus_second.set(false);
    }

    /// Emacs `C-x 0`: close the focused pane; the other one stays.
    pub fn close_window(&self) {
        if self.split.get_untracked().is_none() { return; }
        if let Some(idx) = self.other_path.get_untracked().and_then(|p| self.tab_index(&p)) {
            self.active_tab.set(Some(idx));
        }
        self.single_window();
    }
}
