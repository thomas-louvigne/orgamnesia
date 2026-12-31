//! What the app context does: the project, the tabs and the panels it opens,
//! reads and changes, for every component.

use super::*;

impl AppCtx {
    pub fn new() -> Self {
        let prefs = RwSignal::new(Prefs::default());
        let files = RwSignal::new(vec![]);
        Self {
            prefs,
            lang: Memo::new(move |_| prefs.with(|p| Lang::from_code(&p.lang))),
            keybindings: RwSignal::new(Keybindings::defaults()),
            spell_words: RwSignal::new(0),
            project: ProjectState {
                vault_path: RwSignal::new(None),
                projects: RwSignal::new(vec![]),
                files,
                folders: RwSignal::new(vec![]),
                resolver: Memo::new(move |_| {
                    let (loose, default) = prefs.with(|p| (p.case_insensitive_links, p.page_format()));
                    orgamnesia_core::pages::Resolver::new(files.get(), loose, default)
                }),
                tags: RwSignal::new(vec![]),
                people: RwSignal::new(vec![]),
                tag_query: RwSignal::new(String::new()),
                git: RwSignal::new(None),
                git_busy: RwSignal::new(None),
                git_sync_paused: RwSignal::new(false),
                bloom_busy: RwSignal::new(false),
                bloom_built: RwSignal::new(None),
                links_version: RwSignal::new(0),
                single_file: RwSignal::new(None),
                preference: RwSignal::new(false),
                aside: StoredValue::new(None),
            },
            work: Workspace {
                tabs: RwSignal::new(vec![]),
                active_tab: RwSignal::new(None),
                split: RwSignal::new(None),
                other_path: RwSignal::new(None),
                focus_second: RwSignal::new(false),
                capture: RwSignal::new(None),
                recent: StoredValue::new(vec![]),
                goto: RwSignal::new(None),
                kill_ring: RwSignal::new(String::new()),
                history_back: RwSignal::new(vec![]),
                history_forward: RwSignal::new(vec![]),
                history_arriving: RwSignal::new(None),
            },
            ui: Ui {
                show_projects: RwSignal::new(false),
                themes_version: RwSignal::new(0),
                theme_tried: RwSignal::new(None),
                system_light: RwSignal::new(crate::theme::system_is_light()),
                git_passphrase: RwSignal::new(None),
                git_passphrase_sent: RwSignal::new(false),
                show_new_page: RwSignal::new(false),
                new_page_name: RwSignal::new(String::new()),
                show_welcome: RwSignal::new(false),
                show_quick_open: RwSignal::new(false),
                terminal: RwSignal::new(false),
                zen: RwSignal::new(false),
                git_history: RwSignal::new(None),
                diff_split: RwSignal::new(false),
                show_git_remote: RwSignal::new(false),
                show_git_branch: RwSignal::new(false),
                update: RwSignal::new(None),
                new_version: RwSignal::new(None),
                rename_request: RwSignal::new(0),
                rename_new: RwSignal::new(None),
                video: RwSignal::new(None),
                diff: RwSignal::new(None),
                diff_file: RwSignal::new(None),
                tag_add: RwSignal::new(false),
                disk_conflicts: RwSignal::new(vec![]),
                git_whole: RwSignal::new(None),
                git_conflict_next: StoredValue::new(0),
                search: ProjectSearch {
                    open: RwSignal::new(None),
                    query: RwSignal::new(String::new()),
                    replacement: RwSignal::new(String::new()),
                    options: RwSignal::new(SearchOptions::default()),
                    results: RwSignal::new(SearchResults::default()),
                    skip: RwSignal::new(ReplaceSkip::default()),
                    can_undo: RwSignal::new(false),
                },
                confirm: RwSignal::new(None),
                prompt: RwSignal::new(None),
                status: RwSignal::new(None),
                status_undo: RwSignal::new(None),
                status_error: RwSignal::new(None),
                settings_pending: RwSignal::new(false),
                commit_draft: StoredValue::new(None),
                key_toast: RwSignal::new(None),
                drag: RwSignal::new(None),
                dropped: RwSignal::new(None),
                s3_asked: RwSignal::new(false),
            },
        }
    }

    /// One setting, tracked (re-runs effects when the settings change).
    pub fn pref<T>(&self, f: impl FnOnce(&Prefs) -> T) -> T {
        self.prefs.with(f)
    }

    pub fn pref_untracked<T>(&self, f: impl FnOnce(&Prefs) -> T) -> T {
        self.prefs.with_untracked(f)
    }

    /// The settings in effect, with the open project as the project setting.
    pub fn prefs_untracked(&self) -> Prefs {
        Prefs {
            vault: self.project.vault_path.get_untracked().unwrap_or_default(),
            ..self.prefs.get_untracked()
        }
    }

    /// Tell the views derived from the pages' links (backlinks, tags…) to refresh.
    pub fn bump_links(&self) {
        self.project.links_version.update(|v| *v += 1);
    }

