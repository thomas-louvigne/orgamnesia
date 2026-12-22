//! `.orgzlyignore` kept up to date in the project's folder (see
//! `orgamnesia_core::orgzly`): the templates' folder and the trash left aside by Orgzly.

use std::path::Path;

use orgamnesia_core::orgzly;

use super::{files, Project};

impl Project {
    /// Add to `.orgzlyignore` (made when there is none) the folders of the
    /// templates and of the trash it lacks. Not for a page edited alone.
    pub fn orgzly_ignore(&self) -> std::io::Result<()> {
        if self.only.is_some() { return Ok(()); }
        let templates = files::templates_dir(&self.path, &self.templates);
        let templates = templates.strip_prefix(&self.path).map(crate::slash).unwrap_or_else(|_| "templates".into());
        let file = Path::new(&self.path).join(orgzly::FILE);
        let existing = std::fs::read_to_string(&file).unwrap_or_default();
        match orgzly::with_folders(&existing, &[&templates, ".trash"]) {
            Some(text) => crate::write_atomic(&file, text),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn written_in_the_project() {
        let dir = crate::testing::folder("orgzly-ignore");
        std::fs::create_dir_all(dir.join("pages")).unwrap();
        let path = crate::slash(&dir);
        let p = super::Project::open(&path, orgamnesia_core::Hashtags::Off.into(), orgamnesia_core::Formats::default(), "journals", "_meta/Modèles").unwrap();
        std::fs::write(dir.join(".orgzlyignore"), "*.bak").unwrap();
        p.orgzly_ignore().unwrap();
        assert_eq!(std::fs::read_to_string(dir.join(".orgzlyignore")).unwrap(), "*.bak\n_meta/Modèles/\n.trash/\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
