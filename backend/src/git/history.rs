//! The history of a page: the commits that changed it (those not on a remote
//! marked), what one changed, and the page as it was in it.

use std::process::Stdio;

use orgamnesia_core::{GitChange, GitCommit};

use super::{changes, git, run, toplevel};
use crate::error::AppError;

/// The commits that changed `file` (a full path), newest first, following its renames.
pub fn log(path: &str, file: &str) -> Result<Vec<GitCommit>, AppError> {
    let root = toplevel(path)?;
    let out = run(git(&root).args(["log", "--follow", "--name-only", "--format=%x1e%H%x1f%at%x1f%an%x1f%s", "--"]).arg(file))?;
    let mut commits = parse_log(&out);
    // Without a remote nothing is pushed anywhere: none marked
    if !run(git(&root).arg("remote")).unwrap_or_default().trim().is_empty() {
        let local = run(git(&root).args(["rev-list", "HEAD", "--not", "--remotes"])).unwrap_or_default();
        for c in &mut commits { c.local = local.lines().any(|h| h == c.hash); }
    }
    Ok(commits)
}

/// Read the output of `git log --name-only --format=%x1e%H%x1f%at%x1f%an%x1f%s`.
pub(super) fn parse_log(out: &str) -> Vec<GitCommit> {
    out.split('\x1e').filter_map(|rec| {
        let mut lines = rec.lines().filter(|l| !l.trim().is_empty());
        let mut head = lines.next()?.split('\x1f');
        let (hash, date, author, subject) = (head.next()?, head.next()?, head.next()?, head.next().unwrap_or_default());
        Some(GitCommit {
            hash: hash.to_string(),
            date: date.parse().unwrap_or(0),
            author: author.to_string(),
            subject: subject.to_string(),
            path: lines.next_back()?.trim().to_string(),
            local: false,
        })
    }).collect()
}

/// What `commit` changed in `file` (relative to the root of the repository).
pub fn commit_diff(path: &str, hash: &str, file: &str) -> Result<String, AppError> {
    check_hash(hash)?;
    let root = toplevel(path)?;
    run(git(&root).args(["show", "--no-color", "--format=", "-M", hash, "--", file]))
}

/// The text of `file` (relative to the root of the repository) in `commit`.
pub fn show(path: &str, hash: &str, file: &str) -> Result<String, AppError> {
    check_hash(hash)?;
    let root = toplevel(path)?;
    let out = git(&root).arg("show").arg(format!("{hash}:{file}")).stdin(Stdio::null()).output()?;
    if !out.status.success() {
        return Err(AppError::Git(String::from_utf8_lossy(&out.stderr).trim().to_string()));
    }
    // Not trimmed: the page comes back as it was
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The folder and the name of the file `file` (full path).
fn split_path(file: &str) -> (&str, &str) {
    file.rsplit_once('/').unwrap_or((".", file))
}

/// The text of the page `file` (full path) in the last commit; `None` when it is
/// not in it (a new page, no commit yet, no repository).
pub fn committed(file: &str) -> Option<String> {
    let (dir, name) = split_path(file);
    let out = git(dir).arg("show").arg(format!("HEAD:./{name}")).stdin(Stdio::null()).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// What happened to the page `file` (full path) of the project `path` since the
/// last commit; `None`: nothing.
pub fn page_change(path: &str, file: &str) -> Result<Option<GitChange>, AppError> {
    let (dir, name) = split_path(file);
    let file = format!("{}{name}", run(git(dir).args(["rev-parse", "--show-prefix"]))?);
    Ok(changes(path)?.into_iter().find(|c| c.path == file))
}

/// The full path of `file` (relative to the root of the repository), written as the
/// project `path` is; `None` outside the project.
pub fn full_path(path: &str, file: &str) -> Option<String> {
    let prefix = run(git(path).args(["rev-parse", "--show-prefix"])).ok()?;
    Some(format!("{}/{}", path.trim_end_matches(['/', '\\']), file.strip_prefix(prefix.trim())?))
}

/// The last commit: its short hash and its subject.
pub fn last_commit(path: &str) -> Result<(String, String), AppError> {
    let out = run(git(path).args(["log", "-1", "--format=%h%n%s"]))?;
    let (hash, subject) = out.split_once('\n').unwrap_or((&out, ""));
    Ok((hash.to_string(), subject.to_string()))
}

/// Ok when `hash` is a commit hash (hexadecimal): never read by git as an option
/// (`--output=<file>` would have `git show` write a file anywhere).
pub(super) fn check_hash(hash: &str) -> Result<(), AppError> {
    if !hash.is_empty() && hash.chars().all(|c| c.is_ascii_hexdigit()) {
        Ok(())
    } else {
        Err(AppError::Git(format!("not a commit hash: '{hash}'")))
    }
}
