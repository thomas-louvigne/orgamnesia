//! The file for AI assistants (see `orgamnesia_core::ai`) written at the root of the project.

use std::io::Write;
use std::path::Path;

use orgamnesia_core::ai;

use super::Project;
use crate::AppError;

impl Project {
    /// Write the file `name` (`CLAUDE.md` or `AGENTS.md`), never over one that is there.
    pub fn prepare_for_ai(&self, name: &str) -> Result<(), AppError> {
        if self.only.is_some() { return Err(AppError::NoProject); }
        if !ai::FILES.contains(&name) { return Err(AppError::InvalidName(name.to_string())); }
        let file = std::fs::File::options().write(true).create_new(true).open(Path::new(&self.path).join(name));
        match file {
            Ok(mut file) => Ok(file.write_all(ai::text().as_bytes())?),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(AppError::FileExists(name.to_string())),
            Err(e) => Err(e.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn written_once_and_no_page() {
        // A folder of pages without `pages/`: the file is beside them
        let dir = crate::testing::folder("prepare-ai");
        std::fs::write(dir.join("Note.md"), "x").unwrap();
        let mut p = Project::open(&crate::slash(&dir), orgamnesia_core::Hashtags::Off.into(), orgamnesia_core::Formats::default(), "journals", "templates").unwrap();
        p.prepare_for_ai("CLAUDE.md").unwrap();
        std::fs::write(dir.join("CLAUDE.md"), "mine").unwrap();
        assert!(matches!(p.prepare_for_ai("CLAUDE.md"), Err(AppError::FileExists(_))));
        assert_eq!(std::fs::read_to_string(dir.join("CLAUDE.md")).unwrap(), "mine");
        assert!(matches!(p.prepare_for_ai("Note.md"), Err(AppError::InvalidName(_))));
        let _ = p.refresh(orgamnesia_core::Hashtags::Off.into()).unwrap();
        assert_eq!(p.files().iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Note"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
