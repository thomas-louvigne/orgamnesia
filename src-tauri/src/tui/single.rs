//! Single-file editing in the terminal, as in the window: a page given on the
//! command line outside any project, edited alone; a project made for it on
//! demand (`create_project` in the command list), with the other pages of its
//! folder or not.

use super::{commands::Then, App};

impl App {
    /// The page given on the command line, edited; alone, a project offered for it.
    pub(super) fn open_start_file(&mut self, file: &str) {
        // Alone, the path as the project knows it (made canonical)
        let path = self.project.single_file().unwrap_or(file).to_string();
        self.edit(&path);
        if self.project.single_file().is_some() {
            self.ask("This page is in no project: it is edited alone. Make a project for it? (y/n) ", "", Then::MakeProject);
        }
    }

    /// The file `path` opened (`open_file`): a page of the project edited; another
    /// one edited alone, the project left (its pages saved first).
    pub(super) fn open_file(&mut self, path: &str) {
        let path = crate::slash(crate::expand_home(path.trim()));
        if self.project.files().iter().any(|f| f.path == path) { return self.edit(&path); }
        if !self.close() { return; }
        let p = &self.prefs;
        match crate::project::Project::open_file(&path, p.tags(), p.formats(), &p.journal_folder, &p.templates_folder) {
            Ok(project) => {
                self.take_project(project);
                self.open_start_file(&path);
            }
            Err(e) => self.status = e.to_string(),
        }
    }

    /// The folder of the project to make for the file edited alone.
    pub(super) fn ask_project_folder(&mut self) {
        let Some(file) = self.project.single_file() else {
            self.status = "create_project: only for a page edited alone".into();
            return;
        };
        let around = std::path::Path::new(file).parent().and_then(|d| d.parent()).map(|d| format!("{}/", crate::slash(d))).unwrap_or_default();
        self.ask("Folder of the new project (made if needed): ", &around, Then::ProjectFolder);
    }

    pub(super) fn ask_move_pages(&mut self, folder: String) {
        self.ask("Move every .org and .md page of its folder into it (y), or only copy this one (n)? ", "", Then::MovePages(folder));
    }

    /// The project made in `folder` for the file edited alone (saved first), then opened on it.
    pub(super) fn make_project(&mut self, folder: &str, move_all: bool) {
        let Some(file) = self.project.single_file().map(str::to_string) else { return };
        if !self.save() { return; }
        let folder = crate::expand_home(folder);
        match crate::project::make_project(&file, &folder, move_all) {
            Ok(page) => {
                self.switch_project(&folder);
                if self.project.single_file().is_none() {
                    self.projects.retain(|p| p != &folder);
                    self.projects.insert(0, folder);
                    self.edit(&page);
                }
            }
            Err(e) => self.status = e.to_string(),
        }
    }
}
