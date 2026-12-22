//! Git branches: one compared, merged in with a conflict, resolved in the page;
//! a pull stopped on conflicts, resolved without leaving the terminal.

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

#[test]
fn a_pull_stopped_on_conflicts_is_resolved_here() {
    let (dir, mut app) = app_on("pull-conflicts", &[("A", "* A\nbase\n"), ("B", "* B\n")]);
    let git_in = |d: &std::path::Path, args: &[&str]| assert!(std::process::Command::new("git").arg("-C").arg(d).args(["-c", "core.autocrlf=false"]).args(args).output().unwrap().status.success(), "{args:?}");
    let git = |args: &[&str]| git_in(&dir, args);
    let server = dir.join("server.git");
    git(&["init", "-q", "-b", "main"]);
    git(&["init", "-q", "--bare", "-b", "main", server.to_str().unwrap()]);
    std::fs::write(dir.join(".git/info/exclude"), "server.git\nother\n").unwrap();
    // no signing: the user's global config may sign with a key that asks its passphrase
    for (k, v) in [("user.name", "t"), ("user.email", "t@example.com"), ("commit.gpgsign", "false"), ("remote.origin.url", server.to_str().unwrap()), ("remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*")] {
        git(&["config", k, v]);
    }
    git(&["add", "pages"]);
    git(&["commit", "-qm", "first"]);
    git(&["push", "-q", "-u", "origin", "main"]);
    // Elsewhere: A changed, B deleted, pushed
    git(&["clone", "-q", server.to_str().unwrap(), "other"]);
    let other = dir.join("other");
    for (k, v) in [("user.name", "o"), ("user.email", "o@example.com"), ("commit.gpgsign", "false")] { git_in(&other, &["config", k, v]); }
    std::fs::write(other.join("pages/A.org"), "* A\ntheirs\n").unwrap();
    std::fs::remove_file(other.join("pages/B.org")).unwrap();
    git_in(&other, &["commit", "-qam", "theirs"]);
    git_in(&other, &["push", "-q"]);
    // Here: both changed
    std::fs::write(dir.join("pages/A.org"), "* A\nmine\n").unwrap();
    std::fs::write(dir.join("pages/B.org"), "* B\nmine\n").unwrap();
    git(&["commit", "-qam", "mine"]);

    // The pull stops: A opened on its conflict, mine kept
    app.command("git_pull");
    assert!(app.status.contains("pull stopped"), "{}", app.status);
    assert!(app.editor.as_ref().unwrap().text().contains("<<<<<<<"));
    app.run_action("conflict_ours");
    // Next: B, deleted on their side, asks which side to keep; mine kept
    app.command("git_conflict_next");
    assert!(app.prompt().unwrap().label.contains("keep mine (m)"), "{}", app.status);
    answer(&mut app, "m");
    let g = crate::git::status(&crate::slash(&dir)).unwrap();
    assert_eq!((g.conflicts, g.merging), (0, true));
    assert_eq!(std::fs::read_to_string(dir.join("pages/A.org")).unwrap(), "* A\nmine\n");
    assert_eq!(std::fs::read_to_string(dir.join("pages/B.org")).unwrap(), "* B\nmine\n");
    assert!(crate::git::commit(&crate::slash(&dir), "merged", None).is_ok());

    // Changes left in the stash: put back
    std::fs::write(dir.join("pages/A.org"), "* A\naside\n").unwrap();
    git(&["stash", "-q"]);
    app.look_at_git();
    app.command("git_stash_pop");
    assert_eq!(std::fs::read_to_string(dir.join("pages/A.org")).unwrap(), "* A\naside\n");
    assert_eq!(app.git.as_ref().unwrap().stashes, 0);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A commit signed with a protected key never waits for ssh to ask: the
/// passphrase is asked on the commit's screen, hidden, and the commit not made without it.
#[cfg(unix)]
#[test]
fn the_passphrase_of_a_signed_commit_is_asked_in_the_app() {
    let _alone = PASSPHRASE_TESTS.lock().unwrap_or_else(|e| e.into_inner());
    let (dir, mut app) = app_on("signed", &[("A", "* A\n")]);
    let run = |program: &str, args: &[&str]| assert!(std::process::Command::new(program).current_dir(&dir).args(args).output().unwrap().status.success(), "{args:?}");
    run("ssh-keygen", &["-q", "-t", "ed25519", "-N", "secret", "-f", "key"]);
    run("git", &["init", "-q"]);
    for (k, v) in [("user.name", "t"), ("user.email", "t@example.com"), ("commit.gpgsign", "true"), ("gpg.format", "ssh"), ("user.signingkey", dir.join("key.pub").to_str().unwrap())] {
        run("git", &["config", k, v]);
    }
    // As `run` does at the start; this test program run as the askpass answers no passphrase
    *crate::lock(&crate::git::PASSPHRASE) = Some(String::new());
    let screen = |app: &mut App| -> String {
        let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(140, 40)).unwrap();
        term.draw(|f| app.draw(f)).unwrap();
        term.backend().buffer().content().iter().map(|c| c.symbol()).collect()
    };
    app.command("git_commit");
    answer(&mut app, "signed");
    assert!(app.commit_work());
    let shown = screen(&mut app);
    assert!(shown.contains("Passphrase") && !shown.contains("Refused"), "{shown}");
    for c in "faux".chars() { press(&mut app, KeyCode::Char(c), KeyModifiers::NONE); }
    let shown = screen(&mut app);
    assert!(shown.contains("••••") && !shown.contains("faux"), "{shown}");
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert!(app.commit_work());
    assert!(screen(&mut app).contains("Refused"));
    press(&mut app, KeyCode::Esc, KeyModifiers::NONE);
    assert!(screen(&mut app).contains("Not committed") && !crate::git::changes(&crate::slash(&dir)).unwrap().is_empty());
    *crate::lock(&crate::git::PASSPHRASE) = None;
    let _ = std::fs::remove_dir_all(dir);
}

