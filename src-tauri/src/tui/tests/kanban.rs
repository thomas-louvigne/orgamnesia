//! The kanban board of a page: chosen, moved, added and renamed cards, by the keys and the mouse.

use super::*;

const PAGE: &str = "#+TITLE: Board\n#+VIEW: kanban\n\n* TODO [#A] Sow the tomatoes  :garden:\n- [x] seeds\n- [ ] soil\n* TODO Water\n* DONE Prune\n";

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
fn a_marked_page_opens_as_a_board() {
    let (dir, mut app) = open("kanban-keys");
    // A board has its states even when they are off in the settings
    app.prefs.todo_enabled = false;
    let shift = KeyModifiers::SHIFT;
    // Moved along the states, then among the cards
    press(&mut app, KeyCode::Down, KeyModifiers::NONE);
    assert_eq!(at(&app), (0, 1));
    press(&mut app, KeyCode::Up, shift);
    assert!(text(&app).contains("* TODO Water\n* TODO [#A] Sow"), "{}", text(&app));
    assert_eq!(at(&app), (0, 0));
    press(&mut app, KeyCode::Right, shift);
    assert!(text(&app).contains("* DOING Water\n"));
    assert_eq!(at(&app), (1, 0));
    press(&mut app, KeyCode::Char('u'), KeyModifiers::NONE);
    assert!(text(&app).contains("* TODO Water\n"));
    // Added, renamed: no card is in progress any more, so to the first column
    press(&mut app, KeyCode::Char('n'), KeyModifiers::NONE);
    answer(&mut app, "Weed");
    assert!(text(&app).contains("* TODO Weed\n"), "{}", text(&app));
    press(&mut app, KeyCode::Char('r'), KeyModifiers::NONE);
    answer(&mut app, " well");
    assert!(text(&app).contains("* TODO Weed well\n"));
    // Nothing is typed out of sight
    let before = text(&app);
    for c in "xyz".chars() { press(&mut app, KeyCode::Char(c), KeyModifiers::NONE); }
    app.paste("abc");
    app.run_action("kill_line");
    assert_eq!(text(&app), before);
    // Back to the text, at the card
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    let e = app.editor.as_ref().unwrap();
    assert!(e.board.is_none());
    assert_eq!(e.text().lines().nth(e.line()), Some("* TODO Weed well"));
    app.run_action("kanban");
    assert_eq!(at(&app), (0, 2));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_mark_and_the_columns_of_a_board() {
    let (dir, mut app) = open("kanban-mark");
    press(&mut app, KeyCode::Char('c'), KeyModifiers::NONE);
    assert!(text(&app).contains("#+VIEW: kanban headings\n"));
    press(&mut app, KeyCode::Char('k'), KeyModifiers::NONE);
    assert!(!text(&app).contains("#+VIEW"));
    assert!(app.editor.as_ref().unwrap().board.is_some());
    // A place of the page is shown in its text
    app.open(super::super::frames::Target::Page(crate::slash(dir.join("pages/Board.org")), 3));
    assert!(app.editor.as_ref().unwrap().board.is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_card_is_dragged_to_another_column() {
    let (dir, mut app) = open("kanban-mouse");
    app.zen = true;
    draw(&mut app);
    let mut mouse = |kind, x: u16, y: u16| { app.mouse(MouseEvent { kind, column: x, row: y, modifiers: KeyModifiers::NONE }); draw(&mut app); };
    // From the first column to the last of the four, 34 columns each
    mouse(MouseEventKind::Down(MouseButton::Left), 5, 2);
    mouse(MouseEventKind::Drag(MouseButton::Left), 60, 4);
    mouse(MouseEventKind::Drag(MouseButton::Left), 130, 10);
    mouse(MouseEventKind::Up(MouseButton::Left), 130, 10);
    assert!(text(&app).contains("* DONE Prune\n* DONE [#A] Sow"), "{}", text(&app));
    assert_eq!(at(&app), (3, 1));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_column_is_added_and_chosen() {
    let (dir, mut app) = open("kanban-column");
    press(&mut app, KeyCode::Char('N'), KeyModifiers::SHIFT);
    answer(&mut app, "review");
    assert!(text(&app).contains(" REVIEW | DONE\n"), "{}", text(&app));
    // A card goes there
    press(&mut app, KeyCode::Char('n'), KeyModifiers::NONE);
    answer(&mut app, "Read");
    assert!(text(&app).contains("* REVIEW Read\n"), "{}", text(&app));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_card_dragged_follows_the_mouse() {
    let (dir, mut app) = open("kanban-follow");
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(140, 30)).unwrap();
    t.draw(|f| app.draw(f)).unwrap();
    let (x, y) = { let b = app.editor.as_ref().unwrap().board.as_ref().unwrap(); let a = b.card_area(0); (a.x + 1, a.y) };
    let seen = |t: &ratatui::Terminal<ratatui::backend::TestBackend>, row: u16| (0..140).map(|c| t.backend().buffer()[(c, row)].symbol().to_string()).collect::<String>();
    app.board_press(x, y);
    app.board_drag(x + 30, y + 12);
    t.draw(|f| app.draw(f)).unwrap();
    assert!((y + 9..y + 15).any(|row| seen(&t, row).contains("Sow the tomatoes")));
    app.board_drop();
    t.draw(|f| app.draw(f)).unwrap();
    assert!(!(y + 9..y + 15).any(|row| seen(&t, row).contains("Sow the tomatoes")));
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
    assert!(text(&app).contains("#+TITLE: New\n") && text(&app).contains("* IDEA Task\n* WIP Task\n* OK Task\n"), "{}", text(&app));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn only_the_states_of_the_page_are_drawn() {
    let (dir, mut app) = app_on("kanban-shown", &[("Two", "#+VIEW: kanban\n#+TODO: TODO DOING | DONE\n\n* TODO One\n* DOING Two\n")]);
    app.prefs.autosave = false;
    app.edit(&crate::slash(dir.join("pages/Two.org")));
    app.zen = true;
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(140, 30)).unwrap();
    let mut screen = |app: &mut App| {
        t.draw(|f| app.draw(f)).unwrap();
        t.backend().buffer().content().iter().map(|c| c.symbol()).collect::<String>()
    };
    let seen = screen(&mut app);
    assert!(seen.contains("TODO (1)") && seen.contains("DOING (1)") && !seen.contains("DONE"), "{seen}");
    // The others while a card is dragged
    let a = app.editor.as_ref().unwrap().board.as_ref().unwrap().card_area(1);
    app.board_press(a.x, a.y);
    app.board_drag(a.x + 2, a.y + 12);
    assert!(screen(&mut app).contains("DONE (0)"));
    app.board_drop();
    // Or with the keys
    press(&mut app, KeyCode::Right, KeyModifiers::SHIFT);
    let seen = screen(&mut app);
    assert!(text(&app).contains("* DONE Two") && seen.contains("DONE (1)") && !seen.contains("DOING"), "{seen}");
    // One already among the states of the page: shown, the page left as it is
    let before = text(&app);
    app.add_column("doing");
    assert!(screen(&mut app).contains("DOING (0)") && text(&app) == before);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn checkboxes_are_shown_and_ticked() {
    let (dir, mut app) = open("kanban-boxes");
    app.zen = true;
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(140, 30)).unwrap();
    let mut screen = |app: &mut App| {
        t.draw(|f| app.draw(f)).unwrap();
        t.backend().buffer().content().iter().map(|c| c.symbol()).collect::<String>()
    };
    let seen = screen(&mut app);
    assert!(seen.contains("[x] seeds") && seen.contains("[ ] soil") && seen.contains("1/2"), "{seen}");
    // With the mouse, on the second one: the card isn't taken
    let a = app.editor.as_ref().unwrap().board.as_ref().unwrap().card_area(0);
    app.board_press(a.x + 1, a.y + 2);
    app.board_drag(a.x + 60, a.y + 3);
    app.board_drop();
    assert!(text(&app).contains("* TODO [#A] Sow the tomatoes  :garden:\n- [x] seeds\n- [X] soil\n"), "{}", text(&app));
    assert!(screen(&mut app).contains("[x] soil"));
    // By its number, and undone
    press(&mut app, KeyCode::Char('1'), KeyModifiers::NONE);
    assert!(text(&app).contains("- [ ] seeds\n- [X] soil\n"));
    press(&mut app, KeyCode::Char('9'), KeyModifiers::NONE);
    press(&mut app, KeyCode::Char('u'), KeyModifiers::NONE);
    assert!(text(&app).contains("- [x] seeds\n- [X] soil\n"));
    let _ = std::fs::remove_dir_all(dir);
}
