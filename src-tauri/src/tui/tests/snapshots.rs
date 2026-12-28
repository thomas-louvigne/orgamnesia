//! What is drawn, whole: screens of a small project drawn in a `TestBackend`,
//! their text compared with `snapshots/<name>.txt`. A screen changed on purpose:
//! `UPDATE_SNAPSHOTS=1 cargo test -p orgamnesia --lib snapshot` writes them again.

use super::*;

const PAGES: &[(&str, &str)] = &[
    ("Garden", "#+TITLE: Garden\n\n* TODO Sow the tomatoes\n  See [[Seeds]] for the varieties.\n* DONE Prune the apple tree\n* Notes\n  The soil is *heavy clay*.\n\n| Bed | Plant  |\n|-----+--------|\n| A   | Tomato |\n"),
    ("Seeds", "#+TITLE: Seeds\n\n* Tomatoes\n  Back to [[Garden]].\n"),
];

/// The text of the screen drawn, a line per row, without the spaces at the end.
fn screen(app: &mut App) -> String {
    let (w, h) = (100, 24);
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
    t.draw(|f| app.draw(f)).unwrap();
    let buf = t.backend().buffer();
    (0..h).map(|y| (0..w).map(|x| buf[(x, y)].symbol()).collect::<String>().trim_end().to_string() + "\n").collect()
}

/// `app`'s screen is `snapshots/<name>.txt`; written when missing or asked.
fn check(app: &mut App, name: &str) {
    let got = screen(app);
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("src/tui/tests/snapshots/{name}.txt"));
    match std::fs::read_to_string(&path) {
        // git on Windows checks the files out with \r\n
        Ok(want) if std::env::var_os("UPDATE_SNAPSHOTS").is_none() => assert!(got == want.replace('\r', ""),
            "the screen `{name}` changed (UPDATE_SNAPSHOTS=1 if on purpose):\n--- want\n{want}--- got\n{got}"),
        _ => std::fs::write(&path, got).unwrap(),
    }
}

/// The app on `PAGES`, the page of the garden open.
fn garden(test: &str) -> (std::path::PathBuf, App) {
    let (base, app) = app_on(test, &[]);
    // In a folder of its own: the project's name drawn, not that of the test's folder
    let dir = base.join("demo");
    std::fs::create_dir_all(dir.join("pages")).unwrap();
    for (name, text) in PAGES { std::fs::write(dir.join(format!("pages/{name}.org")), text).unwrap(); }
    let prefs = app.prefs.clone();
    let project = Project::open(&crate::slash(&dir), prefs.tags(), prefs.formats(), &prefs.journal_folder, &prefs.templates_folder).unwrap();
    let mut app = App::new(project, prefs, orgamnesia_core::keybindings::Keybindings::with_profiles(None, vec![]));
    app.tip = 0;
    app.edit(&crate::slash(dir.join("pages/Garden.org")));
    (base, app)
}

#[test]
fn snapshot_of_a_page() {
    let (dir, mut app) = garden("snap-page");
    check(&mut app, "page");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn snapshot_of_the_quick_open() {
    let (dir, mut app) = garden("snap-quick");
    app.run_action("quick_open");
    for c in "se".chars() { press(&mut app, KeyCode::Char(c), KeyModifiers::NONE); }
    check(&mut app, "quick-open");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn snapshot_of_a_split() {
    let (dir, mut app) = garden("snap-split");
    app.run_action("split_vertical");
    check(&mut app, "split");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn snapshot_of_a_kanban_board() {
    let (dir, mut app) = garden("snap-kanban");
    let e = app.editor.as_mut().unwrap();
    let end = e.text().chars().count();
    e.put(0, end, "* TODO Things to do\n** Sow the tomatoes @alice\n  See [[Seeds]] for the varieties.\n** Water\n* DONE\n** Prune the apple tree\n");
    app.run_action("kanban");
    check(&mut app, "kanban");
    let _ = std::fs::remove_dir_all(dir);
}