    /// The page `path` was written with `content`: its aliases and ids, which links
    /// may name, are taken in, and the views derived from the links refresh.
    pub fn page_written(&self, path: &str, content: &str) {
        let format = orgamnesia_core::Format::of_page(path);
        let (aliases, ids) = (orgamnesia_core::aliases::aliases(content, format), orgamnesia_core::links::ids(content, format));
        let stale = self.project.files.with_untracked(|fs| fs.iter().any(|f| f.path == path && (f.aliases != aliases || f.ids != ids)));
        if stale {
            self.project.files.update(|fs| for f in fs.iter_mut().filter(|f| f.path == path) {
                (f.aliases, f.ids) = (aliases.clone(), ids.clone());
            });
        }
        self.bump_links();
    }

    /// The page called `name`, per the setting ignoring case and accents: `Note.md`
    /// that file, `Note` the page of that name (of the default format when there
    /// are two, see `orgamnesia_core::pages`).
    pub fn find_page(&self, name: &str) -> Option<FileEntry> {
        self.project.resolver.with_untracked(|r| r.resolve(name).cloned())
    }

    /// `f` given what writes the links of the page `from` (see `links::Writer`):
    /// in org-mode's style with the setting `org_compatible`; the pages and
    /// headlines its links lead to then get their `:ID:`.
    pub fn with_link_writer<T>(&self, from: &str, f: impl FnOnce(&orgamnesia_core::links::Writer) -> T) -> T {
        let (style, includes, todo) = self.pref_untracked(|p| (p.link_style(), p.include_style(), p.todo()));
        let vault = self.project.vault_path.get_untracked().unwrap_or_default();
        let (out, anchors) = self.project.resolver.with_untracked(|r| {
            let pages_root = r.pages_root(&vault);
            let writer = orgamnesia_core::links::Writer::new(style, from, r, &pages_root, todo.as_ref()).including(includes);
            (f(&writer), writer.anchors())
        });
        let mut by_page: Vec<(String, Vec<_>)> = Vec::new();
        for a in anchors {
            match by_page.iter_mut().find(|(p, _)| *p == a.path) {
                Some((_, list)) => list.push(a),
                None => by_page.push((a.path.clone(), vec![a])),
            }
        }
        for (path, list) in by_page {
            let todo = todo.clone();
            crate::actions::change_page(*self, path, move |text| {
                let mut edits: Vec<_> = list.iter().filter_map(|a| orgamnesia_core::links::write_id(text, a, todo.as_ref())).flatten().collect();
                edits.sort_by_key(|e| e.a);
                (!edits.is_empty()).then_some(edits)
            }, || {});
        }
        out
    }

    /// The names links give the pages, to complete them: their name, with its
    /// extension for the one its name alone doesn't lead to (`Note.md` next to
    /// `Note.org`), and their aliases.
    pub fn link_names(&self) -> Vec<String> {
        self.project.resolver.with_untracked(|r| r.link_names())
    }

    /// Warn when the page `file` has a twin, a page of the same name in the other
    /// format: `[[Name]]` leads to only one of them.
    pub fn warn_twin(&self, file: &FileEntry) {
        let twin = self.project.resolver.with_untracked(|r| r.has_twin(file));
        if twin { self.notify_t("twin_warning", &file.name); }
    }

    /// Show the pages and headlines tagged `tag` in the tags frame.
    pub fn show_tag(&self, tag: String) {
        self.project.tag_query.set(tag);
    }

    /// How `#tags` and `:tags:` are read, from the settings (tracked: re-runs effects
    /// when they change).
    pub fn tags(&self) -> orgamnesia_core::TagSyntax {
        self.pref(|p| p.tags())
    }

    pub fn tags_untracked(&self) -> orgamnesia_core::TagSyntax {
        self.pref_untracked(|p| p.tags())
    }

    /// Split the editor in two panes showing the current page (Emacs `C-x 2` / `C-x 3`).
    /// Splitting again only changes the direction.
    pub fn split_window(&self, kind: SplitKind) {
        let work = self.work;
        if work.split.get_untracked().is_none() {
            let Some(tab) = work.active_tab_any() else {
                self.notify_t("split_needs_page", "");
                return;
            };
            work.other_path.set(Some(tab.path));
            work.focus_second.set(false);
        }
        work.split.set(Some(kind));
    }

    /// Ask the user to confirm; `on_yes` runs only if they accept.
    pub fn ask_confirm(&self, message: String, on_yes: impl Fn() + Send + Sync + 'static) {
        self.ui.confirm.set(Some(ConfirmReq { message, on_yes: Callback::new(move |_| on_yes()), danger: None, yes: None, info: false, choice: None, cancel: false }));
    }

    /// The same, the action done by the button `button` (label key).
    pub fn ask_confirm_as(&self, message: String, button: &'static str, on_yes: impl Fn() + Send + Sync + 'static) {
        self.ask_confirm(message, on_yes);
        self.ui.confirm.update(|r| if let Some(r) = r { r.yes = Some(button) });
    }

