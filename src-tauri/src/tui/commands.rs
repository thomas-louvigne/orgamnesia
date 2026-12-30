//! What the terminal does beyond the editor: the line at the bottom where a
//! value is typed (Emacs' minibuffer: a link, a date, a tag, a search…), the
//! window over the page (shortcuts, history, links), and the actions of the
//! window's shortcuts done with the project (search, replace, git, projects).

use orgamnesia_core::keybindings::{APP_ACTIONS, EDITOR_ACTIONS};
use orgamnesia_core::{agenda::{self, When}, edit::Stamp, Format, Frame, ReplaceSkip, SearchOptions};

use super::{frames::Popup, keys, App, Mode};

/// A value asked at the bottom of the screen, and what it is for.
pub struct Prompt {
    pub label: String,
    /// The value typed, in an editor of one line (see `prompt`).
    pub field: Box<super::editor::Editor>,
    pub(super) then: Then,
    /// The names Tab went through (completing what was typed), the one shown.
    pub choices: Vec<String>,
    pub choice: usize,
}

impl Prompt {
    /// Whether it asks which text of a page changed on disk to keep.
    pub(super) fn asks_disk_conflict(&self) -> bool {
        matches!(self.then, Then::DiskConflict(_))
    }
}

impl Prompt {
    /// What Tab completes the value with: the tags, the pages, the folders.
    pub(super) fn completes(&self) -> Option<fn(&App) -> Vec<String>> {
        match self.then {
            Then::AddTag | Then::TodoFilter => Some(App::tag_names),
            Then::LinkTarget { .. } => Some(App::link_names),
            Then::NewFolder | Then::MovePage(_) | Then::RenameFolder | Then::RenameFolderTo(_) | Then::DeleteFolder => Some(App::folder_names),
            Then::CompareBranch => Some(App::branch_names),
            _ => None,
        }
    }
}

