//! The git extension, on the interface side: the default commit message, the
//! hints added to git's errors, running pull / commit / push, the automatic
//! sync, and setting up a repository.

use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

use crate::{
    actions,
    i18n::{t, Lang},
    invoke,
    state::{AppCtx, FileEntry, GitChange, GitChangeKind, GitOp},
};

/// The message proposed for a commit: a summary line, then one line per file.
///
/// ```text
/// Mise à jour de 3 pages
///
/// - Modifié : Roadmap.org
/// - Ajouté : Journal.org
/// ```
pub fn default_message(changes: &[GitChange], lang: Lang) -> String {
    let name = |path: &str| path.strip_prefix("pages/").unwrap_or(path).to_string();
    let pages = changes.iter().filter(|c| orgamnesia_core::Format::of_path(&c.path).is_some()).count();
    let summary = match (changes, pages == changes.len()) {
        ([one], true) => format!("{} {}", t("git_msg_page", lang), without_ext(&name(&one.path))),
        ([one], false) => format!("{} {}", t("git_msg_file", lang), name(&one.path)),
        (_, true) => format!("{} {} {}", t("git_msg_pages", lang), changes.len(), t("git_msg_pages_end", lang)),
        _ => format!("{} {} {}", t("git_msg_pages", lang), changes.len(), t("git_msg_files_end", lang)),
    };
    let lines: Vec<String> = changes.iter()
        .map(|c| format!("- {} {}", t(kind_key(c.kind), lang), name(&c.path)))
        .collect();
    format!("{summary}\n\n{}\n", lines.join("\n"))
}

/// A page's file name without its `.org` or `.md`.
fn without_ext(file: &str) -> &str {
    orgamnesia_core::format::split_ext(file).map_or(file, |(stem, _)| stem)
}

pub use orgamnesia_core::model::fill_template;

/// The commit message proposed for `changes`: from the template of the
/// settings, or the summary and the list of the files.
pub fn proposed_message(ctx: AppCtx, changes: &[GitChange]) -> String {
    let template = ctx.pref_untracked(|p| p.git_commit_template.clone());
    if template.trim().is_empty() {
        return default_message(changes, ctx.lang.get_untracked());
    }
    let now = js_sys::Date::new_0();
    let two = |n: u32| format!("{n:02}");
    let date = format!("{}-{}-{}", now.get_full_year(), two(now.get_month() + 1), two(now.get_date()));
    let time = format!("{}:{}", two(now.get_hours()), two(now.get_minutes()));
    fill_template(&template, changes, &date, &time)
}

/// Label key of what happened to a file.
pub fn kind_key(kind: GitChangeKind) -> &'static str {
    match kind {
        GitChangeKind::Added => "git_added",
        GitChangeKind::Modified => "git_modified",
        GitChangeKind::Deleted => "git_deleted",
        GitChangeKind::Renamed => "git_renamed",
    }
}

/// What to do about a git error, when it is a common one (git runs in English).
pub fn hint(err: &str) -> Option<&'static str> {
    let e = err.to_lowercase();
    // Before the ssh hint: offline, ssh also says it "could not read from remote"
    let offline = ["could not resolve host", "network is unreachable", "no route to host", "connection timed out", "operation timed out",
        "failed to connect", "couldn't connect", "temporary failure in name resolution"];
    Some(if offline.iter().any(|w| e.contains(w)) {
        "git_hint_offline"
    } else if e.contains("conflict markers left") {
        "git_hint_markers"
    } else if e.contains("autostash") && e.contains("conflict") {
        "git_hint_autostash"
    } else if e.contains("conflict") {
        "git_hint_conflict"
    } else if e.contains("fast-forward") || e.contains("divergent") {
        "git_hint_diverged"
    } else if e.contains("[rejected]") || e.contains("fetch first") || e.contains("non-fast-forward") {
        "git_hint_pull_first"
    } else if e.contains("permission denied") || e.contains("publickey") || e.contains("host key") || e.contains("could not read from remote") {
        "git_hint_ssh"
    } else if e.contains("could not read username") || e.contains("authentication failed") || e.contains("403") {
        "git_hint_https"
    } else if e.contains("would be overwritten") {
        "git_hint_local_changes"
    } else if e.contains("tell me who you are") || e.contains("user.email") {
        "git_hint_identity"
    } else if e.contains("no configured push destination") || e.contains("no remote") {
        "git_hint_no_remote"
    } else if e.contains("dubious ownership") {
        "git_hint_ownership"
    } else {
        return None;
    })
}

