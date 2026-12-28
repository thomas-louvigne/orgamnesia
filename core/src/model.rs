//! Data exchanged between the backend commands and the interface.

use serde::{Deserialize, Serialize};

/// A page of the project.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    /// Its other names (see `aliases`): links naming them lead to it too.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    /// The `:ID:`s written in it, its own and its headlines': `[[id:…]]` leads to them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ids: Vec<crate::links::PageId>,
}

/// The pages of the project and the links between them, for the graph view.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Graph {
    pub pages: Vec<FileEntry>,
    /// (source, target) indexes in `pages`: each pair once, no page to itself.
    pub links: Vec<(usize, usize)>,
    /// Where each page is in space (x, y, z), in the order of `pages`.
    #[serde(default)]
    pub pos: Vec<[f64; 3]>,
}

/// A `[[link]]` whose page does not exist, with the pages using it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BrokenLink {
    pub target: String,
    pub sources: Vec<String>,
    /// Total number of times the link appears in the project.
    #[serde(default)]
    pub count: usize,
}

/// Git state of a project folder, as shown under the project name.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct GitStatus {
    /// The folder is inside a git work tree.
    pub repo: bool,
    /// Current branch, `None` when detached.
    pub branch: Option<String>,
    /// The branch tracks a remote branch.
    pub upstream: bool,
    /// Files changed, staged or untracked (to commit).
    pub changes: u32,
    /// Commits not pushed yet.
    pub ahead: u32,
    /// Commits of the remote not pulled yet (as of the last fetch).
    pub behind: u32,
    /// Files in conflict (a merge or a rebase stopped on them).
    #[serde(default)]
    pub conflicts: u32,
    /// Full paths of the files in conflict that are in the project.
    #[serde(default)]
    pub conflict_files: Vec<String>,
    /// A merge or a rebase is in progress: its conflicts resolved, the commit
    /// ends it.
    #[serde(default)]
    pub merging: bool,
    /// What is in progress is a rebase (made in a terminal): the commit continues
    /// it, with the messages of its commits.
    #[serde(default)]
    pub rebasing: bool,
    /// Full paths of the files in conflict that are not resolved in a page: deleted
    /// on one side, not text (an image), not a page or outside the project. One
    /// side is kept, or the file deleted (`ConflictChoice`).
    #[serde(default)]
    pub conflict_whole: Vec<String>,
    /// Changes put aside in git's stash (a pull's own, which could not be put
    /// back): to put back, or throw away.
    #[serde(default)]
    pub stashes: u32,
    /// The repository has a remote.
    #[serde(default)]
    pub remote: bool,
    /// Git can't read the folder for another reason than it not being a
    /// repository: what it says.
    #[serde(default)]
    pub error: Option<String>,
    /// Files of the project that differ from the remote branch (changed, or
    /// committed and not pushed): their full paths. Without a remote branch,
    /// those differing from the last commit.
    #[serde(default)]
    pub unpushed: Vec<String>,
}

/// A newer version of the app, found by the updater.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct UpdateInfo {
    pub version: String,
    /// The version running.
    pub current: String,
    /// What changed in each version since the one running, newest first.
    pub changes: Vec<VersionNotes>,
    /// The app can install it itself; else (a package of the system's package
    /// manager, Arch…) it is only told about, with the page to get it.
    pub can_install: bool,
}

/// Who brings the new versions of this copy, said by the package's build in
/// `ORGAMNESIA_PACKAGE` (read by the backend and the frontend, built together).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Package {
    /// No package manager: the app itself (installer, AppImage, .deb) or a manual install.
    None,
    /// The AUR (`packaging/arch-release`): the app tells about a new version, the AUR helper installs it.
    Aur,
    /// Flathub: it updates the app, which doesn't look for new versions.
    Flatpak,
}

impl Package {
    pub fn current() -> Package {
        match option_env!("ORGAMNESIA_PACKAGE") {
            Some("aur") => Package::Aur,
            Some("flatpak") => Package::Flatpak,
            _ => Package::None,
        }
    }
}

/// What changed in a version, as the changelogs say it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct VersionNotes {
    pub version: String,
    #[serde(default)]
    pub date: Option<String>,
    #[serde(default)]
    pub en: Vec<String>,
    #[serde(default)]
    pub fr: Vec<String>,
}

