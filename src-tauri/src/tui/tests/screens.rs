//! The special screens in tabs: shown in the place of the page, left and found
//! again with the keys of the tabs, closed with their tab, in zen mode too.

use super::*;
use orgamnesia_core::special::Special;

#[test]
fn screens_are_tabs_beside_the_pages() {
    let (dir, mut app) = app_on("screens", &[("A", "* A\n")]);
    let a = crate::slash(dir.join("pages/A.org"));
    app.edit(&a);
    app.run_action("agenda");
    assert_eq!(app.screen_shown(), Some(Special::Agenda));
    assert_eq!(app.tabs, vec![a.clone(), Special::Agenda.path()]);
    // Drawn in the whole place of the page, zen mode or not
    for zen in [false, true] {
        app.zen = zen;
        let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(140, 40)).unwrap();
        term.draw(|f| app.draw(f)).unwrap();
        assert_eq!(app.popup_area, app.page_area);
    }
    app.zen = false;
    // Ctrl+Tab: back to the page; again: the agenda made again
    press(&mut app, KeyCode::Tab, KeyModifiers::CONTROL);
    assert_eq!(app.screen_shown(), None);
    assert_eq!(app.tab_here(), Some(a.clone()));
    press(&mut app, KeyCode::Tab, KeyModifiers::CONTROL);
    assert_eq!(app.screen_shown(), Some(Special::Agenda));
    // A key of its own does not close it; Esc closes it, its tab too
    press(&mut app, KeyCode::Char('x'), KeyModifiers::NONE);
    assert_eq!(app.screen_shown(), Some(Special::Agenda));
    press(&mut app, KeyCode::Esc, KeyModifiers::NONE);
    assert_eq!(app.screen_shown(), None);
    assert_eq!(app.tabs, vec![a.clone()]);
    assert_eq!(app.tab_here(), Some(a));
    // The shortcuts too, closed with the key closing a tab
    app.show_shortcuts();
    assert_eq!(app.screen_shown(), Some(Special::Shortcuts));
    press(&mut app, KeyCode::Char('w'), KeyModifiers::CONTROL);
    assert_eq!(app.screen_shown(), None);
    assert_eq!(app.tabs.len(), 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn trash_tag_links_and_preview_are_tabs() {
    let (dir, mut app) = app_on("screens-more", &[("A", "* A :x:\n[[B]]\n"), ("B", "* B\n")]);
    let a = crate::slash(dir.join("pages/A.org"));
    app.edit(&a);
    app.links_popup();
    assert_eq!(app.screen_shown(), Some(Special::Links));
    assert!(app.popup().unwrap().lines.iter().any(|l| l.contains("→ B")));
    app.tag_panel("x");
    app.trash_popup();
    assert_eq!(app.tabs, vec![a.clone(), Special::Links.path(), Special::Tag.path(), Special::Trash.path()]);
    // Each one made again when its tab is chosen, as it was
    app.go_tab(&Special::Tag.path());
    assert_eq!(app.popup().unwrap().title, "Tag x");
    app.go_tab(&Special::Links.path());
    assert!(app.popup().unwrap().title.starts_with("Links: A"));
    // The preview of the link under the cursor
    app.go_tab(&a);
    let e = app.editor.as_mut().unwrap();
    e.cursor = e.text().find("[[B").unwrap() + 3;
    app.preview_at_cursor();
    assert_eq!(app.screen_shown(), Some(Special::Preview));
    assert_eq!(app.popup().unwrap().lines.first().map(String::as_str), Some("* B"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn open_file_opens_a_page_or_a_file_alone() {
    let (dir, mut app) = app_on("open-file", &[("A", "* A\n")]);
    std::fs::create_dir_all(dir.join("ailleurs")).unwrap();
    std::fs::write(dir.join("ailleurs/B.org"), "* B\n").unwrap();
    // A page of the project: its tab, the project kept
    app.run_action("open_file");
    answer(&mut app, "pages/A.org");
    assert!(app.editor.as_ref().is_some_and(|e| e.path.ends_with("pages/A.org")));
    assert!(app.project.single_file().is_none());
    // Another file: edited alone
    app.run_action("open_file");
    answer(&mut app, "ailleurs/B.org");
    assert!(app.project.single_file().is_some_and(|f| f.ends_with("ailleurs/B.org")));
    assert!(app.editor.as_ref().is_some_and(|e| e.path.ends_with("ailleurs/B.org")));
    assert_eq!(app.tabs.len(), 1);
    let _ = std::fs::remove_dir_all(dir);
}

/// The arrows walk the agenda: its lines (the days too, even a week with nothing
/// planned); ←/→ (without Shift) the weeks.
#[test]
fn the_arrows_walk_the_agenda() {
    let today = super::editor::now();
    let plan = format!("* TODO Lire\nSCHEDULED: {}\n", orgamnesia_core::edit::Stamp { time: None, active: true, ..today.on(today.day_number()) }.text());
    let (dir, mut app) = app_on("agenda-arrows", &[("Plan", &plan)]);
    app.height = 30;
    app.run_action("agenda");
    let selected = |app: &App| app.popup().unwrap().selected;
    let week = |app: &App| app.popup().unwrap().agenda.as_ref().unwrap().0;
    let first = selected(&app);
    press(&mut app, KeyCode::Down, KeyModifiers::NONE);
    assert_eq!(selected(&app), first + 1);
    press(&mut app, KeyCode::Up, KeyModifiers::NONE);
    press(&mut app, KeyCode::Up, KeyModifiers::NONE);
    assert_eq!(selected(&app), first - 1);
    let from = week(&app);
    press(&mut app, KeyCode::Right, KeyModifiers::NONE);
    assert_eq!(week(&app), from + 7);
    // A week with nothing planned: still walked
    press(&mut app, KeyCode::Down, KeyModifiers::NONE);
    assert_eq!(selected(&app), 1);
    press(&mut app, KeyCode::Left, KeyModifiers::NONE);
    assert_eq!(week(&app), from);
    // Enter on an entry: its page, at its line, the agenda closed
    while app.popup().unwrap().targets[selected(&app)] == crate::tui::frames::Target::None { press(&mut app, KeyCode::Down, KeyModifiers::NONE); }
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert!(app.popup().is_none() && app.editor.as_ref().unwrap().path.ends_with("Plan.org"));
    assert!(!app.screens.contains_key(&Special::Agenda) && !app.tabs.iter().any(|t| t == &Special::Agenda.path()), "{:?}", app.tabs);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_tab_shown_again_has_its_cursor_where_it_was() {
    let (dir, mut app) = app_on("tab-place", &[("A", "un\ndeux\ntrois"), ("B", "autre")]);
    let page = |n: &str| crate::slash(dir.join("pages").join(format!("{n}.org")));
    app.edit(&page("A"));
    app.editor.as_mut().unwrap().goto(6);
    app.edit(&page("B"));
    app.editor.as_mut().unwrap().goto(2);
    app.next_tab(true);
    let at = |app: &App| app.editor.as_ref().map(|e| (e.path.clone(), e.cursor)).unwrap();
    assert_eq!(at(&app), (page("A"), 6));
    app.next_tab(true);
    assert_eq!(at(&app), (page("B"), 2));
    // Closed, then opened again: from its start
    app.close_tab();
    app.edit(&page("B"));
    assert_eq!(at(&app), (page("B"), 0));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn frames_are_closed_and_added_back_with_the_mouse() {
    use orgamnesia_core::Frame;
    use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
    let (dir, mut app) = app_on("side", &[("A", "* A\n")]);
    let conf = dir.join("conf");
    std::fs::create_dir_all(&conf).unwrap();
    std::fs::write(conf.join("settings.yaml"), "keybinding_profile: emacs\nautosave: false\n").unwrap();
    app.config_dir = Some(conf.clone());
    let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(140, 40)).unwrap();
    let mut draw = |app: &mut App| { term.draw(|f| app.draw(f)).unwrap(); };
    let click = |app: &mut App, button, column, row| app.mouse(MouseEvent { kind: MouseEventKind::Down(button), column, row, modifiers: KeyModifiers::NONE });
    let area = |app: &App, frame| app.frame_areas.iter().find(|(f, _)| *f == frame).map(|(_, a)| *a);
    let saved = || std::fs::read_to_string(conf.join("settings.yaml")).unwrap();
    draw(&mut app);
    // The × of the tags: closed, saved with the rest of the settings kept
    let a = area(&app, Frame::Tags).unwrap();
    click(&mut app, MouseButton::Left, a.right() - 2, a.y);
    draw(&mut app);
    assert_eq!(area(&app, Frame::Tags), None);
    let text = saved();
    assert!(text.contains("show_tags: false") && text.contains("keybinding_profile: emacs") && text.contains("autosave: false"), "{text}");
    // A right click on git: the tags added below it, in the other column
    let g = area(&app, Frame::Git).unwrap();
    click(&mut app, MouseButton::Right, g.x + 2, g.y + 1);
    let add = app.popup().unwrap().targets.iter().position(|t| *t == crate::tui::frames::Target::AddFrame(Frame::Tags, Frame::Git)).unwrap();
    if let Mode::Popup(p) = &mut app.mode { p.selected = add; }
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    draw(&mut app);
    let t = area(&app, Frame::Tags).unwrap();
    assert_eq!((t.x, t.y), (g.x, g.bottom()));
    assert!(saved().contains("show_tags: true"));
    // A settings file with a mistake is not written over
    std::fs::write(conf.join("settings.yaml"), "show_tags: [\n").unwrap();
    app.close_frame(Frame::Tags);
    assert_eq!(saved(), "show_tags: [\n");
    assert!(app.status.contains("mistake"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_match_of_the_project_search_opens_in_the_middle() {
    let text: String = (0..100).map(|n| format!("ligne {n}\n")).collect();
    let (dir, mut app) = app_on("search-middle", &[("Alpha", &text)]);
    let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(140, 40)).unwrap();
    term.draw(|f| app.draw(f)).unwrap();
    app.run_action("project_search");
    answer(&mut app, "ligne 60");
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    term.draw(|f| app.draw(f)).unwrap();
    let e = app.editor.as_ref().unwrap();
    assert_eq!(e.row(), 60);
    assert_eq!(e.row() - e.top, (app.page_area.height as usize - 2) / 2);
    let _ = std::fs::remove_dir_all(dir);
}
