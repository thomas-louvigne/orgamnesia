//! Branches on the interface side: the page comparing a branch with this one
//! opened, a branch merged in (its conflicts then opened, to resolve in the
//! pages), a merge given up.

use leptos::prelude::*;

use super::{git_ready, hint, open_conflict, refresh, report, run};
use crate::{i18n::t, invoke, state::{AppCtx, GitOp}};

/// Open the page of the branches: one compared with this one, and merged in.
pub fn open_branches(ctx: AppCtx) {
    if git_ready(ctx) && ctx.project.git_busy.get_untracked().is_none() {
        crate::actions::open_special(ctx, crate::state::Special::Branches);
    }
}

/// Merge the branch `name` into this one, the pages saved first. Stopped on
/// conflicts: the first page in conflict is opened, to resolve with its bar.
pub fn merge(ctx: AppCtx, name: String) {
    run(ctx, GitOp::Setup, move || async move {
        let result = invoke::git_merge(&name).await;
        refresh(ctx).await;
        match result {
            Ok(true) => ctx.notify_t("git_merged", &name),
            Ok(false) => open_conflict(ctx, 0),
            Err(e) => {
                report(ctx, "git_merge_error", &e);
                if hint(&e) == Some("git_hint_identity") { crate::actions::open_special(ctx, crate::state::Special::Identity); }
            }
        }
    });
}

/// Give up the merge in progress (asked first): the pages as before it.
pub fn merge_abort(ctx: AppCtx) {
    if !git_ready(ctx) { return; }
    if !ctx.project.git.with_untracked(|g| g.as_ref().is_some_and(|g| g.merging)) {
        ctx.notify_t("git_no_merge", "");
        return;
    }
    let msg = t("git_abort_confirm", ctx.lang.get_untracked()).to_string();
    ctx.ask_confirm_danger(msg, "git_abort", move || run(ctx, GitOp::Setup, move || async move {
        match invoke::git_merge_abort().await {
            Ok(_) => ctx.notify_t("git_aborted", ""),
            Err(e) => report(ctx, "git_abort_error", &e),
        }
        refresh(ctx).await;
    }));
}
