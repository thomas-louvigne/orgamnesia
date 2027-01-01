//! Pages changed on disk, the journal, mentions, the trash, replacements, git versions, the agenda.

use super::*;

    #[test]
    fn a_page_renamed_with_an_extension_is_converted() {
        let dir = std::env::temp_dir().join(format!("orgamnesia-tui-format-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("pages")).unwrap();
        std::fs::write(dir.join("pages/Note.org"), "* Un\ndu *gras*\n").unwrap();
        let prefs = settings::Settings::default().prefs();
        let project = Project::open(&crate::slash(&dir), prefs.tags(), prefs.formats(), &prefs.journal_folder, &prefs.templates_folder).unwrap();
        let mut app = App::new(project, prefs, Keybindings::with_profiles(None, vec![]));
        let old = app.project.files()[0].path.clone();
        app.edit(&old);
        app.rename(&old, "Note.md");
        assert_eq!(app.status, "converted to Note.md");
        // The page open follows, in its new format; saved, it is the only one
        let e = app.editor.as_ref().unwrap();
        assert_eq!((e.format(), e.text().as_str()), (orgamnesia_core::Format::Markdown, "# Un\ndu **gras**\n"));
        press(&mut app, KeyCode::Char('x'), KeyModifiers::NONE);
        assert!(app.save());
        assert!(!std::path::Path::new(&old).exists());
        assert_eq!(app.project.files().len(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_page_changed_on_disk_while_edited() {
        let dir = std::env::temp_dir().join(format!("orgamnesia-tui-disk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("pages")).unwrap();
        std::fs::write(dir.join("pages/Page.org"), "* Page\n").unwrap();
        let prefs = settings::Settings::default().prefs();
        let project = Project::open(&crate::slash(&dir), prefs.tags(), prefs.formats(), &prefs.journal_folder, &prefs.templates_folder).unwrap();
        let mut app = App::new(project, prefs, Keybindings::with_profiles(None, vec![]));
        let page = crate::slash(dir.join("pages/Page.org"));
        app.edit(&page);
        let text = |app: &App| app.editor.as_ref().unwrap().text();
        let answer = |app: &mut App, c: char| {
            assert!(matches!(&app.mode, Mode::Prompt(p) if p.asks_disk_conflict()));
            press(app, KeyCode::Char(c), KeyModifiers::NONE);
            press(app, KeyCode::Enter, KeyModifiers::NONE);
        };

        // No unsaved change: read again
        std::fs::write(&page, "* Page\ntheirs\n").unwrap();
        app.disk_changes(false);
        assert_eq!(text(&app), "* Page\ntheirs\n");

        // Unsaved changes: saving is refused and which text to keep asked; theirs taken
        press(&mut app, KeyCode::Char('!'), KeyModifiers::NONE);
        std::fs::write(&page, "* Page\ntheirs, longer\n").unwrap();
        press(&mut app, KeyCode::Char('s'), KeyModifiers::CONTROL);
        assert_eq!(std::fs::read_to_string(&page).unwrap(), "* Page\ntheirs, longer\n");
        answer(&mut app, 'n');
        assert_eq!(text(&app), "* Page\ntheirs, longer\n");
        assert!(!app.editor.as_ref().unwrap().dirty);

        // Seen while waiting: mine kept
        press(&mut app, KeyCode::Char('!'), KeyModifiers::NONE);
        std::fs::write(&page, "* Page\ntheirs, even longer\n").unwrap();
        app.disk_changes(false);
        answer(&mut app, 'y');
        assert_eq!(std::fs::read_to_string(&page).unwrap(), "*! Page\ntheirs, longer\n");

        // A folder made elsewhere shows in the list
        std::fs::create_dir_all(dir.join("pages/Jeux")).unwrap();
        std::fs::write(dir.join("pages/Jeux/Dragon.org"), "* Dragon\n").unwrap();
        app.disk_changes(false);
        assert!(app.folders.contains(&"Jeux".to_string()));
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn from_day_to_day_in_the_journal() {
        let (dir, mut app) = app_on("journal-days", &[("2026-11-20", "* a\n"), ("2026-11-22", "* b\n"), ("Note", "* n\n")]);
        app.prefs.journal = true;
        app.edit(&crate::slash(dir.join("pages/2026-11-22.org")));
        app.run_action("journal_previous");
        assert!(app.editor.as_ref().unwrap().path.ends_with("2026-11-20.org"));
        app.run_action("journal_previous");
        assert_eq!(app.status, "no earlier day in the journal");
        app.run_action("journal_next");
        assert!(app.editor.as_ref().unwrap().path.ends_with("2026-11-22.org"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn unlinked_mentions_made_links() {
        let (dir, mut app) = app_on("mentions", &[("Dragon", "#+ALIAS: Wyrm\n* Dragon\n"), ("Conte", "Un dragon et un wyrm.\n")]);
        app.edit(&crate::slash(dir.join("pages/Dragon.org")));
        // Their own frame; without it in a column, below the backlinks of F8
        let (title, items) = app.frame_items(orgamnesia_core::Frame::Mentions);
        assert_eq!((title.as_str(), items.len()), ("Unlinked mentions (2), l: link", 2));
        assert!(app.frame_items(orgamnesia_core::Frame::Backlinks).1.is_empty());
        app.right_column = false;
        press(&mut app, KeyCode::F(8), KeyModifiers::NONE);
        assert_eq!(app.popup().unwrap().lines, ["Unlinked mentions (2), l: link", "  Conte: Un dragon et un wyrm.", "  Conte: Un dragon et un wyrm."]);
        press(&mut app, KeyCode::Char('l'), KeyModifiers::NONE);
        let conte = crate::slash(dir.join("pages/Conte.org"));
        assert_eq!(std::fs::read_to_string(&conte).unwrap(), "Un [[Dragon][dragon]] et un wyrm.\n");
        // The list follows: the link is a backlink, the alias still to link
        assert_eq!(app.popup().unwrap().lines, ["Conte", "Unlinked mentions (1), l: link", "  Conte: Un [[Dragon][dragon]] et un wyrm."]);
        press(&mut app, KeyCode::Char('l'), KeyModifiers::NONE);
        assert_eq!(std::fs::read_to_string(&conte).unwrap(), "Un [[Dragon][dragon]] et un [[Wyrm][wyrm]].\n");
        // All at once, from the commands
        std::fs::write(&conte, "Un dragon et un wyrm.\n").unwrap();
        app.project.refresh(app.prefs.tags()).unwrap();
        app.mode = Mode::Normal;
        app.edit(&crate::slash(dir.join("pages/Dragon.org")));
        app.run_action("link_mentions");
        assert_eq!(std::fs::read_to_string(&conte).unwrap(), "Un [[Dragon][dragon]] et un [[Wyrm][wyrm]].\n");
        assert_eq!(app.status, "2 mentions made links");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn links_in_org_mode_style() {
        let (dir, mut app) = app_on("org-compatible", &[("Dragon", "* Dragon\n"), ("Conte", "[[Dragon]] et [[Dragon::*Ailes][ailes]]\nwyrm\n")]);
        let conte = crate::slash(dir.join("pages/Conte.org"));
        app.prefs.org_compatible = true;
        app.run_action("convert_links");
        answer(&mut app, "y");
        assert!(app.status.contains("1 pages; Orgzly reads pages only from"), "{}", app.status);
        let dragon = crate::slash(dir.join("pages/Dragon.org"));
        let id = |app: &App, path: &str| app.project.files().into_iter().find(|f| f.path == path).unwrap().ids[0].id.clone();
        let page = id(&app, &dragon);
        // No headline `Ailes` in the page: by its file
        let org = format!("[[id:{page}][Dragon]] et [[file:Dragon.org::*Ailes][ailes]]\nwyrm\n");
        assert_eq!(std::fs::read_to_string(&conte).unwrap(), org);
        assert_eq!(std::fs::read_to_string(&dragon).unwrap(), format!(":PROPERTIES:\n:ID:       {page}\n:END:\n* Dragon\n"));
        assert_eq!(app.project.backlinks(&dragon, false), ["Conte"]);
        // `[` on a selection: a link to its page, which gets its id
        std::fs::write(dir.join("pages/wyrm.org"), "* wyrm\n").unwrap();
        app.project.refresh(app.prefs.tags()).unwrap();
        app.edit(&conte);
        let e = app.editor.as_mut().unwrap();
        e.cursor = org.chars().count() - 1;
        e.mark = Some(e.cursor - 4);
        press(&mut app, KeyCode::Char('['), KeyModifiers::NONE);
        app.write_anchors();
        let wyrm = id(&app, &crate::slash(dir.join("pages/wyrm.org")));
        assert!(app.editor.as_ref().unwrap().text().ends_with(&format!("[[id:{wyrm}][wyrm]]\n")));
        // Followed to the page
        app.follow(&format!("id:{page}"));
        assert_eq!(app.current_path(), Some(dragon.clone()));
        app.follow("id:absent");
        assert_eq!(app.status, "id:absent: no page has this :ID:");
        // And back
        app.prefs.org_compatible = false;
        app.run_action("convert_links");
        answer(&mut app, "y");
        assert_eq!(std::fs::read_to_string(&conte).unwrap(), "[[Dragon]] et [[Dragon::*Ailes][ailes]]\n[[wyrm]]\n");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_include_typed_in_the_form_of_the_settings() {
        let (dir, mut app) = app_on("includes", &[("Dragon", "* Ailes\n"), ("Conte", "")]);
        let conte = crate::slash(dir.join("pages/Conte.org"));
        for (format, written) in [("org", "#+INCLUDE: \"Dragon.org\""), ("obsidian", "![[Dragon]]")] {
            app.prefs.include_format = format.into();
            std::fs::write(&conte, "").unwrap();
            app.project.refresh(app.prefs.tags()).unwrap();
            app.edit(&conte);
            for c in "![[dra".chars() { press(&mut app, KeyCode::Char(c), KeyModifiers::NONE); }
            press(&mut app, KeyCode::Tab, KeyModifiers::NONE);
            assert_eq!(app.editor.as_ref().unwrap().text().trim_end(), written);
            app.save();
            app.editor = None;
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_page_deleted_then_brought_back_from_the_trash() {
        let (dir, mut app) = app_on("trash", &[("Note", "* Note\n"), ("Autre", "* Autre\n")]);
        let note = crate::slash(dir.join("pages/Note.org"));
        app.edit(&note);
        app.command("delete_page");
        answer(&mut app, "y");
        assert!(!Path::new(&note).exists() && app.editor.is_none());
        app.command("trash");
        let Some(popup) = app.popup() else { panic!("no trash") };
        assert_eq!(popup.lines, ["  Note"]);
        press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
        assert!(Path::new(&note).exists(), "{}", app.status);
        app.command("trash");
        assert!(app.popup().unwrap().lines.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_name_of_a_new_page_edited_with_the_shortcuts() {
        let (dir, mut app) = app_on("prompt-keys", &[("Note", "* Note\n")]);
        app.kb = Keybindings::with_profiles(Some("emacs"), vec![]);
        app.new_untitled();
        let name = app.prompt().unwrap().input();
        let ctrl = |app: &mut App, c| { press(app, KeyCode::Char(c), KeyModifiers::CONTROL); };
        ctrl(&mut app, 'a');
        press(&mut app, KeyCode::Char('X'), KeyModifiers::SHIFT);
        assert_eq!(app.prompt().unwrap().input(), format!("X{name}"));
        // The mark set at the end, the line to its start killed
        ctrl(&mut app, 'e');
        ctrl(&mut app, ' ');
        ctrl(&mut app, 'a');
        ctrl(&mut app, 'w');
        assert_eq!(app.prompt().unwrap().input(), "");
        answer(&mut app, "Nom");
        assert!(dir.join("pages/Nom.org").exists(), "{}", app.status);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn delete_in_the_list_asks_first() {
        let (dir, mut app) = app_on("delete-key", &[("Note", "* Note\n")]);
        let note = crate::slash(dir.join("pages/Note.org"));
        app.list.select(app.rows().iter().position(|r| matches!(r, orgamnesia_core::tree::Row::Page { .. })));
        press(&mut app, KeyCode::Delete, KeyModifiers::NONE);
        answer(&mut app, "n");
        assert!(Path::new(&note).exists());
        press(&mut app, KeyCode::Delete, KeyModifiers::NONE);
        answer(&mut app, "y");
        assert!(!Path::new(&note).exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_replacement_in_the_project_undone() {
        let (dir, mut app) = app_on("undo-replace", &[("A", "* A\nchat\n"), ("B", "* B\nchat chat\n")]);
        app.command("undo_replace");
        assert_eq!(app.status, "no replacement to undo");
        app.command("project_replace");
        for typed in ["chat", "chien", "y"] { answer(&mut app, typed); }
        assert_eq!(std::fs::read_to_string(dir.join("pages/B.org")).unwrap(), "* B\nchien chien\n");
        app.command("undo_replace");
        assert_eq!(app.status, "2 pages put back");
        assert_eq!(std::fs::read_to_string(dir.join("pages/B.org")).unwrap(), "* B\nchat chat\n");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_link_to_a_headline_reaches_it() {
        let (dir, mut app) = app_on("place", &[("A", "* A\n[[B::*Deux]] [[*Fin]]\n** Fin\n"), ("B", "* B\nun\n* Deux\ndeux\n")]);
        app.follow("B::*Deux");
        let e = app.editor.as_ref().unwrap();
        assert!(e.path.ends_with("B.org"));
        assert_eq!(e.cursor, "* B\nun\n".chars().count());
        app.edit(&crate::slash(dir.join("pages/A.org")));
        app.follow("*Fin");
        let e = app.editor.as_ref().unwrap();
        assert!(e.path.ends_with("A.org") && e.cursor == "* A\n[[B::*Deux]] [[*Fin]]\n".chars().count());
        app.follow("*Nulle part");
        assert!(app.status.contains("not found"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn lines_changed_since_the_last_commit_are_marked_and_their_diff_shown() {
        let (dir, mut app) = app_on("git-lines", &[("A", "* A\nun\n* B\ndeux\n"), ("B", "* B\n")]);
        let git = |args: &[&str]| assert!(std::process::Command::new("git").arg("-C").arg(&dir).args(["-c", "core.autocrlf=false"]).args(args).output().unwrap().status.success(), "{args:?}");
        git(&["init", "-q"]);
        git(&["config", "user.name", "t"]);
        // no signing: the user's global config may sign with a key that asks its passphrase
        git(&["config", "commit.gpgsign", "false"]);
        git(&["config", "user.email", "t@example.com"]);
        git(&["add", "-A"]);
        git(&["commit", "-qm", "first"]);
        let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(140, 40)).unwrap();
        let mut drawn = |app: &mut App| { term.draw(|f| app.draw(f)).unwrap(); term.backend().to_string() };
        app.edit(&format!("{}/pages/A.org", app.project.path));
        let mut numbers = |app: &mut App, on: bool| {
            (app.prefs.show_line_numbers, app.prefs.git_changed_lines) = (true, on);
            app.editor.as_mut().unwrap().prefs.numbers = true;
            drawn(app)
        };
        assert!(!numbers(&mut app, true).contains('▎'));
        // Marked as typed, not saved yet
        app.editor.as_mut().unwrap().set_text("* A\nun\n* B\nDEUX\n");
        assert!(numbers(&mut app, true).contains("4▎DEUX"));
        assert!(!numbers(&mut app, false).contains('▎'));
        // That block put back as in the commit, undone; none on a line not changed
        app.editor.as_mut().unwrap().goto_line(3);
        app.run_action("git_revert_block");
        assert_eq!(app.editor.as_ref().unwrap().text(), "* A\nun\n* B\ndeux\n");
        app.run_action("undo");
        app.editor.as_mut().unwrap().goto_line(0);
        app.run_action("git_revert_block");
        assert_eq!(app.editor.as_ref().unwrap().text(), "* A\nun\n* B\nDEUX\n");
        // Under a fold: on its headline
        app.editor.as_mut().unwrap().folds = vec![(10, 15)];
        assert!(numbers(&mut app, true).contains("3▎* B …"));

        // The right click on the page in the list: its diff, once saved; none for B
        assert!(app.save());
        let (x, y) = (app.list_area.x + 2, app.list_area.y + 1);
        let targets = |app: &mut App, y| {
            app.mode = Mode::Normal;
            assert!(app.page_menu(x, y));
            app.popup().unwrap().targets.clone()
        };
        assert_eq!(targets(&mut app, y + 1).len(), 2);
        let change = targets(&mut app, y).pop().unwrap();
        app.open(change);
        assert!(app.popup().unwrap().diff && app.popup().unwrap().lines.contains(&"+DEUX".to_string()));
        app.mode = Mode::Normal;
        // Committed: no mark left
        git(&["commit", "-qam", "second"]);
        app.look_at_git();
        assert!(!numbers(&mut app, true).contains('▎'));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn commit_some_files_and_put_an_old_version_back() {
        let (dir, mut app) = app_on("git", &[("A", "* A\n"), ("B", "* B\n")]);
        let git = |args: &[&str]| assert!(std::process::Command::new("git").arg("-C").arg(&dir).args(["-c", "core.autocrlf=false"]).args(args).output().unwrap().status.success(), "{args:?}");
        git(&["init", "-q"]);
        git(&["config", "user.name", "t"]);
        // no signing: the user's global config may sign with a key that asks its passphrase
        git(&["config", "commit.gpgsign", "false"]);
        git(&["config", "user.email", "t@example.com"]);
        git(&["add", "-A"]);
        git(&["commit", "-qm", "first"]);
        std::fs::write(dir.join("pages/A.org"), "* A\nplus\n").unwrap();
        std::fs::write(dir.join("pages/B.org"), "* B\nplus\n").unwrap();

        let written = |app: &App| { let Mode::Commit(f) = &app.mode else { panic!("no commit screen: {}", app.status) }; f.written() };
        // The files changed, the diff of the first one side by side, then back to the list
        app.command("git_diff");
        assert_eq!(app.popup().unwrap().lines.len(), 2);
        press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
        assert!(app.popup().is_some_and(|p| p.diff && p.side && p.lines.iter().any(|l| l == "+plus")));
        press(&mut app, KeyCode::Esc, KeyModifiers::NONE);
        assert_eq!(app.screen_shown(), Some(orgamnesia_core::special::Special::Changes));
        press(&mut app, KeyCode::Esc, KeyModifiers::NONE);
        // `e` edits the page at its first change, from the list or from the changes
        for from_diff in [false, true] {
            app.command("git_diff");
            if from_diff { press(&mut app, KeyCode::Enter, KeyModifiers::NONE); }
            press(&mut app, KeyCode::Char('e'), KeyModifiers::NONE);
            assert!(matches!(app.mode, Mode::Normal));
            let e = app.editor.as_ref().unwrap();
            assert!(e.path.ends_with("pages/A.org"), "{}", e.path);
            assert_eq!(e.line(), 1);
        }
        // Both ticked; B (below A, below the message) unticked, its changes shown
        app.command("git_commit");
        assert_eq!(written(&app).1, 2);
        press(&mut app, KeyCode::Down, KeyModifiers::NONE);
        press(&mut app, KeyCode::Down, KeyModifiers::NONE);
        press(&mut app, KeyCode::Char(' '), KeyModifiers::NONE);
        assert_eq!(written(&app).1, 1);
        let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(140, 40)).unwrap();
        term.draw(|f| app.draw(f)).unwrap();
        let screen: String = term.backend().buffer().content().iter().map(|c| c.symbol()).collect();
        assert!(screen.contains("Files: 1 of 2") && screen.contains("B.org") && screen.contains("+plus"), "{screen}");
        // A committed alone, under the message typed
        press(&mut app, KeyCode::Tab, KeyModifiers::NONE);
        for _ in 0..80 { press(&mut app, KeyCode::Backspace, KeyModifiers::NONE); }
        for c in "only A".chars() { press(&mut app, KeyCode::Char(c), KeyModifiers::NONE); }
        // Escape closes the screen, not the message nor the ticks: both are back
        press(&mut app, KeyCode::Esc, KeyModifiers::NONE);
        assert!(!matches!(app.mode, Mode::Commit(_)));
        app.command("git_commit");
        assert_eq!(written(&app), ("only A".to_string(), 1));
        press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
        assert!(app.commit_work());
        press(&mut app, KeyCode::Esc, KeyModifiers::NONE);
        let changes = crate::git::changes(&crate::slash(&dir)).unwrap();
        assert_eq!(changes.len(), 1, "{changes:?}");
        assert!(changes[0].path.ends_with("B.org"));

        // The history of another page closed: that page edited
        let b = crate::slash(dir.join("pages/B.org"));
        app.edit(&crate::slash(dir.join("pages/A.org")));
        app.history_of(b.clone());
        press(&mut app, KeyCode::Esc, KeyModifiers::NONE);
        assert_eq!((app.tab_here(), app.screen_shown()), (Some(b), None));
        // `e` in the history: the page where the commit's first change is now
        let a = crate::slash(dir.join("pages/A.org"));
        app.edit(&a);
        for from_diff in [false, true] {
            app.command("git_history");
            if from_diff { press(&mut app, KeyCode::Enter, KeyModifiers::NONE); }
            press(&mut app, KeyCode::Char('e'), KeyModifiers::NONE);
            let e = app.editor.as_ref().unwrap();
            assert_eq!((&e.path, e.line()), (&a, 1));
        }
        // The first version of A put back in the editor, undo taking it back
        app.command("git_history");
        assert_eq!(app.popup().unwrap().lines.len(), 2);
        press(&mut app, KeyCode::Down, KeyModifiers::NONE);
        press(&mut app, KeyCode::Char('r'), KeyModifiers::NONE);
        assert_eq!(app.editor.as_ref().unwrap().text(), "* A\n");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn no_sync_during_a_merge_nor_with_git_off() {
        let (dir, mut app) = app_on("git-sync", &[("A", "* A\n")]);
        let git = |args: &[&str]| assert!(std::process::Command::new("git").arg("-C").arg(&dir).args(["-c", "core.autocrlf=false"]).args(args).output().unwrap().status.success(), "{args:?}");
        git(&["init", "-q"]);
        git(&["config", "user.name", "t"]);
        // no signing: the user's global config may sign with a key that asks its passphrase
        git(&["config", "commit.gpgsign", "false"]);
        git(&["config", "user.email", "t@example.com"]);
        git(&["add", "-A"]);
        git(&["commit", "-qm", "first"]);
        std::fs::write(dir.join("pages/A.org"), "* A\nplus\n").unwrap();
        let changed = || crate::git::changes(&crate::slash(&dir)).unwrap().len();
        // A merge in progress: nothing committed
        std::fs::write(dir.join(".git/MERGE_HEAD"), "0000000000000000000000000000000000000000\n").unwrap();
        app.sync();
        assert_eq!(changed(), 1);
        std::fs::remove_file(dir.join(".git/MERGE_HEAD")).unwrap();
        // The extension off: nothing either
        app.prefs.git_ext = false;
        app.sync();
        assert_eq!(changed(), 1);
        app.prefs.git_ext = true;
        app.sync();
        assert_eq!(changed(), 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn plans_and_works_from_the_agenda() {
        let dir = std::env::temp_dir().join(format!("orgamnesia-tui-agenda-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("pages")).unwrap();
        std::fs::write(dir.join("pages/Plan.org"), "#+TODO: TODO | DONE\n* TODO Écrire\ntexte").unwrap();
        std::fs::write(dir.join("pages/Notes.md"), "## TODO Lire\n").unwrap();
        let prefs = settings::Settings::default().prefs();
        let project = Project::open(&crate::slash(&dir), prefs.tags(), prefs.formats(), &prefs.journal_folder, &prefs.templates_folder).unwrap();
        let mut app = App::new(project, prefs, Keybindings::with_profiles(None, vec![]));
        app.height = 10;
        let now = super::editor::now();
        let day = |n: i64| orgamnesia_core::edit::Stamp { time: None, active: true, ..now.on(now.day_number() + n) }.text();

        // Scheduled from the text of the headline: `.` is today
        let plan = dir.join("pages/Plan.org").to_string_lossy().replace('\\', "/");
        app.edit(&plan);
        press(&mut app, KeyCode::Down, KeyModifiers::NONE);
        press(&mut app, KeyCode::Down, KeyModifiers::NONE);
        app.run_action("schedule");
        press(&mut app, KeyCode::Char('.'), KeyModifiers::NONE);
        press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
        assert_eq!(app.editor.as_ref().unwrap().text(), format!("#+TODO: TODO | DONE\n* TODO Écrire\nSCHEDULED: {}\ntexte", day(0)));

        // The agenda shows it today; `t` marks it done (in the page open), S-→ moves it a day
        app.run_action("agenda");
        let shown = app.popup().unwrap().lines.join("\n");
        assert!(shown.contains("Scheduled:\tTODO Écrire"), "{shown}");
        press(&mut app, KeyCode::Char('t'), KeyModifiers::NONE);
        assert!(app.editor.as_ref().unwrap().text().starts_with("#+TODO: TODO | DONE\n* DONE Écrire\nCLOSED: ["), "{} / {}", app.status, app.editor.as_ref().unwrap().text());
        press(&mut app, KeyCode::Right, KeyModifiers::SHIFT);
        assert!(app.editor.as_ref().unwrap().text().contains(&format!("SCHEDULED: {}", day(1))));

        // A Markdown page not open: its deadline set from the agenda, on disk
        app.agenda(orgamnesia_core::agenda::week_start(now.day_number()), 0);
        assert!(app.popup().unwrap().agenda.is_some());
        let notes = dir.join("pages/Notes.md").to_string_lossy().replace('\\', "/");
        app.change_page(&notes, |t| orgamnesia_core::agenda::plan_typed(t, 0, orgamnesia_core::Format::Markdown, "DEADLINE:", "+2d", now.day_number()).unwrap().map(|e| vec![e]));
        assert_eq!(std::fs::read_to_string(&notes).unwrap(), format!("## TODO Lire\nDEADLINE: {}\n", day(2)));

        // The TODO frame: those with no date only
        app.todo_filter = "undated".into();
        assert!(app.frame_items(orgamnesia_core::Frame::Todos).1.is_empty());
        app.todo_filter = "dated".into();
        assert_eq!(app.frame_items(orgamnesia_core::Frame::Todos).1.len(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_page_alone_then_its_project() {
        let dir = std::env::temp_dir().join(format!("orgamnesia-tui-alone-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("loose")).unwrap();
        for f in ["note.org", "autre.md"] { std::fs::write(dir.join("loose").join(f), "* x\n").unwrap(); }
        let file = crate::slash(dir.join("loose/note.org"));
        let prefs = settings::Settings::default().prefs();
        let project = Project::open_file(&file, prefs.tags(), prefs.formats(), &prefs.journal_folder, &prefs.templates_folder).unwrap();
        let mut app = App::new(project, prefs, Keybindings::with_profiles(None, vec![]));
        app.open_start_file(&file);
        answer(&mut app, "n");
        assert_eq!(app.project.files().len(), 1, "the page alone");
        assert!(app.editor.is_some());
        // The project made, the other page moved there too
        app.command("create_project");
        assert!(matches!(app.mode, Mode::Prompt(_)));
        app.mode = Mode::Normal;
        app.ask_move_pages(crate::slash(dir.join("projet")));
        answer(&mut app, "y");
        assert!(app.project.single_file().is_none());
        assert_eq!(app.project.files().len(), 2);
        assert!(app.editor.as_ref().is_some_and(|e| e.path.ends_with("projet/pages/note.org")));
        std::fs::remove_dir_all(&dir).unwrap();
    }
