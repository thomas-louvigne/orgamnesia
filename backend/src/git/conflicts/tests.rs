use std::path::{Path, PathBuf};

use super::super::tests::{sh, temp, work_tree};
use super::super::{commit, pull, push, status, PULL_CONFLICTS};
use super::*;

/// A server and two clones of it, `one` and `two`, sharing `a.org` and `b.org`.
fn two_clones(test: &str) -> (PathBuf, PathBuf, PathBuf) {
    let base = temp(test);
    sh(&base, &["init", "-q", "--bare", "-b", "main", "server.git"]);
    let one = work_tree(&base, "one");
    std::fs::write(one.join("a.org"), "* a\n1\n").unwrap();
    std::fs::write(one.join("b.org"), "* b\n").unwrap();
    sh(&one, &["add", "-A"]);
    sh(&one, &["commit", "-qm", "base"]);
    sh(&one, &["push", "-q", "-u", "origin", "HEAD:main"]);
    let two = work_tree(&base, "two");
    (base, one, two)
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_default()
}

#[test]
fn without_the_rebase_a_pull_merges_and_stops_on_conflicts() {
    let (base, one, two) = two_clones("merge-pull");
    std::fs::write(one.join("a.org"), "* a\nun\n").unwrap();
    commit(s(&one), "un", None).unwrap();
    push(s(&one), "").unwrap();
    std::fs::write(two.join("a.org"), "* a\none\n").unwrap();
    commit(s(&two), "one", None).unwrap();
    assert!(matches!(pull(s(&two), "", false), Err(AppError::Git(e)) if e == PULL_CONFLICTS));
    assert!(has_markers(&read(&two.join("a.org"))));
    // Resolved in the page, then committed with a part of the files only: the
    // merge is ended with all of them
    std::fs::write(two.join("a.org"), "* a\nun, one\n").unwrap();
    std::fs::write(two.join("c.org"), "* c\n").unwrap();
    assert_eq!(mark_resolved(s(&two)), 1);
    commit(s(&two), "merged", Some(&["a.org".to_string()])).unwrap();
    let st = status(s(&two)).unwrap();
    assert_eq!((st.merging, st.conflicts, st.ahead), (false, 0, 2));
    std::fs::remove_dir_all(base).unwrap();
}

#[test]
fn a_file_deleted_on_one_side_keeps_a_side_or_goes() {
    for (choice, kept) in [(ConflictChoice::Mine, Some("* b\nmine\n")), (ConflictChoice::Theirs, None), (ConflictChoice::Delete, None)] {
        let (base, one, two) = two_clones(&format!("whole-{choice:?}"));
        std::fs::remove_file(one.join("b.org")).unwrap();
        commit(s(&one), "gone", None).unwrap();
        push(s(&one), "").unwrap();
        std::fs::write(two.join("b.org"), "* b\nmine\n").unwrap();
        commit(s(&two), "mine", None).unwrap();
        assert!(pull(s(&two), "", true).is_err());
        let st = status(s(&two)).unwrap();
        assert_eq!(st.conflict_whole, vec![format!("{}/b.org", s(&two))]);
        // By its full path, as the interface gives it
        resolve_whole(s(&two), &st.conflict_whole[0], choice).unwrap();
        let st = status(s(&two)).unwrap();
        assert_eq!((st.conflicts, st.merging), (0, true), "{choice:?}");
        assert_eq!(std::fs::read_to_string(two.join("b.org")).ok().as_deref(), kept, "{choice:?}");
        commit(s(&two), "merged", None).unwrap();
        std::fs::remove_dir_all(base).unwrap();
    }
}