pub(super) enum Then {
    /// A link written over `a..b` of the page edited: its target, then its text.
    LinkTarget { a: usize, b: usize, text: String },
    LinkText { a: usize, b: usize, target: String },
    /// An image file copied into the project and linked at the cursor.
    Image,
    /// The file for AI assistants: `CLAUDE.md` (`c`) or `AGENTS.md` (`a`).
    AiFile,
    /// A date written over `a..b`, as `2026-11-20` or `2026-11-20 14:30`.
    Date { a: usize, b: usize, active: bool, rest: String },
    /// The `SCHEDULED:` or `DEADLINE:` date of the headline of the cursor.
    Plan(&'static str),
    /// The same, for a headline of the agenda (its page, line), the agenda then
    /// shown again from its day, on the line it was on.
    AgendaPlan { path: String, line: usize, key: &'static str, from: i64, selected: usize },
    /// What the TODO frame shows.
    TodoFilter,
    /// The page's `query-replace`: what to replace, then with what.
    ReplaceFrom,
    ReplaceTo(String),
    AddTag,
    ProjectSearch,
    ProjectReplaceFrom,
    ProjectReplaceTo(String),
    ProjectReplaceSure(String, String),
    /// The page at this path to the trash (`y`).
    DeletePage(String),
    /// Every page of the trash deleted for good (`y`).
    EmptyTrash,
    ConvertLinks,
    /// The format of the new page named so (`ask_format`).
    NewPage(String),
    /// The page at this path renamed.
    Rename(String),
    /// A template of this name made (in the default format), then edited.
    NewTemplate,
    /// A folder of this name made (`Jeux/Quêtes`).
    NewFolder,
    /// The page at this path moved to the folder typed (empty: at the top).
    MovePage(String),
    /// The folder to rename, then its new name.
    RenameFolder,
    RenameFolderTo(String),
    /// The folder to delete, then `y` to be sure.
    DeleteFolder,
    DeleteFolderSure(String),
    /// This template (filled) on a page already written: added at the cursor (`y`,
    /// `a`), or put in the page's place (`r`, when it holds a template already).
    ApplyTemplate { name: String, text: String, replace: bool },
    /// The JSON settings files of older versions deleted (`y`), or kept for good.
    RemoveJson(Vec<crate::config_files::File>, Box<crate::settings::Settings>),
    /// One of the projects, by its number.
    Project(Vec<String>),
    /// The file edited alone: a project made for it (`y`), in the folder typed,
    /// with the other pages of its folder moved there (`y`) or not.
    MakeProject,
    ProjectFolder,
    MovePages(String),
    /// The file at the path typed, opened (`open_file`).
    OpenFile,
    /// The page at this path, changed on disk while edited: the text edited kept
    /// (`y`, saved) or the one on disk taken.
    DiskConflict(String),
    /// The passphrase of the SSH key this git command needs, done again with it.
    Passphrase(super::git::Op),
    /// The branch compared with this one (its files listed, `m` merges it).
    CompareBranch,
    /// The merge in progress given up (`y`).
    MergeAbort,
    /// The side kept of this file in conflict as a whole (`m`, `t`), or it deleted (`d`).
    WholeConflict(String),
    /// The changes left in the stash thrown away (`y`).
    StashDrop,
}

/// The actions of the shortcuts the terminal does not do.
pub(super) const NOT_HERE: &[&str] = &["export_pdf", "export_html", "spell_next"];

impl App {
    /// A new page named like a tag (being edited): offer the template `Tag` (the
    /// project's, else the suggested one), its `{{links}}` the pages pointing to it.
    pub(super) fn offer_tag_template(&mut self, page: &orgamnesia_core::FileEntry) {
        use orgamnesia_core::templates::{self, TAG_TEMPLATE};
        let ic = self.prefs.case_insensitive_links;
        let key = |s: &str| orgamnesia_core::names::page_key(s, ic);
        let title = page.name.rsplit('/').next().unwrap_or(&page.name);
        if !self.project.tags(self.prefs.tags().org).iter().any(|t| key(&t.name) == key(title)) { return; }
        let format = Format::of_page(&page.path);
        let text = self.project.templates().into_iter()
            .find(|t| t.name == TAG_TEMPLATE && Format::of_page(&t.path) == format)
            .and_then(|t| self.project.read(&t.path).ok())
            .unwrap_or_else(|| templates::tag_template(&self.prefs.lang, format).to_string());
        let names = self.project.backlinks(&page.path, ic);
        let links = self.with_link_writer(&page.path, |w| w.targets(&names));
        let text = templates::with_links(&templates::fill(&text, title, crate::tui::quick::now()), &links, format);
        let text = self.links_filled(&page.path, &text, format).unwrap_or(text);
        let label = format!("Named like a tag: apply the template “Tag”? ({} pages point to it) (y/n) ", names.len());
        self.ask(&label, "", Then::ApplyTemplate { name: TAG_TEMPLATE.into(), text, replace: false });
    }

    pub(super) fn ask(&mut self, label: &str, input: &str, then: Then) {
        self.mode = Mode::Prompt(Prompt { label: label.to_string(), field: Box::new(super::prompt::field(input)), then, choices: vec![], choice: 0 });
    }

    /// The value typed in the prompt given (Enter).
    pub(super) fn submit(&mut self) {
        if !matches!(self.mode, Mode::Prompt(_)) { return; }
        let Mode::Prompt(p) = self.normal() else { return };
        let (input, then) = (p.input().trim().to_string(), p.then);
        match then {
            Then::LinkTarget { a, b, text } if !input.is_empty() => self.ask("Description: ", &text, Then::LinkText { a, b, target: input }),
            Then::LinkText { a, b, target } => if let Some(e) = &mut self.editor {
                e.put(a, b, &orgamnesia_core::edit::format_link(&target, &input));
            },
            Then::Image if input.is_empty() => if !self.paste_image() { self.status = "no image in the clipboard".into() },
            Then::Image => if let Some(e) = &self.editor {
                let link = self.project.import_image(&e.path, &input);
                self.put_image(link);
            },
            Then::AiFile => {
                let name = match input.to_lowercase().as_str() { "c" => "CLAUDE.md", "a" => "AGENTS.md", _ => return };
                self.status = match self.project.prepare_for_ai(name) {
                    Ok(()) => format!("{name} written at the root of the project: adapt it to your notes"),
                    Err(e) => e.to_string(),
                };
            }
            Then::Date { a, b, active, rest } => {
                let (date, time) = input.split_once(' ').unwrap_or((&input, ""));
                match (Stamp::from_fields(date, time, active, &rest), &mut self.editor) {
                    (Some(stamp), Some(e)) => e.put(a, b, &stamp.text()),
                    _ => self.status = format!("not a date: {input}"),
                }
            }
            Then::ReplaceFrom if !input.is_empty() => self.ask(&format!("Replace “{input}” with: "), "", Then::ReplaceTo(input)),
            Then::ReplaceTo(from) => {
                let found = self.editor.as_mut().is_some_and(|e| e.start_replace(&from));
                if found { self.mode = Mode::Replace(from, input); } else { self.status = format!("“{from}” not found"); }
            }
            Then::AddTag if !input.is_empty() => self.add_tag(&input),
            Then::Plan(key) => {
                let today = super::editor::now().day_number();
                let Some(e) = &mut self.editor else { return };
                match agenda::plan_typed(&e.text(), e.line(), e.format(), key, &input, today) {
                    Ok(Some(edit)) => e.edits(&[edit]),
                    Ok(None) => {}
                    Err(_) => self.status = format!("not a date: {input}"),
                }
            }
            Then::AgendaPlan { path, line, key, from, selected } => {
                let today = super::editor::now().day_number();
                let format = Format::of_page(&path);
                let mut bad = false;
                self.change_page(&path, |text| match agenda::plan_typed(text, line, format, key, &input, today) {
                    Ok(edit) => edit.map(|e| vec![e]),
                    Err(_) => { bad = true; None }
                });
                self.agenda(from, selected);
                if bad { self.status = format!("not a date: {input}"); }
            }
            Then::TodoFilter => {
                self.todo_filter = input;
                self.panel(Frame::Todos);
            }
            Then::ProjectSearch if !input.is_empty() => self.project_search(&input),
            Then::ProjectReplaceFrom if !input.is_empty() => self.ask(&format!("Replace “{input}” in the project with: "), "", Then::ProjectReplaceTo(input)),
            Then::ProjectReplaceTo(from) => {
                let n = self.project.search(&from, SearchOptions::default(), &Default::default()).total;
                if n == 0 { self.status = format!("“{from}” not found"); return; }
                self.ask(&format!("Replace {n} × “{from}” with “{input}”? (y/n) "), "", Then::ProjectReplaceSure(from, input));
            }
            Then::ProjectReplaceSure(from, to) if yes(&input) => self.project_replace(&from, &to),
            Then::RemoveJson(files, mut settings) => {
                let Some(dir) = self.config_dir.clone() else { return };
                let done = if yes(&input) {
                    crate::config_files::remove_json(&dir, &files)
                } else {
                    settings.keep_json = true;
                    crate::settings::save_state(&dir, &settings)
                };
                self.status = match done { Ok(()) => String::new(), Err(e) => e.to_string() };
            }
            Then::Passphrase(op) => self.passphrase_typed(p.field.text(), op),
            Then::DeletePage(path) if yes(&input) => self.delete_page(&path),
            Then::EmptyTrash if yes(&input) => self.status = match self.project.empty_trash() {
                Ok(n) => format!("{n} pages deleted for good"),
                Err(e) => e.to_string(),
            },
            Then::ConvertLinks if yes(&input) => self.convert_links(),
            Then::Rename(old) if !input.is_empty() => self.rename(&old, &input),
            Then::NewPage(name) => {
                let format = match input.to_lowercase().as_str() { "md" | "markdown" => Format::Markdown, _ => Format::Org };
                match self.project.create(&name, Some(format), self.prefs.tags()) {
                    Ok(page) => { self.folders_changed(); self.edit(&page.path); self.offer_tag_template(&page) }
                    Err(e) => self.status = e.to_string(),
                }
            }
            Then::ApplyTemplate { name, text, replace } => match input.to_lowercase().as_str() {
                "r" if replace => self.put_template(&name, &text, true),
                "y" | "o" | "yes" | "oui" | "a" => self.put_template(&name, &text, false),
                _ => {}
            },
            Then::NewFolder if !input.is_empty() => match self.project.create_folder(&input) {
                Ok(name) => { self.folders_changed(); self.status = format!("folder {name} made") }
                Err(e) => self.status = e.to_string(),
            },
            Then::MovePage(path) => {
                let name = self.project.name_of(&path);
                let leaf = name.rsplit('/').next().unwrap_or(&name).to_string();
                let folder = input.trim_matches('/');
                self.rename(&path, &if folder.is_empty() { leaf } else { format!("{folder}/{leaf}") });
            }
            Then::RenameFolder if !input.is_empty() => {
                let label = format!("Rename the folder “{input}” to: ");
                self.ask(&label, &input.clone(), Then::RenameFolderTo(input));
            }
            Then::RenameFolderTo(old) if !input.is_empty() => self.rename_folder(&old, &input),
            Then::DeleteFolder if !input.is_empty() => {
                let count = self.project.files().iter().filter(|f| f.name.starts_with(&format!("{input}/"))).count();
                self.ask(&format!("Delete the folder “{input}”, its {count} pages to the trash? (y/n) "), "", Then::DeleteFolderSure(input));
            }
            Then::DeleteFolderSure(name) => if yes(&input) {
                if !self.save() || !self.save_other() { return; }
                match self.project.delete_folder(&name) {
                    Ok(trashed) => {
                        let prefix = format!("{name}/");
                        let gone = |p: &String| self.project.name_of(p).starts_with(&prefix);
                        let gone: Vec<String> = self.tabs.iter().filter(|p| gone(p)).cloned().collect();
                        self.tabs.retain(|p| !gone.contains(p));
                        if self.other.as_ref().is_some_and(|o| gone.contains(&o.path)) { self.single(); }
                        if self.editor.as_ref().is_some_and(|e| gone.contains(&e.path)) { self.editor = None; }
                        self.folders_changed();
                        self.status = format!("folder {name} deleted, {} pages in the trash", trashed.len());
                    }
                    Err(e) => self.status = e.to_string(),
                }
            },
            Then::NewTemplate if !input.is_empty() => match self.project.create_template(&input, self.prefs.page_format(), "") {
                Ok(t) => self.edit(&t.path),
                Err(e) => self.status = e.to_string(),
            },
            Then::DiskConflict(path) => if yes(&input) {
                // `refresh` has seen the change: writing goes through
                if self.save() && self.save_other() { self.status = format!("{}: your text kept", self.project.name_of(&path)); }
            } else {
                self.reread(&path, true);
                self.status = format!("{}: the text on disk taken", self.project.name_of(&path));
            },
            Then::CompareBranch if !input.is_empty() => self.compare_branch(&input),
            Then::MergeAbort => if yes(&input) { self.merge_abort() },
            Then::WholeConflict(path) => self.whole_typed(path, &input),
            Then::StashDrop => if yes(&input) { self.stash_drop() },
            Then::MakeProject => if yes(&input) { self.ask_project_folder() },
            Then::ProjectFolder if !input.is_empty() => self.ask_move_pages(input),
            Then::OpenFile if !input.is_empty() => self.open_file(&input),
            Then::MovePages(folder) => self.make_project(&folder, yes(&input)),
            Then::Project(paths) => match input.parse::<usize>().ok().and_then(|n| paths.get(n.wrapping_sub(1))) {
                Some(path) => self.switch_project(&path.clone()),
                None => self.status = "no such project".into(),
            },
            _ => {}
        }
    }

    /// Do an action of the window's shortcuts that is not the editor's nor
    /// moving between pages: `None` when the terminal does not know it.
    pub(super) fn command(&mut self, id: &str) -> Option<()> {
        let editing = self.editor.is_some();
        match id {
            "show_shortcuts" => self.show_shortcuts(),
            "insert_link" if editing => {
                let Some(e) = &self.editor else { return Some(()) };
                let (a, b, target, text) = e.link_here();
                self.ask("Link to: ", &target, Then::LinkTarget { a, b, text });
            }
            "insert_image" if editing => self.ask("Image file (empty: the clipboard's image): ", "", Then::Image),
            // Nothing copied here yet: maybe an image, in another application
            "paste" | "yank" if self.editor.as_ref().is_some_and(|e| e.ring.is_empty()) => return self.paste_image().then_some(()),
            "prepare_for_ai" => self.ask("File for the AI assistants: (c) CLAUDE.md for Claude Code, (a) AGENTS.md for the others: ", "", Then::AiFile),
            "insert_date" | "insert_inactive_date" if editing => {
                let Some(e) = &self.editor else { return Some(()) };
                let (a, b, s) = e.date_here(id == "insert_date");
                let time = s.time_field();
                let value = if time.is_empty() { s.date_field() } else { format!("{} {time}", s.date_field()) };
                self.ask("Date: ", &value, Then::Date { a, b, active: s.active, rest: s.rest });
            }
            "schedule" | "deadline" if editing => {
                let Some(e) = &self.editor else { return Some(()) };
                let (key, when) = if id == "schedule" { (agenda::SCHEDULED, When::Scheduled) } else { (agenda::DEADLINE, When::Deadline) };
                let text = e.text();
                let Some(head) = agenda::headline_of(&text, e.line(), e.format()) else {
                    self.status = "not under a headline".into();
                    return Some(());
                };
                let todo = self.prefs.todo();
                let typed = agenda::entries(&text, todo.as_ref(), e.format()).iter().find(|x| x.line == head).map(|x| agenda::typed_date(x, when)).unwrap_or_default();
                self.ask(&format!("{key} (2026-12-01, +3d, fri, 14:30; - removes): "), &typed, Then::Plan(key));
            }
            "agenda" => self.agenda(agenda::week_start(super::editor::now().day_number()), 0),
            "todo_filter" => self.ask("TODOs shown (open, done, all, dated, undated or a keyword; then tags +a-b): ", &self.todo_filter.clone(), Then::TodoFilter),
            "replace" if editing => self.ask("Replace: ", "", Then::ReplaceFrom),
            "spell_check" if editing => self.spell_check(),
            "refresh_links" if editing => self.refresh_links(),
            "add_tag" => self.ask("Tag: ", "", Then::AddTag),
            "no_export" => self.add_tag("noexport"),
            "project_search" => self.ask("Search the project: ", "", Then::ProjectSearch),
            "project_replace" => self.ask("Replace in the project: ", "", Then::ProjectReplaceFrom),
            "git_commit" => self.commit_form(),
            "delete_page" => if let Some(path) = self.current_path() {
                let name = self.project.name_of(&path);
                self.ask(&format!("Delete “{name}” (it goes to the trash)? (y/n) "), "", Then::DeletePage(path));
            },
            "trash" => self.trash_popup(),
            "empty_trash" => match self.project.trash_count() {
                Ok(0) => self.status = "the trash is empty".into(),
                Ok(n) => self.ask(&format!("Delete for good the {n} pages of the trash? (y/n) "), "", Then::EmptyTrash),
                Err(e) => self.status = e.to_string(),
            },
            "undo_replace" => self.undo_replace(),
            "git_pull" => self.git_op(super::git::Op::Pull),
            "git_push" => self.git_op(super::git::Op::Push),
            "git_history" => self.history(),
            "git_diff" => self.changed_files(),
            "git_merge" => self.ask("Branch to compare and merge (Tab completes; @{u}: the remote one): ", "", Then::CompareBranch),
            "git_merge_abort" => self.ask("Give up the merge in progress (the conflicts resolved are lost)? (y/n) ", "", Then::MergeAbort),
            "git_conflict_next" => self.open_next_conflict(),
            "git_stash_pop" => self.stash_pop(),
            "git_stash_drop" => self.ask_stash_drop(),
            "graph" => self.links_popup(),
            "random_page" => self.random_page(),
            "link_mentions" => self.link_all_mentions(),
            "convert_links" => self.ask(super::pages::CONVERT_QUESTION[self.prefs.link_style() as usize], "", Then::ConvertLinks),
            "kanban" => self.toggle_board(),
            "zen_mode" => self.zen = !self.zen,
            "panel_todos" => self.panel(Frame::Todos),
            "panel_tags" => self.panel(Frame::Tags),
            "panel_backlinks" => self.panel(Frame::Backlinks),
            "panel_broken" => self.panel(Frame::Broken),
            // The list of the pages: the editor left for it (saved)
            "panel_pages" => if self.back_to_list() { self.mode = Mode::Normal; },
            "rename_page" => self.ask_rename(),
            "create_project" => self.ask_project_folder(),
            "open_file" => { let dir = format!("{}/", self.project.path.trim_end_matches('/')); self.ask("File to open: ", &dir, Then::OpenFile) }
            "switch_project" => {
                let paths = self.projects.clone();
                let list: Vec<String> = paths.iter().enumerate().map(|(i, p)| format!("{} {}", i + 1, crate::project::files::page_name(p))).collect();
                self.ask(&format!("Project ({}): ", list.join(", ")), "", Then::Project(paths));
            }
            "open_settings" => self.open_settings(),
            "next_tab" | "prev_tab" => self.next_tab(id == "next_tab"),
            "close_tab" => self.close_tab(),
            "split_vertical" | "split_horizontal" => {
                let new = self.other.is_none();
                self.split(if id == "split_vertical" { ratatui::layout::Direction::Horizontal } else { ratatui::layout::Direction::Vertical });
                // The cursor goes on in the new window, where it was (a twin of the page)
                if new && self.other.is_some() { self.swap(); }
            }
            "close_split" => if self.other.is_some() && self.save() {
                self.swap();
                self.single();
            },
            "single_window" => if self.save_other() { self.single(); },
            "other_window" | "next_region" | "prev_region" => if self.other.is_some() { self.edit_previewed(); self.swap() } else { self.other_window() },
            _ if NOT_HERE.contains(&id) => self.status = "only in the window, not in the terminal yet".into(),
            _ => return None,
        }
        Some(())
    }

    /// The window of the shortcuts (F1): those of the profile in effect, the
    /// ones the terminal does not do marked.
    pub(super) fn show_shortcuts(&mut self) {
        let mut lines = vec!["Window".to_string()];
        let row = |id: &str, binds: Option<&Vec<String>>| -> Option<String> {
            let keys: Vec<String> = binds?.iter().filter(|b| !b.is_empty()).map(|b| keys::display(b)).collect();
            if keys.is_empty() { return None; }
            let mark = if NOT_HERE.contains(&id) { "  (window only)" } else { "" };
            Some(format!("  {:<28} {}{mark}", id.replace('_', " "), keys.join(", ")))
        };
        lines.extend(APP_ACTIONS.iter().filter_map(|a| row(a.id, self.kb.app.get(a.id))));
        lines.push(String::new());
        lines.push("Editor".into());
        lines.extend(EDITOR_ACTIONS.iter().filter_map(|a| row(a.id, self.kb.editor.get(a.id))));
        lines.push(String::new());
        lines.push("Terminal".into());
        for (keys, what) in [("Esc", "the pages / stop"), ("Enter", "edit the page / follow the link"),
                             ("Tab", "next link (pages)"), ("Mouse", "click a page or a place; drag the border")] {
            lines.push(format!("  {what:<28} {keys}"));
        }
        self.show_screen(super::screens::Screen::Shortcuts, Popup::text(format!("Shortcuts: {}", self.kb.active_profile), lines));
    }

    fn add_tag(&mut self, tag: &str) {
        let tag = tag.trim_start_matches(['#', ':']).trim_end_matches(':');
        if let Some(e) = &mut self.editor {
            match e.format().add_page_tag(&e.text(), tag) {
                Some(text) => e.set_text(&text),
                None => self.status = format!("already tagged {tag}"),
            }
            return;
        }
        let Some(page) = self.selected() else { return };
        let text = self.project.read(&page.path).unwrap_or_default();
        match orgamnesia_core::Format::of_page(&page.path).add_page_tag(&text, tag) {
            Some(text) => if let Err(e) = self.project.write(&page.path, text, self.prefs.tags()) { self.status = e.to_string(); },
            None => self.status = format!("already tagged {tag}"),
        }
    }

    /// The pages holding `query`, in place of the list; opening one searches it there.
    fn project_search(&mut self, query: &str) {
        let open = self.editor.as_ref().map(|e| (e.path.clone(), e.text())).into_iter().collect();
        let results = self.project.search(query, SearchOptions::default(), &open);
        self.status = format!("{} matches in {} pages", results.total, results.pages.len());
        if !self.close() { return; }
        self.hits = Some((query.to_string(), results.pages.into_iter().map(|p| (p.path, p.count)).collect()));
        self.filter.clear();
        self.list.select_first();
        self.moved();
    }

    fn project_replace(&mut self, from: &str, to: &str) {
        if !self.save() { return; }
        match self.project.replace_all(from, SearchOptions::default(), to, &ReplaceSkip::default(), self.prefs.tags()) {
            Ok(done) => self.status = format!("{} replaced in {} pages", done.replacements, done.pages),
            Err(e) => self.status = e.to_string(),
        }
        self.reload();
    }
}

/// A yes typed (y, yes, o, oui).
pub(super) fn yes(input: &str) -> bool {
    matches!(input.to_lowercase().as_str(), "y" | "o" | "yes" | "oui")
}

impl App {
    /// The text of the page `path`: as edited when it is open, else on disk.
    pub(super) fn page_text(&self, path: &str) -> String {
        match [&self.editor, &self.other].into_iter().flatten().find(|e| e.path == path) {
            Some(e) => e.text(),
            None => self.project.read(path).unwrap_or_default(),
        }
    }

    /// The page `path` changed by the edits `f` makes of its text: in its window
    /// when it is open (saved with it), else on disk.
    pub(super) fn change_page(&mut self, path: &str, f: impl FnOnce(&str) -> Option<Vec<agenda::Edit>>) {
        if let Some(e) = [&mut self.editor, &mut self.other].into_iter().flatten().find(|e| e.path == path) {
            if let Some(edits) = f(&e.text()) { e.edits(&edits); }
            return;
        }
        let text = match self.project.read(path) { Ok(t) => t, Err(e) => { self.status = e.to_string(); return } };
        let Some(edits) = f(&text) else { return };
        if let Err(e) = self.project.write(path, agenda::apply(&text, &edits), self.prefs.tags()) { self.status = e.to_string(); }
    }
}

mod clipboard;
pub use clipboard::*;
