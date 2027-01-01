//! Git extension: state, commit, pull and push of the project, the history of a
//! page, and setting up a repository.

use orgamnesia_core::{ConflictChoice, GitChange, GitCommit, GitStatus};
use tauri::State;

use super::Cmd;
use crate::{error::AppError, AppState};

/// Git state of a project folder (git extension); `None` when git can't be run.
#[tauri::command]
pub async fn git_status(path: String) -> Cmd<Option<GitStatus>> {
    Ok(crate::git::status(&path))
}

/// Run a git command on the open project, away from the async runtime (it may
/// wait for the network). With `writes`, one at a time (see `git::WRITING`).
async fn with_git<T: Send + 'static>(
    state: &State<'_, AppState>,
    writes: bool,
    f: impl FnOnce(&str, &str) -> Result<T, AppError> + Send + 'static,
) -> Cmd<T> {
    let path = state.with_project(|p| Ok(p.path.clone()))?;
    let key = state.prefs().git_ssh_key;
    tauri::async_runtime::spawn_blocking(move || {
        let _one = writes.then(|| crate::lock(&crate::git::WRITING));
        f(&path, &key)
    })
    .await
    .map_err(|e| AppError::Git(e.to_string()))?
}

/// Files of the open project changed since the last commit.
#[tauri::command]
pub async fn git_changes(state: State<'_, AppState>) -> Cmd<Vec<GitChange>> {
    with_git(&state, false, |path, _| crate::git::changes(path)).await
}

/// What changed in `file` (relative to the root of the repository) since the last commit.
#[tauri::command]
pub async fn git_diff(state: State<'_, AppState>, file: String, old_path: Option<String>) -> Cmd<String> {
    with_git(&state, false, move |path, _| crate::git::diff(path, &file, old_path.as_deref())).await
}

/// Take back `patch` (from `git_diff`) in the files with `reverse`, else apply it.
#[tauri::command]
pub async fn git_apply(state: State<'_, AppState>, patch: String, reverse: bool) -> Cmd<String> {
    with_git(&state, true, move |path, _| crate::git::apply(path, &patch, reverse)).await
}

/// The text of the page `file` (full path) in the last commit; `None` when it is not in it.
#[tauri::command]
pub async fn git_committed(state: State<'_, AppState>, file: String) -> Cmd<Option<String>> {
    with_git(&state, false, move |_, _| Ok(crate::git::committed(&file))).await
}

/// What happened to the page `file` (full path) since the last commit; `None`: nothing.
#[tauri::command]
pub async fn git_page_change(state: State<'_, AppState>, file: String) -> Cmd<Option<GitChange>> {
    with_git(&state, false, move |path, _| crate::git::page_change(path, &file)).await
}

/// The full path of `file` (relative to the root of the repository); `None` outside the project.
#[tauri::command]
pub async fn git_full_path(state: State<'_, AppState>, file: String) -> Cmd<Option<String>> {
    with_git(&state, false, move |path, _| Ok(crate::git::full_path(path, &file))).await
}

/// Commit the changes of the open project with `message`; with `files`, only those.
#[tauri::command]
pub async fn git_commit(state: State<'_, AppState>, message: String, files: Option<Vec<String>>) -> Cmd<String> {
    with_git(&state, true, move |path, _| crate::git::commit(path, &message, files.as_deref())).await
}

#[tauri::command]
pub async fn git_fetch(state: State<'_, AppState>) -> Cmd<String> {
    with_git(&state, true, crate::git::fetch).await
}

/// Pull; a diverged history is rebased when the settings say so.
#[tauri::command]
pub async fn git_pull(state: State<'_, AppState>) -> Cmd<String> {
    let rebase = state.prefs().git_pull_rebase;
    with_git(&state, true, move |path, key| crate::git::pull(path, key, rebase)).await
}

#[tauri::command]
pub async fn git_push(state: State<'_, AppState>) -> Cmd<String> {
    with_git(&state, true, crate::git::push).await
}

/// The passphrase of the SSH key for the next commands, kept in memory only;
/// `None` forgets it.
#[tauri::command]
pub async fn git_set_passphrase(passphrase: Option<String>) -> Cmd<()> {
    *crate::lock(&crate::git::PASSPHRASE) = passphrase;
    Ok(())
}

/// The branches of the open project's repository, local and remote.
#[tauri::command]
pub async fn git_branches(state: State<'_, AppState>) -> Cmd<Vec<String>> {
    with_git(&state, false, |path, _| crate::git::branches(path)).await
}