/// A remote refusing the key: its passphrase asked, then the push or the pull done;
/// a sync only says what failed.
#[cfg(unix)]
#[test]
fn the_passphrase_the_remote_needs_is_asked() {
    use std::os::unix::fs::PermissionsExt;
    let _alone = PASSPHRASE_TESTS.lock().unwrap_or_else(|e| e.into_inner());
    let (dir, mut app) = app_on("remote-key", &[("A", "* A\n")]);
    let git = |args: &[&str]| assert!(std::process::Command::new("git").current_dir(&dir).args(args).output().unwrap().status.success(), "{args:?}");
    // An ssh that wants `secret`, then runs git's command here
    let ssh = dir.join("ssh.sh");
    std::fs::write(&ssh, "#!/bin/sh\n[ \"$ORGAMNESIA_SSH_PASSPHRASE\" = secret ] || { echo 'git@x: Permission denied (publickey).' >&2; exit 255; }\nfor last; do :; done\nexec sh -c \"$last\"\n").unwrap();
    std::fs::set_permissions(&ssh, std::fs::Permissions::from_mode(0o755)).unwrap();
    let server = dir.join("server.git");
    git(&["init", "-q", "-b", "main"]);
    git(&["init", "-q", "--bare", "-b", "main", server.to_str().unwrap()]);
    let url = format!("ssh://x{}", server.display());
    // no signing: the user's global config may sign with a key that asks its passphrase
    for (k, v) in [("user.name", "t"), ("user.email", "t@example.com"), ("commit.gpgsign", "false"), ("ssh.variant", "ssh"), ("core.sshCommand", ssh.to_str().unwrap()), ("remote.origin.url", url.as_str()), ("remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*")] {
        git(&["config", k, v]);
    }
    std::fs::write(dir.join(".git/info/exclude"), "server.git\nssh.sh\n").unwrap();
    git(&["add", "pages"]);
    git(&["commit", "-qm", "first"]);
    *crate::lock(&crate::git::PASSPHRASE) = Some(String::new());
    app.command("git_push");
    assert!(app.prompt().unwrap().label.contains("no push"), "{}", app.status);
    answer(&mut app, "faux");
    assert!(app.prompt().unwrap().label.starts_with("Refused"));
    answer(&mut app, "secret");
    assert!(app.prompt().is_none(), "{}", app.status);
    assert!(app.git.as_ref().unwrap().unpushed.is_empty());
    // Kept for what comes next
    app.command("git_pull");
    assert!(app.prompt().is_none() && app.status.contains("up to date"), "{}", app.status);
    assert!(app.sync(), "{}", app.status);
    // A sync asks nothing over what is typed: it fails, and says it
    *crate::lock(&crate::git::PASSPHRASE) = Some(String::new());
    assert!(!app.sync());
    assert!(app.prompt().is_none() && app.status.contains("Permission denied"), "{}", app.status);
    *crate::lock(&crate::git::PASSPHRASE) = None;
    let _ = std::fs::remove_dir_all(dir);
}

/// The passphrase is the program's: one test at a time holds one.
#[cfg(unix)]
static PASSPHRASE_TESTS: std::sync::Mutex<()> = std::sync::Mutex::new(());
