//! The kanban board of a page, to look at only: its cards chosen by the keys and the mouse, edited in the text.

use super::*;

const PAGE: &str = "#+TITLE: Board\n#+VIEW: kanban\n\n* TODO To do\n** [#A] Sow the tomatoes  :garden:\n- [x] seeds\n- [ ] soil\n** Water\n* DONE Done\n** Prune\n";

fn draw(app: &mut App) {
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(140, 30)).unwrap();
    t.draw(|f| app.draw(f)).unwrap();
}

fn text(app: &App) -> String { app.editor.as_ref().unwrap().text() }

fn at(app: &App) -> (usize, usize) { app.editor.as_ref().unwrap().board.as_ref().unwrap().at }

fn open(test: &str) -> (std::path::PathBuf, App) {
    let (dir, mut app) = app_on(test, &[("Board", PAGE)]);
    app.prefs.autosave = false;
    app.edit(&crate::slash(dir.join("pages/Board.org")));
    (dir, app)
}

#[test]
fn a_board_is_only_looked_at() {
    let (dir, mut app) = open("kanban-keys");
    // A board has its states even when they are off in the settings
    app.prefs.todo_enabled = false;
    draw(&mut app);
    press(&mut app, KeyCode::Down, KeyModifiers::NONE);
    assert_eq!(at(&app), (0, 1));
    press(&mut app, KeyCode::Right, KeyModifiers::NONE);
    assert_eq!(at(&app), (1, 0));
    // Nothing changes the page: it is edited in its text
    let before = text(&app);
    press(&mut app, KeyCode::Left, KeyModifiers::SHIFT);
    for c in "nNr1kucxyz".chars() { press(&mut app, KeyCode::Char(c), KeyModifiers::NONE); }
    app.paste("abc");
    app.run_action("kill_line");
    app.run_action("todo_next");
    let card = app.editor.as_ref().unwrap().board.as_ref().unwrap().card_area(0);
    for kind in [MouseEventKind::Down(MouseButton::Left), MouseEventKind::Drag(MouseButton::Left), MouseEventKind::Up(MouseButton::Left)] {
        app.mouse(MouseEvent { kind, column: card.x + 1, row: card.y + 1, modifiers: KeyModifiers::NONE });
    }
    assert_eq!(text(&app), before);
    assert!(app.status.contains("edits the card in the text"), "{}", app.status);
    // A click chooses; Enter: the text, at the card
    assert_eq!(at(&app), (0, 0));
    press(&mut app, KeyCode::Down, KeyModifiers::NONE);
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    let e = app.editor.as_ref().unwrap();
    assert!(e.board.is_none());
    assert_eq!(e.text().lines().nth(e.line()), Some("** Water"));
    app.run_action("kanban");
    assert_eq!(at(&app), (0, 1));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_place_of_the_page_is_shown_in_its_text() {
    let (dir, mut app) = open("kanban-place");
    app.open(super::super::frames::Target::Page(crate::slash(dir.join("pages/Board.org")), 3));
    assert!(app.editor.as_ref().unwrap().board.is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn from_the_text_to_the_board_with_the_mouse() {
    let (dir, mut app) = open("kanban-switch");
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(140, 30)).unwrap();
    let shown = |app: &App| app.editor.as_ref().unwrap().board.is_some();
    let mut click = |app: &mut App, button, x: u16, y: u16| {
        app.mouse(MouseEvent { kind: MouseEventKind::Down(button), column: x, row: y, modifiers: KeyModifiers::NONE });
        t.draw(|f| app.draw(f)).unwrap();
        t.backend().buffer().content().iter().map(|c| c.symbol()).collect::<String>()
    };
    draw(&mut app);
    // The button of the top border
    let a = app.page_area;
    let screen = click(&mut app, MouseButton::Left, a.x + a.width - 5, a.y);
    assert!(!shown(&app) && screen.contains("[Kanban view]"), "{screen}");
    let screen = click(&mut app, MouseButton::Left, a.x + a.width - 5, a.y);
    assert!(shown(&app) && screen.contains("[Text view]"), "{screen}");
    // A right click on the page in the list
    let l = app.list_area;
    let screen = click(&mut app, MouseButton::Right, l.x + 3, l.y + 1);
    assert!(screen.contains("Kanban view"), "{screen}");
    let p = app.popup_area;
    click(&mut app, MouseButton::Left, p.x + 3, p.y + 2);
    assert!(!shown(&app));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_kanban_template_opens_its_board() {
    let (dir, mut app) = app_on("kanban-template", &[("New", "")]);
    app.prefs.autosave = false;
    app.prefs.todo_keywords = "IDEA WIP | OK".into();
    app.edit(&crate::slash(dir.join("pages/New.org")));
    let made = orgamnesia_core::templates::defaults("en", orgamnesia_core::Format::Org);
    app.apply_template(made.iter().find(|(n, _)| *n == "Kanban").unwrap().1, "Kanban");
    assert!(app.editor.as_ref().unwrap().board.is_some());
    assert!(text(&app).contains("#+TITLE: New\n") && text(&app).contains("* IDEA\n** Task\n* WIP\n* OK\n"), "{}", text(&app));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_columns_of_the_page_are_drawn() {
    let (dir, mut app) = app_on("kanban-shown", &[("Two", "#+VIEW: kanban\n#+TODO: TODO DOING | DONE\n\n* TODO Things\n** One\n* DOING\n** Two\n")]);
    app.prefs.autosave = false;
    app.edit(&crate::slash(dir.join("pages/Two.org")));
    app.zen = true;
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(140, 30)).unwrap();
    t.draw(|f| app.draw(f)).unwrap();
    let seen: String = t.backend().buffer().content().iter().map(|c| c.symbol()).collect();
    assert!(seen.contains("TODO Things (1)") && seen.contains("DOING (1)") && !seen.contains("DONE"), "{seen}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_card_shows_its_boxes_its_date_and_its_emphasis() {
    let page = "#+VIEW: kanban\n\n* TODO\n** Sow *now* @alice\nDEADLINE: <2027-01-15 Fri>\n- [x] seeds\n- [ ] /soil/\n";
    let (dir, mut app) = app_on("kanban-card", &[("Board", page)]);
    app.prefs.autosave = false;
    app.edit(&crate::slash(dir.join("pages/Board.org")));
    app.zen = true;
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(140, 30)).unwrap();
    t.draw(|f| app.draw(f)).unwrap();
    let cells = t.backend().buffer().content();
    let seen: String = cells.iter().map(|c| c.symbol()).collect();
    // Its people among its details, not in its title
    assert!(seen.contains("Sow now ☑ 1/2") && seen.contains("[x] seeds") && seen.contains("[ ] soil") && seen.contains("! 2027-01-15 @alice"), "{seen}");
    // Bold and italic as in the text, their marks out of sight
    let find = |word: &str| {
        let chars: Vec<String> = word.chars().map(String::from).collect();
        cells.windows(chars.len()).position(|w| w.iter().map(|c| c.symbol()).eq(chars.iter().map(String::as_str))).expect(word)
    };
    let (sow, soil) = (find("Sow now"), find("soil"));
    use ratatui::style::Modifier;
    // A title is bold all through
    assert!(cells[sow + 4].modifier.contains(Modifier::BOLD) && cells[sow].modifier.contains(Modifier::BOLD));
    assert!(cells[soil].modifier.contains(Modifier::ITALIC));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn people_are_completed_in_the_text() {
    let (dir, mut app) = app_on("people", &[("Board", "#+VIEW: kanban\n* TODO Things\n** One @alice\n"), ("Note", "* TODO Two ")]);
    app.prefs.autosave = false;
    app.edit(&crate::slash(dir.join("pages/Note.org")));
    app.run_action("end_of_buffer");
    for c in "@al".chars() { press(&mut app, KeyCode::Char(c), KeyModifiers::NONE); }
    assert_eq!(app.suggest().map(|s| s.items.clone()), Some(vec!["alice".to_string()]));
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(text(&app), "* TODO Two @alice");
    let _ = std::fs::remove_dir_all(dir);
}