    /// Ask a value (`value` typed already, `choices` offered); `on_ok` gets it, trimmed, when not empty.
    pub fn ask_text(&self, label: String, value: String, choices: Vec<String>, on_ok: impl Fn(String) + Send + Sync + 'static) {
        self.ui.prompt.set(Some(PromptReq { label, value, choices, on_ok: Callback::new(on_ok) }));
    }

    /// Show a message in a dialog the user closes with OK.
    pub fn alert(&self, message: String) {
        self.ui.confirm.set(Some(ConfirmReq { message, on_yes: Callback::new(|_| ()), danger: None, yes: None, info: true, choice: None, cancel: false }));
    }

    /// Ask the user to confirm a destructive action, done by the button `button` (label key).
    pub fn ask_confirm_danger(&self, message: String, button: &'static str, on_yes: impl Fn() + Send + Sync + 'static) {
        self.ui.confirm.set(Some(ConfirmReq { message, on_yes: Callback::new(move |_| on_yes()), danger: Some(button), yes: None, info: false, choice: None, cancel: false }));
    }

    /// Ask the user to choose between two actions: the buttons `no` (`on_no`) and
    /// `yes` (`on_yes`), by their label keys. Closing the dialog does neither.
    pub fn ask_choice(
        &self, message: String,
        no: &'static str, on_no: impl Fn() + Send + Sync + 'static,
        yes: &'static str, on_yes: impl Fn() + Send + Sync + 'static,
    ) {
        self.ui.confirm.set(Some(ConfirmReq {
            message, on_yes: Callback::new(move |_| on_yes()), danger: None, yes: None, info: false,
            choice: Some((no, Callback::new(move |_| on_no()), yes)), cancel: false,
        }));
    }

    /// The same, with a Cancel button beside them: work is at stake.
    pub fn ask_choice_or_cancel(
        &self, message: String,
        no: &'static str, on_no: impl Fn() + Send + Sync + 'static,
        yes: &'static str, on_yes: impl Fn() + Send + Sync + 'static,
    ) {
        self.ask_choice(message, no, on_no, yes, on_yes);
        self.ui.confirm.update(|r| if let Some(r) = r { r.cancel = true });
    }

    /// The shortcut of the action `id` in the active profile, shown ("Ctrl+W"), if it has one.
    pub fn shortcut(&self, id: &str) -> Option<String> {
        self.keybindings.with(|kb| crate::keybindings::first_shortcut(kb, id))
    }

    /// The text `label_key`, followed by the shortcut of the action `id` if it has
    /// one: "Close tab (Ctrl+W)", for a tooltip.
    pub fn with_shortcut(&self, label_key: &'static str, id: &str) -> String {
        let label = t(label_key, self.lang.get());
        match self.shortcut(id) {
            Some(k) => format!("{label} ({k})"),
            None => label.to_string(),
        }
    }

    /// Show a message in the status bar.
    pub fn notify(&self, msg: impl Into<String>) {
        self.ui.status.set(Some(msg.into()));
    }

    /// Show a failure in the status bar, told apart from the other messages.
    pub fn notify_error(&self, msg: impl Into<String>) {
        let msg = msg.into();
        self.ui.status_error.set(Some(msg.clone()));
        self.notify(msg);
    }

    /// Show a message in the status bar with an "Undo" button running `undo`.
    pub fn notify_undo(&self, msg: impl Into<String>, undo: impl Fn() + Send + Sync + 'static) {
        let msg = msg.into();
        self.ui.status_undo.set(Some((msg.clone(), Callback::new(move |_| undo()))));
        self.notify(msg);
    }

    /// Show the text of `key`, followed by `detail` (a page name…).
    pub fn notify_t(&self, key: &'static str, detail: &str) {
        let label = t(key, self.lang.get_untracked());
        self.notify(if detail.is_empty() { label.to_string() } else { format!("{label} {detail}") });
    }

    /// Show the failure `key`, with the error message.
    pub fn error(&self, key: &'static str, err: &str) {
        self.notify_error(format!("{} : {err}", t(key, self.lang.get_untracked())));
    }

    /// Show the keys of a chord in progress ("⌨ Ctrl+X …") in the status bar.
    pub fn set_chord_status(&self, keys: &str) {
        self.notify(format!("{CHORD_MARK}{keys} …"));
    }

    /// Whether the first keys of a shortcut (`C-c`…) wait for the next one.
    pub fn chord_pending(&self) -> bool {
        self.ui.status.with_untracked(|s| s.as_deref().is_some_and(|s| s.starts_with(CHORD_MARK)))
    }

    /// Remove the chord-in-progress message, if that is what the status bar shows.
    pub fn clear_chord_status(&self) {
        if self.chord_pending() {
            self.ui.status.set(None);
        }
    }
}

impl Default for AppCtx {
    fn default() -> Self { Self::new() }
}
