//! Git branches: one compared, merged in with a conflict, resolved in the page.

use super::*;

#[test]
fn compare_merge_and_resolve_a_conflict() {
    let (dir, mut app) = app_on("merge", &[("A", "* A\nbase\n")]);
    let git = |args: &[&str]| assert!(std::process::Command::new("git").arg("-C").arg(&dir).args(["-c", "core.autocrlf=false"]).args(args).output().unwrap().status.success(), "{args:?}");
    git(&["init", "-q", "-b", "main"]);
    git(&["config", "user.name", "t"]);
    // no signing: the user's global config may sign with a key that asks its passphrase
    git(&["config", "commit.gpgsign", "false"]);
    git(&["config", "user.email", "t@example.com"]);
    git(&["add", "-A"]);
    git(&["commit", "-qm", "first"]);
    git(&["switch", "-qc", "notes"]);
    std::fs::write(dir.join("pages/A.org"), "* A\ntheirs\n").unwrap();
    git(&["commit", "-qam", "notes"]);
    git(&["switch", "-q", "main"]);
    std::fs::write(dir.join("pages/A.org"), "* A\nmine\n").unwrap();
    git(&["commit", "-qam", "main"]);

    // Compared: A differs; its diff side by side
    app.command("git_merge");
    answer(&mut app, "notes");
    assert_eq!(app.popup().unwrap().lines.len(), 1);
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    press(&mut app, KeyCode::Char('s'), KeyModifiers::NONE);
    assert!(app.popup().is_some_and(|p| p.diff && p.side));
    press(&mut app, KeyCode::Esc, KeyModifiers::NONE);

    // Merged: stops on the conflict, the page opened on it; theirs kept
    press(&mut app, KeyCode::Char('m'), KeyModifiers::NONE);
    assert!(app.status.contains("conflict"), "{}", app.status);
    assert!(app.editor.as_ref().unwrap().text().contains("<<<<<<<"));
    app.run_action("conflict_theirs");
    assert_eq!(app.editor.as_ref().unwrap().text(), "* A\ntheirs\n");

    // Given up: as before the merge
    app.command("git_merge_abort");
    answer(&mut app, "y");
    assert_eq!(std::fs::read_to_string(dir.join("pages/A.org")).unwrap(), "* A\nmine\n");
    std::fs::remove_dir_all(&dir).unwrap();
}