/// Switch to the branch `name`; with `create`, a new one.
#[tauri::command]
pub async fn git_switch(state: State<'_, AppState>, name: String, create: bool) -> Cmd<String> {
    with_git(&state, true, move |path, _| crate::git::switch(path, &name, create)).await
}

/// The commits that changed the page `file` (full path), newest first.
#[tauri::command]
pub async fn git_log(state: State<'_, AppState>, file: String) -> Cmd<Vec<GitCommit>> {
    with_git(&state, false, move |path, _| crate::git::log(path, &file)).await
}

/// What `hash` changed in `file` (relative to the root of the repository).
#[tauri::command]
pub async fn git_commit_diff(state: State<'_, AppState>, hash: String, file: String) -> Cmd<String> {
    with_git(&state, false, move |path, _| crate::git::commit_diff(path, &hash, &file)).await
}

/// The text of `file` (relative to the root of the repository) in `hash`.
#[tauri::command]
pub async fn git_show(state: State<'_, AppState>, hash: String, file: String) -> Cmd<String> {
    with_git(&state, false, move |path, _| crate::git::show(path, &hash, &file)).await
}

/// The name and email git signs the commits of the open project with (empty when not set).
#[tauri::command]
pub async fn git_identity(state: State<'_, AppState>) -> Cmd<(String, String)> {
    with_git(&state, false, |path, _| Ok(crate::git::identity(path))).await
}

/// Set the name and email git signs the commits with, for all the user's repositories.
#[tauri::command]
pub async fn git_set_identity(state: State<'_, AppState>, name: String, email: String) -> Cmd<()> {
    with_git(&state, true, move |path, _| crate::git::set_identity(path, &name, &email)).await
}

/// Make the open project a repository.
#[tauri::command]
pub async fn git_init(state: State<'_, AppState>) -> Cmd<String> {
    with_git(&state, true, |path, _| crate::git::init(path)).await
}

/// Give the open project's repository the remote `origin` at `url`.
#[tauri::command]
pub async fn git_add_remote(state: State<'_, AppState>, url: String) -> Cmd<String> {
    with_git(&state, true, move |path, _| crate::git::add_remote(path, &url)).await
}

/// Clone `url` into a new folder of `parent`; returns that folder.
#[tauri::command]
pub async fn git_clone(state: State<'_, AppState>, parent: String, url: String) -> Cmd<String> {
    let key = state.prefs().git_ssh_key;
    tauri::async_runtime::spawn_blocking(move || crate::git::clone(&parent, &url, &key))
        .await
        .map_err(|e| AppError::Git(e.to_string()))?
}

/// Merge the branch `name` into this one: `false` when it stopped on conflicts.
#[tauri::command]
pub async fn git_merge(state: State<'_, AppState>, name: String) -> Cmd<bool> {
    with_git(&state, true, move |path, _| crate::git::merge(path, &name)).await
}

/// Give up the merge (or rebase) in progress.
#[tauri::command]
pub async fn git_merge_abort(state: State<'_, AppState>) -> Cmd<String> {
    with_git(&state, true, |path, _| crate::git::merge_abort(path)).await
}

/// Keep one side of the file in conflict `file` (relative to the root of the repository), or delete it.
#[tauri::command]
pub async fn git_resolve_whole(state: State<'_, AppState>, file: String, choice: ConflictChoice) -> Cmd<String> {
    with_git(&state, true, move |path, _| crate::git::resolve_whole(path, &file, choice)).await
}

/// Put back the changes left in the stash: `false` when they are in conflict with the pages.
#[tauri::command]
pub async fn git_stash_pop(state: State<'_, AppState>) -> Cmd<bool> {
    with_git(&state, true, |path, _| crate::git::stash_pop(path)).await
}

/// Throw away the changes left in the stash.
#[tauri::command]
pub async fn git_stash_drop(state: State<'_, AppState>) -> Cmd<String> {
    with_git(&state, true, |path, _| crate::git::stash_drop(path)).await
}

/// The files that differ between this branch and `name`.
#[tauri::command]
pub async fn git_branch_changes(state: State<'_, AppState>, name: String) -> Cmd<Vec<GitChange>> {
    with_git(&state, false, move |path, _| crate::git::branch_changes(path, &name)).await
}

/// What differs in `file` (relative to the root of the repository) from this branch to `name`.
#[tauri::command]
pub async fn git_branch_diff(state: State<'_, AppState>, name: String, file: String, old_path: Option<String>) -> Cmd<String> {
    with_git(&state, false, move |path, _| crate::git::branch_diff(path, &name, &file, old_path.as_deref())).await
}
