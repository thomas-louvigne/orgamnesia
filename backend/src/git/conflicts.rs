//! Conflicts, resolved without a terminal: the files in conflict and how (in the
//! text, or as a whole: deleted on one side, not text), those fixed in the pages
//! marked resolved, one side of a whole file kept, a rebase continued, and the
//! changes left in git's stash put back or thrown away.

use std::path::Path;

use orgamnesia_core::ConflictChoice;

use super::{git, in_progress, run, toplevel};
use crate::error::AppError;

/// The files in conflict, with their state (`UU`, `AA`, `UD`…), from the root of
/// the repository.
pub(super) fn unmerged(path: &str) -> Vec<(String, String)> {
    let Ok(out) = run(git(path).args(["status", "--porcelain=v2", "-z"]).env("GIT_OPTIONAL_LOCKS", "0")) else { return vec![] };
    out.split('\0').filter_map(|e| {
        // u <XY> <sub> <m1> <m2> <m3> <mW> <h1> <h2> <h3> <path>
        let f: Vec<&str> = e.splitn(11, ' ').collect();
        (f.len() == 11 && f[0] == "u").then(|| (f[1].to_string(), f[10].to_string()))
    }).collect()
}

/// `text` still holds conflict markers.
pub(super) fn has_markers(text: &str) -> bool {
    text.lines().any(|l| l.starts_with("<<<<<<<") || l.starts_with(">>>>>>>"))
}

/// A conflict on both sides (`UU`, `AA`): resolved in the text, when it is text.
fn in_text(xy: &str) -> bool {
    matches!(xy, "UU" | "AA")
}

/// Full paths of the files in conflict that are resolved as a whole: deleted on
/// one side, not text, or not a page (outside the project, or not `.org`/`.md`).
pub(super) fn whole(path: &str) -> Vec<String> {
    let Ok(root) = toplevel(path) else { return vec![] };
    // Where the project is in the repository (`notes/`, or empty)
    let prefix = run(git(path).args(["rev-parse", "--show-prefix"])).unwrap_or_default();
    let prefix = prefix.trim();
    // The root written as `path` is (git's own spelling differs on Windows:
    // `C:/Users/runneradmin` for `C:\Users\RUNNER~1`), else as git gives it
    let spelled = root_as_written(path, prefix).unwrap_or_else(|| root.trim_end_matches('/').to_string());
    unmerged(path).into_iter().filter_map(|(xy, f)| {
        let inside = f.strip_prefix(prefix);
        let page = inside.is_some_and(|r| orgamnesia_core::Format::of_path(r).is_some());
        let text = in_text(&xy) && std::fs::read_to_string(Path::new(&root).join(&f)).is_ok();
        if page && text { return None; }
        Some(match inside {
            Some(r) => format!("{}/{r}", path.trim_end_matches(['/', '\\'])),
            None => format!("{spelled}/{f}"),
        })
    }).collect()
}

/// The root of the repository from the project's `path`, as it is written: one
/// folder up for each folder of `prefix` (where the project is in the repository).
fn root_as_written(path: &str, prefix: &str) -> Option<String> {
    let mut root = Path::new(path.trim_end_matches(['/', '\\']));
    for _ in prefix.split('/').filter(|s| !s.is_empty()) { root = root.parent()?; }
    Some(root.to_string_lossy().into_owned())
}

/// The files in conflict on both sides whose conflict markers are all gone,
/// fixed by hand, are marked resolved (`git add`). Returns how many.
pub fn mark_resolved(path: &str) -> usize {
    let fixed: Vec<String> = unmerged(path).into_iter().filter(|(xy, _)| in_text(xy)).map(|(_, f)| f).collect();
    if fixed.is_empty() { return 0; }
    let Ok(root) = toplevel(path) else { return 0 };
    let fixed: Vec<String> = fixed.into_iter()
        .filter(|f| std::fs::read_to_string(Path::new(&root).join(f)).is_ok_and(|t| !has_markers(&t)))
        .collect();
    if fixed.is_empty() || run(git(&root).args(["add", "--"]).args(&fixed)).is_err() { return 0; }
    fixed.len()
}

