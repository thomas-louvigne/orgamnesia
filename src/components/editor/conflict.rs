//! The bar over a page holding git conflict blocks (after a merge): how many are
//! left, and the block of the caret (else the next one) resolved by keeping this
//! branch's text, the other's, or both.

use leptos::prelude::*;

use super::{keys::page_edit, pane::Pane};
use crate::{i18n::t, keybindings::EditorAction};

pub fn bar(pane: Pane) -> impl IntoView {
    let ctx = pane.ctx;
    let left = Memo::new(move |_| pane.content.with(|c| orgamnesia_core::conflict::count(c)));
    // The last one resolved here: what comes next is said, until the merge is committed
    let resolved = RwSignal::new(false);
    Effect::new(move |before: Option<usize>| {
        let now = left.get();
        if now > 0 { resolved.set(false) } else if before.is_some_and(|b| b > 0) { resolved.set(true) }
        now
    });
    let path = pane.path;
    let next = move || {
        let lang = ctx.lang.get();
        let (merging, others) = ctx.project.git.with(|g| g.as_ref().map_or((false, false), |g| {
            let here = path.with_value(Clone::clone);
            (g.merging || g.rebasing, g.conflict_files.iter().chain(&g.conflict_whole).any(|f| *f != here))
        }));
        (merging && resolved.get()).then(|| view! {
            <div class="find-bar conflict-bar resolved" role="status" on:mousedown=|e: web_sys::MouseEvent| e.prevent_default()>
                <div class="find-row">
                    <span class="conflict-bar-count">{t(if others { "conflict_page_done" } else { "conflict_all_done" }, lang)}</span>
                    <button class="find-btn find-text-btn" on:click=move |_| if others { crate::git::open_next_conflict(ctx) } else { crate::git::open_commit(ctx) }>
                        {t(if others { "conflict_next_file" } else { "conflict_commit" }, lang)}
                    </button>
                </div>
            </div>
        })
    };
    // Each in the colour of the side it keeps (`side-ours`, `side-theirs`)
    let button = move |action: EditorAction, id: &'static str, key: &'static str, short: &'static str| view! {
        <button class=format!("find-btn find-text-btn {id}") title=move || ctx.with_shortcut(key, id)
            on:click=move |_| if let Some(el) = pane.area.get_untracked() { page_edit(pane, &el, action) }>
            {move || t(short, ctx.lang.get())}
        </button>
    };
    let choices = move || (left.get() > 0).then(|| view! {
        // The textarea keeps the focus and its caret
        <div class="find-bar conflict-bar" role="toolbar" on:mousedown=|e: web_sys::MouseEvent| e.prevent_default()>
            <div class="find-row">
                <span class="conflict-bar-count">{move || match left.get() {
                    1 => format!("⚠ {}", t("git_conflict_left", ctx.lang.get())),
                    n => format!("⚠ {n} {}", t("git_conflicts_left", ctx.lang.get())),
                }}</span>
                {button(EditorAction::ConflictOurs, "conflict_ours", "shortcut_conflict_ours", "conflict_keep_ours")}
                {button(EditorAction::ConflictTheirs, "conflict_theirs", "shortcut_conflict_theirs", "conflict_keep_theirs")}
                {button(EditorAction::ConflictBoth, "conflict_both", "shortcut_conflict_both", "conflict_keep_both")}
            </div>
        </div>
    });
    view! { {choices} {next} }
}