/// The pull was refused because the local and remote changes touch the same
/// lines, or a merge is in progress with conflicts: the remote branch is to be
/// merged (`merge`), its conflicts resolved in the pages.
pub fn needs_merge(err: &str) -> bool {
    let e = err.to_lowercase();
    matches!(hint(err), Some("git_hint_diverged" | "git_hint_conflict"))
        || ["unmerged", "merge_head", "conclude your merge"].iter().any(|w| e.contains(w))
}

/// Report a failed git command in the status bar, with a hint when there is one.
fn report(ctx: AppCtx, key: &'static str, err: &str) {
    let lang = ctx.lang.get_untracked();
    // Git's last line says the most
    let last = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or(err).trim();
    let msg = match hint(err) {
        Some(h) => format!("{} : {last} — {}", t(key, lang), t(h, lang)),
        None => format!("{} : {last}", t(key, lang)),
    };
    ctx.notify_error(msg);
}

/// The remote refused the SSH key, which may need its passphrase: ask for it, to
/// run `op` again. One already given is then wrong, and forgotten.
fn ask_passphrase(ctx: AppCtx, op: GitOp, err: &str) {
    if !err.to_lowercase().contains("permission denied") { return; }
    let wrong = ctx.ui.git_passphrase_sent.get_untracked();
    if wrong {
        ctx.ui.git_passphrase_sent.set(false);
        spawn_local(async move { let _ = invoke::git_set_passphrase(None).await; });
    }
    ctx.ui.git_passphrase.set(Some((op, wrong)));
}

/// The passphrase written: keep it, and run again what needed it.
pub fn send_passphrase(ctx: AppCtx, op: GitOp, passphrase: String) {
    ctx.ui.git_passphrase.set(None);
    spawn_local(async move {
        match invoke::git_set_passphrase(Some(&passphrase)).await {
            Ok(()) => {
                ctx.ui.git_passphrase_sent.set(true);
                if op == GitOp::Pull { pull(ctx) } else { push(ctx) }
            }
            Err(e) => ctx.error("error", &e),
        }
    });
}

/// Read the git state of the open project again, now (the watcher would, a bit later).
pub async fn refresh(ctx: AppCtx) {
    let Some(path) = ctx.project.vault_path.get_untracked() else { return };
    let st = invoke::git_status(&path).await.ok().flatten();
    if ctx.project.vault_path.get_untracked().as_deref() == Some(path.as_str()) {
        ctx.project.git.set(st);
    }
}

/// Run `op` unless another git command is running; the pages are saved first.
fn run<F: std::future::Future<Output = ()> + 'static>(ctx: AppCtx, op: GitOp, job: impl FnOnce() -> F + 'static) {
    if ctx.project.git_busy.get_untracked().is_some() || !git_ready(ctx) { return; }
    ctx.project.git_busy.set(Some(op));
    spawn_local(async move {
        if actions::save_dirty_tabs(ctx).await {
            job().await;
        }
        ctx.project.git_busy.set(None);
    });
}

/// The git extension is on and the project is a repository.
pub fn git_ready(ctx: AppCtx) -> bool {
    git_on(ctx) && ctx.project.git.get_untracked().is_some_and(|g| g.repo)
}