/// A rebase stopped in `path`'s repository.
pub(super) fn rebasing(path: &str) -> bool {
    let Ok(out) = run(git(path).args(["rev-parse", "--git-path", "rebase-merge", "--git-path", "rebase-apply"])) else {
        return false;
    };
    out.lines().any(|p| Path::new(path).join(p.trim()).exists())
}

/// Keep one side of the file in conflict `file` (relative to the root of the
/// repository), or delete it: then resolved. The local side is git's "ours" in a
/// merge, "theirs" in a rebase (the commits replayed) and in changes put back
/// from the stash; a side where the file was deleted deletes it.
pub fn resolve_whole(path: &str, file: &str, choice: ConflictChoice) -> Result<String, AppError> {
    let root = toplevel(path)?;
    let merging = run(git(&root).args(["rev-parse", "-q", "--verify", "MERGE_HEAD"])).is_ok();
    let mine = if merging { 2 } else { 3 };
    let stage = match choice {
        ConflictChoice::Mine => Some(mine),
        ConflictChoice::Theirs => Some(5 - mine),
        ConflictChoice::Delete => None,
    };
    // The stages git holds for it: 1 the common base, 2 ours, 3 theirs
    let stages = run(git(&root).args(["ls-files", "-u", "--"]).arg(file))?;
    let held = |n: u32| stages.lines().any(|l| l.split_whitespace().nth(2) == Some(&n.to_string()));
    if stages.trim().is_empty() {
        return Err(AppError::Git(format!("not in conflict: {file}")));
    }
    match stage {
        Some(n) if held(n) => {
            run(git(&root).args(["checkout", if n == 2 { "--ours" } else { "--theirs" }, "--"]).arg(file))?;
            run(git(&root).args(["add", "--"]).arg(file))
        }
        _ => run(git(&root).args(["rm", "--quiet", "--force", "--ignore-unmatch", "--"]).arg(file)),
    }
}

/// Continue the rebase stopped on conflicts, all of them resolved: the commit
/// replayed with its own message. Stops again on the conflicts of the next one.
pub(super) fn continue_rebase(path: &str) -> Result<String, AppError> {
    let root = toplevel(path)?;
    run(git(&root).args(["add", "-u", "--", "."]))?;
    let mut c = git(&root);
    super::askpass(&mut c);
    // The message as it is, without an editor
    run(c.args(["rebase", "--continue"]).env("GIT_EDITOR", "true"))
}

/// How many changes are put aside in the stash.
pub(super) fn stash_count(path: &str) -> u32 {
    run(git(path).args(["stash", "list"]).env("GIT_OPTIONAL_LOCKS", "0"))
        .map_or(0, |o| o.lines().filter(|l| !l.trim().is_empty()).count() as u32)
}

/// Put back the last changes put aside in the stash. `Ok(true)`: put back;
/// `Ok(false)`: they touch the same lines as the pages, left in conflict to
/// resolve in them (the stash then dropped: its changes are in the conflicts).
pub fn stash_pop(path: &str) -> Result<bool, AppError> {
    if in_progress(path) || !unmerged(path).is_empty() {
        return Err(AppError::Git("resolve the conflicts in progress first".into()));
    }
    match run(git(path).args(["stash", "pop"])) {
        Ok(_) => Ok(true),
        Err(e) if !unmerged(path).is_empty() => {
            run(git(path).args(["stash", "drop", "--quiet"])).map_err(|_| e)?;
            Ok(false)
        }
        Err(e) => Err(e),
    }
}

/// Throw away the last changes put aside in the stash.
pub fn stash_drop(path: &str) -> Result<String, AppError> {
    run(git(path).args(["stash", "drop"]))
}

#[cfg(test)]
mod tests;
