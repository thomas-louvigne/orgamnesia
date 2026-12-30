//! A change since the last commit taken back from the git diff: a block, or a
//! whole file, with its undo.

use leptos::prelude::GetUntracked;

use super::{refresh, report, run};
use crate::{actions, i18n::t, invoke, state::{AppCtx, GitOp}};

/// Take back `patch`, a change of the file `name`, on disk and in its tab; the
/// status bar offers to undo.
pub fn take_back(ctx: AppCtx, name: String, patch: String) {
    apply(ctx, name, patch, true);
}

fn apply(ctx: AppCtx, name: String, patch: String, reverse: bool) {
    run(ctx, GitOp::Setup, move || async move {
        match invoke::git_apply(&patch, reverse).await {
            Ok(_) => {
                actions::reload_clean_tabs(ctx).await;
                ctx.bump_links();
                if reverse {
                    let msg = format!("{} {name}", t("git_taken_back", ctx.lang.get_untracked()));
                    ctx.notify_undo(msg, move || apply(ctx, name.clone(), patch.clone(), false));
                } else {
                    ctx.notify_t("git_put_again", &name);
                }
            }
            Err(e) => report(ctx, "git_take_back_error", &e),
        }
        refresh(ctx).await;
    });
}