/// A commit of the history of a page (`git log --follow`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GitCommit {
    pub hash: String,
    /// Seconds since the epoch.
    pub date: i64,
    pub author: String,
    /// First line of the message.
    pub subject: String,
    /// Path of the page in that commit, relative to the root of the repository
    /// (it may have been renamed since).
    pub path: String,
    /// On no remote branch yet: made here, not pushed.
    #[serde(default)]
    pub local: bool,
}

/// Where org-bloom builds the site of a project, as its config file says.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct SiteConfig {
    /// The config file read: `org-bloom.toml` at the root of the project.
    pub config: String,
    /// The file exists.
    pub exists: bool,
    /// The `output_dir` of its `[site]` table, as an absolute path; `None`
    /// when not set.
    pub output_dir: Option<String>,
    /// When the site was last built (last change of that folder, in seconds
    /// since the epoch); `None` when it has never been built.
    #[serde(default)]
    pub built_at: Option<u64>,
}

/// What happened to a file of the project since the last commit.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum GitChangeKind { Added, Modified, Deleted, Renamed }

/// What becomes of a file in conflict as a whole (see `GitStatus::conflict_whole`):
/// the version of this side (the local one), the other's, or none.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ConflictChoice { Mine, Theirs, Delete }

/// A file of the project changed since the last commit (`git status`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GitChange {
    /// Path relative to the root of the repository.
    pub path: String,
    pub kind: GitChangeKind,
    /// Path before a rename.
    #[serde(default)]
    pub old_path: Option<String>,
}

/// An org-mode tag of the project and how many pages and headlines carry it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TagCount {
    pub name: String,
    pub count: usize,
}

/// A page, or a headline of it, matching a tag search.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TagHit {
    pub page: String,
    pub path: String,
    /// `None` when the whole page matches (`#+FILETAGS:`).
    pub heading: Option<String>,
    pub level: usize,
    pub line: usize,
    /// All its tags, inherited ones included.
    pub tags: Vec<String>,
}

/// A headline with a TODO keyword, somewhere in the project.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TodoHit {
    pub page: String,
    pub path: String,
    pub keyword: String,
    pub done: bool,
    /// The title after the keyword, without its tags.
    pub title: String,
    pub level: usize,
    /// Line of the headline in the page (0-based).
    pub line: usize,
    /// It has a `SCHEDULED:` or `DEADLINE:` date.
    #[serde(default)]
    pub dated: bool,
    /// The people it is given to (its title is without their `@name`).
    #[serde(default)]
    pub people: Vec<String>,
}

/// A page's name, or one of its aliases, written in another page without a link.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MentionHit {
    /// The page writing it, and its file.
    pub page: String,
    pub path: String,
    /// Line in that page (0-based), and char range in its text.
    pub line: usize,
    pub start: usize,
    pub end: usize,
    /// The text of the mention, as written.
    pub text: String,
    /// The name a link to the page mentioned uses (its name, or the alias written).
    pub target: String,
    /// Its line, trimmed.
    pub context: String,
}

/// A line of the agenda: a headline on a day, somewhere in the project.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AgendaHit {
    pub page: String,
    pub path: String,
    /// Line of the headline in the page (0-based).
    pub line: usize,
    /// The day (from 1970-01-01) it is shown on.
    pub day: i64,
    pub when: crate::agenda::When,
    /// `14:30`.
    pub time: Option<String>,
    /// Days late; below 0, days left before a deadline shown early.
    pub late: i64,
    pub keyword: Option<String>,
    pub done: bool,
    pub title: String,
    /// For a timestamp: which of the headline's.
    pub stamp: usize,
    /// The people it is given to.
    #[serde(default)]
    pub people: Vec<String>,
}

/// Pages changed on disk by another program since the last look.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VaultChanges {
    /// All the pages of the project, as now on disk.
    pub files: Vec<FileEntry>,
    /// Paths of the pages created or modified.
    pub changed: Vec<String>,
    /// Paths of the pages deleted.
    pub removed: Vec<String>,
}

/// The commit message `template` with its fields filled: `{date}` (2025-10-29),
/// `{time}` (14:05), `{count}` (number of files) and `{files}` (their names, the
/// pages without `pages/` nor their extension).
pub fn fill_template(template: &str, changes: &[GitChange], date: &str, time: &str) -> String {
    let files: Vec<&str> = changes.iter().map(|c| {
        let file = c.path.strip_prefix("pages/").unwrap_or(&c.path);
        crate::format::split_ext(file).map_or(file, |(stem, _)| stem)
    }).collect();
    template.replace("{date}", date).replace("{time}", time)
        .replace("{count}", &changes.len().to_string()).replace("{files}", &files.join(", "))
}