/// The git extension is on and a project is open.
fn git_on(ctx: AppCtx) -> bool {
    ctx.pref_untracked(|p| p.git_ext)
        && ctx.project.vault_path.get_untracked().is_some()
        && !ctx.project.preference.get_untracked()
}

pub fn pull(ctx: AppCtx) {
    run(ctx, GitOp::Pull, move || async move {
        ctx.notify_t("git_pulling", "");
        match invoke::git_pull().await {
            Ok(out) if out.contains("Already up to date") || out.contains("is up to date") => {
                ctx.project.git_sync_paused.set(false);
                ctx.notify_t("git_pull_up_to_date", "");
            }
            Ok(_) => {
                ctx.project.git_sync_paused.set(false);
                ctx.notify_t("git_pulled", "");
            }
            Err(e) => {
                // Stopped on conflicts: the first one opened, to resolve in the page
                if stopped_on_conflicts(ctx, "git_pull_conflicts").await { return; }
                report(ctx, "git_pull_error", &e);
                ask_passphrase(ctx, GitOp::Pull, &e);
                if needs_merge(&e) { ctx.alert(t("git_merge_outside", ctx.lang.get_untracked()).to_string()); }
            }
        }
    });
}

pub fn push(ctx: AppCtx) {
    run(ctx, GitOp::Push, move || async move { push_now(ctx).await; });
}

async fn push_now(ctx: AppCtx) -> bool {
    ctx.notify_t("git_pushing", "");
    match invoke::git_push().await {
        Ok(_) => {
            ctx.project.git_sync_paused.set(false);
            ctx.notify_t("git_pushed", "");
            true
        }
        Err(e) => {
            report(ctx, "git_push_error", &e);
            ask_passphrase(ctx, GitOp::Push, &e);
            false
        }
    }
}

/// Fetch the remote in the background, so that the commits to pull are counted.
/// Says nothing: offline, it simply fails until the next time.
pub fn fetch(ctx: AppCtx) {
    let ready = git_ready(ctx) && ctx.project.git.get_untracked().is_some_and(|g| g.remote);
    if !ready || ctx.project.git_busy.get_untracked().is_some() { return; }
    spawn_local(async move { let _ = invoke::git_fetch().await; });
}

/// Open the commit (the pages are saved first, so their changes show). When git
/// doesn't know who signs the commits yet, their name and email are asked first.
pub fn open_commit(ctx: AppCtx) {
    if !git_ready(ctx) || ctx.project.git_busy.get_untracked().is_some() { return; }
    spawn_local(async move {
        let known = invoke::git_identity().await.is_ok_and(|(name, email)| !name.is_empty() && !email.is_empty());
        if !known {
            crate::actions::open_special(ctx, crate::state::Special::Identity);
            return;
        }
        if actions::save_dirty_tabs(ctx).await {
            crate::actions::open_special(ctx, crate::state::Special::Commit);
        }
    });
}

/// Commit the changes with `message` (with `files`, only those), then push when `and_push`.
pub fn commit(ctx: AppCtx, message: String, files: Option<Vec<String>>, and_push: bool) {
    run(ctx, GitOp::Commit, move || async move {
        match invoke::git_commit(&message, files.as_deref()).await {
            Ok(_) => {
                ctx.ui.commit_draft.set_value(None);
                let first = message.lines().next().unwrap_or_default().to_string();
                ctx.notify_t("git_committed", &first);
                if and_push {
                    ctx.project.git_busy.set(Some(GitOp::Push));
                    push_now(ctx).await;
                }
            }
            // A rebase continued, stopped again on the conflicts of its next commit
            Err(e) if hint(&e) != Some("git_hint_markers") && stopped_on_conflicts(ctx, "git_rebase_conflicts").await => {}
            Err(e) => {
                report(ctx, "git_commit_error", &e);
                if hint(&e) == Some("git_hint_identity") { crate::actions::open_special(ctx, crate::state::Special::Identity); }
            }
        }
    });
}

// ─── Automatic sync ──────────────────────────────────────────────────────────