#[test]
fn a_rebase_stopped_in_a_terminal_is_continued_by_the_commit() {
    let (base, one, two) = two_clones("rebase");
    std::fs::write(one.join("a.org"), "* a\nun\n").unwrap();
    commit(s(&one), "un", None).unwrap();
    push(s(&one), "").unwrap();
    std::fs::write(two.join("a.org"), "* a\none\n").unwrap();
    commit(s(&two), "one", None).unwrap();
    sh(&two, &["fetch", "-q"]);
    let _ = std::process::Command::new("git").arg("-C").arg(&two).args(["rebase", "origin/main"]).output();
    let st = status(s(&two)).unwrap();
    assert_eq!((st.merging, st.rebasing, st.conflicts), (true, true, 1));
    // My side, in a rebase, is git's "theirs" (the commit replayed)
    resolve_whole(s(&two), "a.org", ConflictChoice::Mine).unwrap();
    assert_eq!(read(&two.join("a.org")), "* a\none\n");
    commit(s(&two), "ignored", None).unwrap();
    let st = status(s(&two)).unwrap();
    assert_eq!((st.merging, st.rebasing, st.ahead, st.behind), (false, false, 1, 0));
    std::fs::remove_dir_all(base).unwrap();
}

#[test]
fn changes_left_in_the_stash_are_put_back_or_thrown_away() {
    let (base, _one, two) = two_clones("stash");
    std::fs::write(two.join("a.org"), "* a\nkept\n").unwrap();
    sh(&two, &["stash", "-q"]);
    assert_eq!(status(s(&two)).unwrap().stashes, 1);
    assert!(stash_pop(s(&two)).unwrap());
    assert_eq!((read(&two.join("a.org")), status(s(&two)).unwrap().stashes), ("* a\nkept\n".into(), 0));

    // On the same lines as a commit since: in conflict, to resolve in the page
    sh(&two, &["stash", "-q"]);
    std::fs::write(two.join("a.org"), "* a\ncommitted\n").unwrap();
    commit(s(&two), "c", None).unwrap();
    assert!(!stash_pop(s(&two)).unwrap());
    let st = status(s(&two)).unwrap();
    assert_eq!((st.stashes, st.conflicts, st.merging), (0, 1, false));
    resolve_whole(s(&two), "a.org", ConflictChoice::Mine).unwrap();
    assert_eq!(read(&two.join("a.org")), "* a\nkept\n");

    std::fs::write(two.join("b.org"), "* b\nthrown\n").unwrap();
    sh(&two, &["stash", "-q"]);
    stash_drop(s(&two)).unwrap();
    assert_eq!((read(&two.join("b.org")), status(s(&two)).unwrap().stashes), ("* b\n".into(), 0));
    std::fs::remove_dir_all(base).unwrap();
}

#[test]
fn only_the_pages_of_the_project_are_resolved_in_the_text() {
    let (base, one, two) = two_clones("whole-kinds");
    for (f, text) in [("notes/a.org", "1\n"), ("notes/x.txt", "1\n"), ("top.org", "1\n")] {
        std::fs::create_dir_all(one.join(f).parent().unwrap()).unwrap();
        std::fs::write(one.join(f), text).unwrap();
    }
    sh(&one, &["add", "-A"]);
    sh(&one, &["commit", "-qm", "three"]);
    sh(&one, &["push", "-q"]);
    sh(&two, &["pull", "-q"]);
    for (dir, side) in [(&one, "un"), (&two, "one")] {
        for f in ["notes/a.org", "notes/x.txt", "top.org"] { std::fs::write(dir.join(f), format!("{side}\n")).unwrap(); }
        sh(dir, &["commit", "-qam", side]);
    }
    sh(&one, &["push", "-q"]);
    let project = two.join("notes");
    let p = s(&project);
    assert!(pull(p, "", false).is_err());
    let st = status(p).unwrap();
    assert_eq!(st.conflicts, 3);
    assert_eq!(st.conflict_files, vec![format!("{p}/a.org"), format!("{p}/x.txt")]);
    assert_eq!(st.conflict_whole, vec![format!("{p}/x.txt"), format!("{}/top.org", s(&two))]);
    for f in st.conflict_whole { resolve_whole(p, &f, ConflictChoice::Theirs).unwrap(); }
    assert_eq!((read(&project.join("x.txt")), read(&two.join("top.org"))), ("un\n".into(), "un\n".into()));
    assert_eq!(status(p).unwrap().conflicts, 1);
    std::fs::remove_dir_all(base).unwrap();
}
