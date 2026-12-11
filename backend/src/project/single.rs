//! Single-file editing: a page given on the command line outside any project,
//! opened alone; then, on demand, a project made for it.

use std::path::Path;

use orgamnesia_core::{FileEntry, Formats, TagSyntax};

use super::{files, Project};
use crate::error::AppError;

/// `path` is a page (an existing `.org` or `.md` file).
pub fn page_file(path: &str) -> bool {
    let p = Path::new(path);
    p.is_file() && files::page_format(p).is_some()
}

impl Project {
    /// The file `file` alone as the project: its folder is the project's, but
    /// it is the only page; nothing is created around it.
    pub fn open_file(file: &str, tags: TagSyntax, formats: Formats, journal: &str, templates: &str) -> Result<Self, AppError> {
        // Only a page: another file would be shown and saved as one
        if !page_file(file) { return Err(AppError::NotAPageFile(file.to_string())); }
        let file = crate::slash(std::fs::canonicalize(file)?);
        let dir = Path::new(&file).parent().ok_or_else(|| AppError::NotAFolder(file.clone()))?.to_path_buf();
        Self::load(&crate::slash(&dir), dir, Some(file), tags, formats, journal, templates)
    }

    /// The file edited alone (see `open_file`), if so.
    pub fn single_file(&self) -> Option<&str> {
        self.only.as_deref()
    }

    /// The pages on disk: all the project's, or the single file.
    pub(super) fn list(&self) -> Result<Vec<FileEntry>, AppError> {
        match &self.only {
            Some(f) => Ok(vec![FileEntry { name: files::page_name(f), path: f.clone(), ..Default::default() }]),
            None => files::list_pages(&self.path, self.formats, &self.journal, &self.templates),
        }
    }
}

/// A project made in `folder` for the page `file` edited alone: its `pages/`
/// gets `file` copied, or with `move_all` every page of `file`'s folder moved
/// (those of the same name already there left in place). Returns where `file` now is.
pub fn make_project(file: &str, folder: &str, move_all: bool) -> Result<String, AppError> {
    let pages = Path::new(folder).join("pages");
    std::fs::create_dir_all(&pages)?;
    std::fs::create_dir_all(Path::new(folder).join("assets"))?;
    let src = Path::new(file);
    let target = |p: &Path| pages.join(p.file_name().unwrap_or_default());
    if move_all {
        let dir = src.parent().ok_or_else(|| AppError::NotAFolder(file.to_string()))?;
        for entry in std::fs::read_dir(dir)?.flatten() {
            let p = entry.path();
            let to = target(&p);
            if p.is_file() && files::page_format(&p).is_some() && !to.exists() {
                // Another disk: no rename, a copy then the deletion
                if std::fs::rename(&p, &to).is_err() {
                    std::fs::copy(&p, &to)?;
                    std::fs::remove_file(&p)?;
                }
            }
        }
    } else if !target(src).exists() {
        std::fs::copy(src, target(src))?;
    }
    Ok(crate::slash(target(src)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use orgamnesia_core::Hashtags;

    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("orgamnesia-single-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for f in ["note.org", "autre.md", "image.png"] { std::fs::write(dir.join(f), "* x\n").unwrap(); }
        dir
    }

    #[test]
    fn a_file_alone_is_the_only_page() {
        let dir = folder("alone");
        let file = crate::slash(dir.join("note.org"));
        assert!(page_file(&file) && !page_file(&crate::slash(dir.join("image.png"))));
        let p = Project::open_file(&file, Hashtags::Dashes.into(), Formats::default(), "journal", "templates").unwrap();
        assert_eq!(p.files().len(), 1);
        assert!(p.single_file().is_some());
        assert!(!dir.join("pages").exists(), "nothing created around it");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_project_made_for_it() {
        let dir = folder("make");
        let file = crate::slash(dir.join("note.org"));
        let copied = make_project(&file, &crate::slash(dir.join("p1")), false).unwrap();
        assert!(copied.ends_with("p1/pages/note.org") && dir.join("note.org").exists());
        let moved = make_project(&file, &crate::slash(dir.join("p2")), true).unwrap();
        assert!(Path::new(&moved).exists() && dir.join("p2/pages/autre.md").exists());
        assert!(!dir.join("note.org").exists() && dir.join("image.png").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
