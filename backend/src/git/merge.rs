//! Branches merged and compared: another branch merged into this one (stopping
//! on conflicts, resolved in the pages), a merge given up, and what differs
//! between this branch and another, file by file.

use orgamnesia_core::{GitChange, GitChangeKind};

use super::{askpass, git, in_progress, run, split_z, toplevel};
use crate::error::AppError;

/// The commit `name` names: the local branch, else a remote one of that name
/// (`branches` lists those under their local name), else any revision
/// (`origin/main`, `@{u}` the remote branch of this one).
fn rev(path: &str, name: &str) -> Result<String, AppError> {
    let name = name.trim();
    // Never read as an option
    if name.is_empty() || name.starts_with('-') {
        return Err(AppError::Git(format!("not a valid branch name: '{name}'")));
    }
    if run(git(path).args(["rev-parse", "--verify", "--quiet"]).arg(format!("refs/heads/{name}"))).is_ok() {
        return Ok(name.to_string());
    }
    let remotes = run(git(path).args(["for-each-ref", "--format=%(refname:short)"]).arg(format!("refs/remotes/*/{name}")))?;
    if let Some(r) = remotes.lines().next() { return Ok(r.to_string()); }
    run(git(path).args(["rev-parse", "--verify", "--quiet"]).arg(format!("{name}^{{commit}}")))
        .map(|_| name.to_string())
        .map_err(|_| AppError::Git(format!("no branch '{name}'")))
}

/// Merge the branch `name` into this one. `Ok(true)`: merged; `Ok(false)`: the
/// merge stopped on conflicts, to resolve in the pages then commit (or give up
/// with `merge_abort`).
pub fn merge(path: &str, name: &str) -> Result<bool, AppError> {
    let from = rev(path, name)?;
    let mut c = git(path);
    askpass(&mut c);
    match run(c.args(["merge", "--no-edit"]).arg(&from)) {
        Ok(_) => Ok(true),
        Err(_) if in_progress(path) => Ok(false),
        Err(e) => Err(e),
    }
}

/// Give up the merge (or the rebase) in progress: everything as before it.
pub fn merge_abort(path: &str) -> Result<String, AppError> {
    if !in_progress(path) {
        return Err(AppError::Git("no merge in progress".into()));
    }
    run(git(path).args(["merge", "--abort"])).or_else(|_| run(git(path).args(["rebase", "--abort"])))
}

/// The files of the project's folder that differ between this branch and `name`
/// (relative to the root of the repository).
pub fn branch_changes(path: &str, name: &str) -> Result<Vec<GitChange>, AppError> {
    let other = rev(path, name)?;
    let out = run(git(path).args(["diff", "--name-status", "-z", "-M", "HEAD"]).arg(other).args(["--", "."]))?;
    Ok(parse_name_status(&split_z(&out)))
}

/// What differs in `file` (relative to the root of the repository) from this
/// branch to `name`, as a unified diff.
pub fn branch_diff(path: &str, name: &str, file: &str, old_path: Option<&str>) -> Result<String, AppError> {
    let other = rev(path, name)?;
    let root = toplevel(path)?;
    let mut c = git(&root);
    c.args(["diff", "--no-color", "-M", "HEAD"]).arg(other).arg("--").arg(file);
    if let Some(old) = old_path { c.arg(old); }
    run(&mut c)
}

/// Read `git diff --name-status -z`, split: a status, its path (two for a
/// rename or a copy: the old one, then the new).
fn parse_name_status(fields: &[String]) -> Vec<GitChange> {
    let mut out = vec![];
    let mut it = fields.iter();
    while let (Some(status), Some(path)) = (it.next(), it.next()) {
        let (kind, path, old_path) = match status.chars().next() {
            Some('R' | 'C') => (GitChangeKind::Renamed, it.next().cloned().unwrap_or_default(), Some(path.clone())),
            Some('A') => (GitChangeKind::Added, path.clone(), None),
            Some('D') => (GitChangeKind::Deleted, path.clone(), None),
            _ => (GitChangeKind::Modified, path.clone(), None),
        };
        out.push(GitChange { path, kind, old_path });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn sh(dir: &std::path::Path, args: &[&str]) {
        let ok = Command::new("git").arg("-C").arg(dir).args(["-c", "core.autocrlf=false"]).args(args).output().unwrap().status.success();
        assert!(ok, "git {args:?}");
    }

    #[test]
    fn name_status_read() {
        let f: Vec<String> = ["M", "a.org", "R087", "old.org", "new.org", "A", "b.org", "D", "c.org"].map(String::from).to_vec();
        let got: Vec<(String, GitChangeKind, Option<String>)> = parse_name_status(&f).into_iter().map(|c| (c.path, c.kind, c.old_path)).collect();
        assert_eq!(got, vec![
            ("a.org".into(), GitChangeKind::Modified, None),
            ("new.org".into(), GitChangeKind::Renamed, Some("old.org".into())),
            ("b.org".into(), GitChangeKind::Added, None),
            ("c.org".into(), GitChangeKind::Deleted, None),
        ]);
    }

    #[test]
    fn compare_merge_conflict_and_abort() {
        let dir = std::env::temp_dir().join(format!("orgamnesia-merge-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.to_str().unwrap();
        sh(&dir, &["init", "-q", "-b", "main"]);
        sh(&dir, &["config", "user.name", "t"]);
        // no signing: the user's global config may sign with a key that asks its passphrase
        sh(&dir, &["config", "commit.gpgsign", "false"]);
        sh(&dir, &["config", "user.email", "t@t"]);
        std::fs::write(dir.join("a.org"), "* a\nbase\n").unwrap();
        sh(&dir, &["add", "-A"]);
        sh(&dir, &["commit", "-qm", "base"]);
        sh(&dir, &["switch", "-qc", "notes"]);
        std::fs::write(dir.join("a.org"), "* a\nnotes\n").unwrap();
        std::fs::write(dir.join("b.org"), "* b\n").unwrap();
        sh(&dir, &["add", "-A"]);
        sh(&dir, &["commit", "-qm", "notes"]);
        sh(&dir, &["switch", "-q", "main"]);

        let changes = branch_changes(p, "notes").unwrap();
        assert_eq!(changes.iter().map(|c| (c.path.as_str(), c.kind)).collect::<Vec<_>>(),
            vec![("a.org", GitChangeKind::Modified), ("b.org", GitChangeKind::Added)]);
        assert!(branch_diff(p, "notes", "a.org", None).unwrap().contains("+notes"));
        assert!(merge(p, "-x").is_err() && merge(p, "nope").is_err());
        assert_eq!(branch_changes(p, "notes~1").unwrap().len(), 0);

        // The same line changed here: the merge stops on it, then is given up
        std::fs::write(dir.join("a.org"), "* a\nmain\n").unwrap();
        sh(&dir, &["commit", "-qam", "main"]);
        assert!(!merge(p, "notes").unwrap());
        assert!(std::fs::read_to_string(dir.join("a.org")).unwrap().contains("<<<<<<<"));
        merge_abort(p).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("a.org")).unwrap(), "* a\nmain\n");
        assert!(merge_abort(p).is_err());

        // Elsewhere: merged
        sh(&dir, &["reset", "-q", "--hard", "HEAD~1"]);
        assert!(merge(p, "notes").unwrap());
        assert!(dir.join("b.org").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