/// What the automatic sync did.
#[derive(Default)]
struct Synced { committed: bool, pulled: bool, pushed: bool }

/// Commit every change with the proposed message, pull, then push. Stops at
/// the first failure, said in the status bar; `Err` then.
async fn sync_now(ctx: AppCtx) -> Result<Synced, ()> {
    let mut done = Synced::default();
    let fail = |key: &'static str, e: &str| {
        report(ctx, key, e);
        ctx.project.git_sync_paused.set(true);
    };
    let changes = invoke::git_changes().await.map_err(|e| fail("git_sync_error", &e))?;
    if !changes.is_empty() {
        invoke::git_commit(&proposed_message(ctx, &changes), None).await.map_err(|e| fail("git_commit_error", &e))?;
        done.committed = true;
    }
    refresh(ctx).await;
    let st = ctx.project.git.get_untracked().unwrap_or_default();
    if st.upstream {
        let out = invoke::git_pull().await.map_err(|e| fail("git_pull_error", &e))?;
        done.pulled = !(out.contains("Already up to date") || out.contains("is up to date"));
    }
    if st.remote && (st.ahead > 0 || !st.upstream || done.committed) {
        invoke::git_push().await.map_err(|e| fail("git_push_error", &e))?;
        done.pushed = true;
    }
    Ok(done)
}

/// The sync can run: the project is a repository, not in the middle of a merge,
/// and no git command runs.
fn can_sync(ctx: AppCtx) -> bool {
    git_ready(ctx)
        && ctx.project.git_busy.get_untracked().is_none()
        && ctx.project.git.get_untracked().is_some_and(|g| g.conflicts == 0 && !g.merging)
}

/// The automatic sync, every so many minutes: quiet when there was nothing to do.
pub fn auto_sync(ctx: AppCtx) {
    if ctx.project.git_sync_paused.get_untracked() || !can_sync(ctx) { return; }
    run(ctx, GitOp::Sync, move || async move {
        match sync_now(ctx).await {
            Ok(done) if done.committed || done.pulled || done.pushed => ctx.notify_t("git_synced", ""),
            Ok(_) => {}
            Err(()) => { stopped_on_conflicts(ctx, "git_pull_conflicts").await; }
        }
    });
}

/// Before quitting, with the sync on quitting on: sync (the pages as on disk),
/// then `quit`. When the sync fails, ask whether to quit all the same.
pub fn sync_then(ctx: AppCtx, quit: impl Fn() + Send + Sync + Clone + 'static) {
    if !ctx.pref_untracked(|p| p.git_sync_on_quit) || !can_sync(ctx) {
        quit();
        return;
    }
    ctx.project.git_busy.set(Some(GitOp::Sync));
    ctx.notify_t("git_syncing_quit", "");
    spawn_local(async move {
        let ok = sync_now(ctx).await.is_ok();
        ctx.project.git_busy.set(None);
        if ok {
            quit();
        } else {
            ctx.ask_confirm_danger(t("git_sync_quit_failed", ctx.lang.get_untracked()).to_string(), "quit_anyway", quit);
        }
    });
}

// ─── Setting up ──────────────────────────────────────────────────────────────

/// Make the open project a git repository.
pub fn init(ctx: AppCtx) {
    if !git_on(ctx) || ctx.project.git_busy.get_untracked().is_some() { return; }
    ctx.project.git_busy.set(Some(GitOp::Setup));
    spawn_local(async move {
        match invoke::git_init().await {
            Ok(_) => ctx.notify_t("git_inited", ""),
            Err(e) => report(ctx, "git_init_error", &e),
        }
        refresh(ctx).await;
        ctx.project.git_busy.set(None);
    });
}

