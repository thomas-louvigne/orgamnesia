//! The special screens shown in a tab beside the pages (the settings, the agenda,
//! the graph, a commit…): each one a reserved path, `orgamnesia:settings`, that
//! no page can have.

/// A screen shown in a tab that is not a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Special {
    Settings,
    Agenda,
    Graph,
    Commit,
    /// A branch compared with this one, merged in.
    Branches,
    /// The git history of a page.
    History,
    /// A repository cloned as a new project.
    Clone,
    /// The name and email git signs the commits with.
    Identity,
    /// The new version offered.
    Update,
    /// The cheat sheet of the shortcuts.
    Shortcuts,
    /// A video played.
    Video,
    /// The search (and replacement) in every page of the project.
    Search,
    /// What changed in a file (a commit, a branch compared).
    Diff,
    /// The files changed since the last commit, and what changed in each.
    Changes,
    /// The terminal's: the pages in the trash.
    Trash,
    /// The terminal's: what a tag tags.
    Tag,
    /// The terminal's: the links of a page.
    Links,
    /// The terminal's: the page a link leads to, read.
    Preview,
}

const PREFIX: &str = "orgamnesia:";

impl Special {
    pub const ALL: [Special; 18] = [
        Self::Settings, Self::Agenda, Self::Graph, Self::Commit, Self::Branches, Self::History,
        Self::Clone, Self::Identity, Self::Update, Self::Shortcuts, Self::Video, Self::Search, Self::Diff, Self::Changes,
        Self::Trash, Self::Tag, Self::Links, Self::Preview,
    ];

    /// Its name in its path, and the key of its tab's label.
    pub fn id(self) -> &'static str {
        match self {
            Self::Settings => "settings",
            Self::Agenda => "agenda",
            Self::Graph => "graph",
            Self::Commit => "commit",
            Self::Branches => "branches",
            Self::History => "history",
            Self::Clone => "clone",
            Self::Identity => "identity",
            Self::Update => "update",
            Self::Shortcuts => "shortcuts",
            Self::Video => "video",
            Self::Search => "search",
            Self::Diff => "diff",
            Self::Changes => "changes",
            Self::Trash => "trash",
            Self::Tag => "tag",
            Self::Links => "links",
            Self::Preview => "preview",
        }
    }

    /// The path of its tab.
    pub fn path(self) -> String {
        format!("{PREFIX}{}", self.id())
    }

    /// The screen a tab's path stands for; `None` for a page.
    pub fn of(path: &str) -> Option<Special> {
        let id = path.strip_prefix(PREFIX)?;
        Self::ALL.into_iter().find(|s| s.id() == id)
    }
}

/// Whether the tab of `path` is a special screen, not a page.
pub fn is_special(path: &str) -> bool {
    Special::of(path).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_round_trip() {
        for s in Special::ALL { assert_eq!(Special::of(&s.path()), Some(s)); }
        assert_eq!(Special::of("/home/me/notes/settings.org"), None);
        assert_eq!(Special::of("orgamnesia:nothing"), None);
        assert!(!is_special("Notes.org"));
    }
}
