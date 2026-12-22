//! Conflicts on the interface side, resolved without a terminal: the next file
//! in conflict opened (a page, resolved with its bar; a file in conflict as a
//! whole, the choice of a side asked), a pull or a rebase stopped on conflicts,
//! and the changes left in git's stash put back or thrown away.

use leptos::prelude::*;
use orgamnesia_core::ConflictChoice;
use wasm_bindgen_futures::spawn_local;

use super::{git_ready, refresh, report, run};
use crate::{actions, i18n::t, invoke, state::{AppCtx, GitOp}};

/// The files in conflict, in order: those of the project, then those resolved as
/// a whole outside it.
fn conflicts(ctx: AppCtx) -> (Vec<String>, Vec<String>) {
    ctx.project.git.with_untracked(|g| {
        let Some(g) = g else { return (vec![], vec![]) };
        let mut all = g.conflict_files.clone();
        all.extend(g.conflict_whole.iter().filter(|f| !g.conflict_files.contains(f)).cloned());
        (all, g.conflict_whole.clone())
    })
}

/// Open the `n`-th file in conflict (cycling through them). A page opens with the
/// cursor on its first conflict marker: saved without its markers, it is marked
/// resolved (by the backend, as the page changes on disk) and the count goes
/// down. A file in conflict as a whole (deleted on one side, not text) asks
/// which side to keep.
pub fn open_conflict(ctx: AppCtx, n: usize) {
    open_conflict_saying(ctx, n, "git_conflict_help");
}

/// Open the next file in conflict, from the first (the shortcut); said when
/// there is none.
pub fn open_next_conflict(ctx: AppCtx) {
    if !git_ready(ctx) { return; }
    if ctx.project.git.with_untracked(|g| g.as_ref().is_none_or(|g| g.conflicts == 0)) {
        ctx.notify_t("git_no_conflict", "");
        return;
    }
    let n = ctx.ui.git_conflict_next.get_value();
    ctx.ui.git_conflict_next.set_value(n + 1);
    open_conflict(ctx, n);
}

/// `open_conflict`, `help` said in the status bar.
fn open_conflict_saying(ctx: AppCtx, n: usize, help: &'static str) {
    let (files, whole) = conflicts(ctx);
    if files.is_empty() {
        ctx.notify_t("git_conflict_outside", "");
        return;
    }
    let path = files[n % files.len()].clone();
    if whole.contains(&path) {
        ctx.notify_t(help, "");
        ctx.ui.git_whole.set(Some(path));
        return;
    }
    let Some(file) = ctx.project.files.with_untracked(|fs| fs.iter().find(|f| f.path == path).cloned()) else {
        // A page not listed (in the trash, a folder left aside): a side kept as a whole
        ctx.notify_t(help, "");
        ctx.ui.git_whole.set(Some(path));
        return;
    };
    spawn_local(async move {
        // The open tab's text, else the page on disk
        let text = match ctx.work.tabs.with_untracked(|tabs| tabs.iter().find(|t| t.path == file.path).map(|t| t.content.get_untracked())) {
            Some(text) => text,
            None => invoke::read_file(&file.path).await.unwrap_or_default(),
        };
        let line = text.lines().position(|l| l.starts_with("<<<<<<<")).unwrap_or(0);
        ctx.notify_t(help, "");
        actions::open_file(ctx, file, Some(crate::state::Goto::Line(line)));
    });
}

/// After a git command failed: when it left files in conflict (a pull merging
/// the remote branch, a rebase continued), the first is opened, `help` said.
/// Whether it did.
pub async fn stopped_on_conflicts(ctx: AppCtx, help: &'static str) -> bool {
    refresh(ctx).await;
    if !ctx.project.git.with_untracked(|g| g.as_ref().is_some_and(|g| g.conflicts > 0)) { return false; }
    open_conflict_saying(ctx, 0, help);
    true
}

/// Keep a side of the file in conflict as a whole asked about, or delete it; the
/// next file in conflict then opened, if any.
pub fn resolve_whole(ctx: AppCtx, choice: ConflictChoice) {
    let Some(file) = ctx.ui.git_whole.get_untracked() else { return };
    ctx.ui.git_whole.set(None);
    run(ctx, GitOp::Setup, move || async move {
        match invoke::git_resolve_whole(&file, choice).await {
            Ok(_) => {
                ctx.notify_t("git_whole_resolved", file.rsplit(['/', '\\']).next().unwrap_or(&file));
                refresh(ctx).await;
                if ctx.project.git.with_untracked(|g| g.as_ref().is_some_and(|g| g.conflicts > 0)) { open_conflict(ctx, 0); }
            }
            Err(e) => report(ctx, "git_whole_error", &e),
        }
    });
}

/// Put back the changes left in the stash; in conflict with the pages, the first
/// one is opened.
pub fn stash_pop(ctx: AppCtx) {
    if !git_ready(ctx) { return; }
    if ctx.project.git.with_untracked(|g| g.as_ref().is_none_or(|g| g.stashes == 0)) {
        ctx.notify_t("git_no_stash", "");
        return;
    }
    run(ctx, GitOp::Setup, move || async move {
        match invoke::git_stash_pop().await {
            Ok(true) => { ctx.notify_t("git_stash_popped", ""); refresh(ctx).await; }
            Ok(false) => { stopped_on_conflicts(ctx, "git_stash_conflicts").await; }
            Err(e) => { report(ctx, "git_stash_error", &e); refresh(ctx).await; }
        }
    });
}

/// Throw away the changes left in the stash (asked first).
pub fn stash_drop(ctx: AppCtx) {
    if !git_ready(ctx) { return; }
    if ctx.project.git.with_untracked(|g| g.as_ref().is_none_or(|g| g.stashes == 0)) {
        ctx.notify_t("git_no_stash", "");
        return;
    }
    let msg = t("git_stash_drop_confirm", ctx.lang.get_untracked()).to_string();
    ctx.ask_confirm_danger(msg, "git_stash_drop", move || run(ctx, GitOp::Setup, move || async move {
        match invoke::git_stash_drop().await {
            Ok(_) => ctx.notify_t("git_stash_dropped", ""),
            Err(e) => report(ctx, "git_stash_error", &e),
        }
        refresh(ctx).await;
    }));
}