/// Give the project's repository the remote `origin` at `url`.
pub fn add_remote(ctx: AppCtx, url: String) {
    if !git_ready(ctx) || ctx.project.git_busy.get_untracked().is_some() { return; }
    ctx.project.git_busy.set(Some(GitOp::Setup));
    spawn_local(async move {
        match invoke::git_add_remote(&url).await {
            Ok(_) => ctx.notify_t("git_remote_added", &url),
            Err(e) => report(ctx, "git_remote_error", &e),
        }
        refresh(ctx).await;
        ctx.project.git_busy.set(None);
    });
}

/// Switch to the branch `name` (with `create`, a new one), the pages saved
/// first; the pages that change on disk are read again by the watcher.
pub fn switch_branch(ctx: AppCtx, name: String, create: bool) {
    run(ctx, GitOp::Setup, move || async move {
        match invoke::git_switch(&name, create).await {
            Ok(_) => ctx.notify_t("git_switched", &name),
            Err(e) => report(ctx, "git_switch_error", &e),
        }
        refresh(ctx).await;
    });
}

/// Open the files changed since the last commit, and what changed in each, the pages saved
/// first; on the file of the page shown, if there is one.
pub fn open_diff(ctx: AppCtx) {
    if !git_ready(ctx) { return; }
    let page = ctx.work.active_tab_any().filter(|t| !t.is_special()).map(|t| t.path);
    spawn_local(async move {
        if !actions::save_dirty_tabs(ctx).await { return; }
        if let Some(page) = page {
            let change = invoke::git_page_change(&page).await.ok().flatten();
            ctx.ui.diff_file.set(change.map(|c| c.path));
        }
        actions::open_special(ctx, crate::state::Special::Changes);
        // Already open: read again
        refresh(ctx).await;
    });
}

// ─── History of a page ───────────────────────────────────────────────────────

/// Open the history of `file`.
pub fn open_history(ctx: AppCtx, file: FileEntry) {
    if git_ready(ctx) {
        ctx.ui.git_history.set(Some(file));
        actions::open_special(ctx, crate::state::Special::History);
    }
}

/// Open the history of the page shown; said when there is none.
pub fn open_active_history(ctx: AppCtx) {
    if !git_ready(ctx) { return; }
    match ctx.work.active_tab_data() {
        Some(tab) => open_history(ctx, FileEntry { name: tab.name, path: tab.path, ..Default::default() }),
        None => ctx.notify_t("git_history_no_page", ""),
    }
}

/// The history of the pages can be shown (tracked): the extension is on and
/// the project is a repository.
pub fn history_available(ctx: AppCtx) -> bool {
    ctx.pref(|p| p.git_ext)
        && !ctx.project.preference.get()
        && ctx.project.git.with(|g| g.as_ref().is_some_and(|g| g.repo))
}

/// Make `content` (an older version) the text of the page `file`: in its tab when
/// open (undone with the editor's undo), else written to disk, then opened.
pub fn restore(ctx: AppCtx, file: FileEntry, content: String) {
    let open = ctx.work.tabs.with_untracked(|tabs| tabs.iter().position(|t| t.path == file.path));
    if let Some(idx) = open {
        let tab = ctx.work.tabs.with_untracked(|tabs| tabs[idx].clone());
        let now = js_sys::Date::now();
        tab.content.with_untracked(|old| tab.history.update_value(|h| h.record(old, &content, now)));
        tab.content.set(content);
        // Marked unsaved, then auto-saved if enabled
        tab.dirty.set(true);
        ctx.work.active_tab.set(Some(idx));
        ctx.notify_t("git_restored", &file.name);
        return;
    }
    spawn_local(async move {
        match invoke::write_file(&file.path, &content).await {
            Ok(()) => {
                ctx.page_written(&file.path, &content);
                ctx.notify_t("git_restored", &file.name);
                actions::open_file(ctx, file, None);
            }
            Err(e) => ctx.error("error", &e),
        }
    });
}

mod merge;
pub use merge::*;
mod conflicts;
pub use conflicts::*;
mod revert;
pub use revert::*;

#[cfg(test)]
mod tests;
