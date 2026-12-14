//! The screenshots of the docs (`docs/images/tui*.png`): screens of a demo project
//! drawn in a `TestBackend`, written as cells to `$SHOTS_DIR/<name>.json`, made
//! images by `scripts/tui-shots.py`. Ignored by the tests: only that script runs it.

use super::*;

const GARDEN: &str = "#+TITLE: Garden\n#+FILETAGS: :home:\n\n* TODO Sow the tomatoes\n  SCHEDULED: {today}\n  Start them indoors, see [[Seeds]] for the varieties.\n* DONE Prune the apple tree\n* Notes\n  The soil is *heavy clay*: compost in autumn, as [[Grandpa]] did.\n\n#+begin_quote\nTo plant a garden is to believe in tomorrow.\n#+end_quote\n\n| Bed | Plant   | Sown  |\n|-----+---------+-------|\n| A   | Tomato  | March |\n| B   | Lettuce | April |\n| C   | Beans   | May   |\n\n* Ideas\n  - A rain barrel by the shed\n  - /Companion planting/: basil next to the tomatoes\n";

/// A screen drawn: each cell as `[symbol, fg, bg, modifiers]`, a list per row.
fn shot(app: &mut App, name: &str, (w, h): (u16, u16)) {
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
    t.draw(|f| app.draw(f)).unwrap();
    let buf = t.backend().buffer();
    let rows: Vec<Vec<serde_json::Value>> = (0..h).map(|y| (0..w).map(|x| {
        let c = &buf[(x, y)];
        serde_json::json!([c.symbol(), format!("{:?}", c.fg), format!("{:?}", c.bg), c.modifier.bits()])
    }).collect()).collect();
    let dir = std::env::var("SHOTS_DIR").unwrap();
    std::fs::write(format!("{dir}/{name}.json"), serde_json::to_string(&rows).unwrap()).unwrap();
}

fn git(dir: &std::path::Path, args: &[&str], date: &str) {
    let ok = std::process::Command::new("git").args(args).current_dir(dir)
        .env("GIT_AUTHOR_NAME", "Camille").env("GIT_AUTHOR_EMAIL", "camille@example.org")
        .env("GIT_COMMITTER_NAME", "Camille").env("GIT_COMMITTER_EMAIL", "camille@example.org")
        .env("GIT_AUTHOR_DATE", date).env("GIT_COMMITTER_DATE", date)
        .status().unwrap().success();
    assert!(ok, "git {args:?}");
}

#[test]
#[ignore]
fn shots() {
    let now = super::super::editor::now();
    let stamp = |n: i64| orgamnesia_core::edit::Stamp { time: None, active: true, ..now.on(now.day_number() + n) };
    let garden = GARDEN.replace("{today}", &stamp(0).text());
    let (base, mut app) = app_on("shots", &[]);
    // The project shown as "demo"
    let dir = base.join("demo");
    std::fs::create_dir_all(dir.join("pages")).unwrap();
    std::fs::create_dir_all(dir.join("journals")).unwrap();
    let pages = [
        ("Seeds", "#+TITLE: Seeds\n\n* Tomatoes\n  Back to [[Garden]].\n* TODO Order the beans\n  DEADLINE: {d2}\n"),
        ("Reading list", "#+TITLE: Reading list\n#+FILETAGS: :novel:\n\n* TODO The Overstory\n  SCHEDULED: {d1}\n* DONE The Hidden Life of Trees\n  About the [[Garden]] too.\n"),
        ("Recipes", "#+TITLE: Recipes\n#+FILETAGS: :shopping:\n\n* Tomato soup\n  With the tomatoes of the [[Garden]].\n"),
    ];
    std::fs::write(dir.join("pages/Garden.org"), &garden).unwrap();
    for (name, text) in pages {
        std::fs::write(dir.join(format!("pages/{name}.org")), text.replace("{d1}", &stamp(1).text()).replace("{d2}", &stamp(3).text())).unwrap();
    }
    for n in [-9, -6, -2, -1] {
        let s = stamp(n);
        std::fs::write(dir.join(format!("journals/{}.org", s.date_field())), "* Morning\n  Watered the seedlings.\n").unwrap();
    }
    // A history for the page of the garden
    git(&dir, &["init", "-q", "-b", "main"], "2026-11-02T09:00:00");
    // no signing: the user's global config may sign with a key that asks its passphrase
    git(&dir, &["config", "commit.gpgsign", "false"], "2026-11-02T09:00:00");
    let garden_path = dir.join("pages/Garden.org");
    let versions = [("2026-11-02T09:12:00", "A page for the garden"), ("2026-11-14T18:40:00", "The beds and what they hold"), ("2026-11-29T08:05:00", "Ideas for the spring")];
    for (i, (date, msg)) in versions.iter().enumerate() {
        let lines: Vec<&str> = garden.lines().collect();
        let part = if i + 1 == versions.len() { garden.clone() } else { lines[..lines.len() * (i + 1) / versions.len()].join("\n") };
        std::fs::write(&garden_path, part).unwrap();
        git(&dir, &["add", "-A"], date);
        git(&dir, &["commit", "-q", "-m", msg], date);
    }
    // A change to commit, for the git line
    std::fs::write(dir.join("pages/Seeds.org"), pages[0].1.replace("{d2}", &stamp(3).text()) + "* Lettuce\n").unwrap();

    let prefs = app.prefs.clone();
    let project = Project::open(&crate::slash(&dir), prefs.tags(), prefs.formats(), &prefs.journal_folder, &prefs.templates_folder).unwrap();
    app = App::new(project, prefs, orgamnesia_core::keybindings::Keybindings::with_profiles(None, vec![]));
    app.tip = 0;
    let size = (122, 34);
    app.height = size.1;
    app.width = size.0;
    app.look_at_git();
    app.edit(&crate::slash(&garden_path));
    // The shell under the page (F12), the project's history in it
    app.prefs.terminal = true;
    app.prefs.terminal_shell = "sh".into();
    app.toggle_shell();
    let prompts = |app: &App, n: usize| {
        let start = std::time::Instant::now();
        while !app.shell.as_ref().is_some_and(|s| s.contents().matches('$').count() >= n) {
            assert!(start.elapsed().as_secs() < 10, "the shell does not answer");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    };
    // Drawn once, for the shell to have the size of its panel; typed after its prompt
    ratatui::Terminal::new(ratatui::backend::TestBackend::new(size.0, size.1)).unwrap().draw(|f| app.draw(f)).unwrap();
    prompts(&app, 1);
    for c in "git --no-pager log --oneline".chars() { press(&mut app, KeyCode::Char(c), KeyModifiers::NONE); }
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    prompts(&app, 2);
    shot(&mut app, "tui", size);
    app.toggle_shell();
    app.run_action("agenda");
    shot(&mut app, "tui-agenda", size);
    app.mode = Mode::Normal;
    app.run_action("git_history");
    shot(&mut app, "tui-git", size);
    let _ = std::fs::remove_dir_all(&base);
}
