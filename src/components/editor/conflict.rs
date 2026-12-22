//! The bar over a page holding git conflict blocks (after a merge): how many are
//! left, and the block of the caret (else the next one) resolved by keeping this
//! branch's text, the other's, or both.

use leptos::prelude::*;

use super::{keys::page_edit, pane::Pane};
use crate::{i18n::t, keybindings::EditorAction};

pub fn bar(pane: Pane) -> impl IntoView {
    let ctx = pane.ctx;
    let left = Memo::new(move |_| pane.content.with(|c| orgamnesia_core::conflict::count(c)));
    // Each in the colour of the side it keeps (`side-ours`, `side-theirs`)
    let button = move |action: EditorAction, id: &'static str, key: &'static str| view! {
        <button class=format!("find-btn find-text-btn {id}") title=move || ctx.with_shortcut(key, id)
            on:click=move |_| if let Some(el) = pane.area.get_untracked() { page_edit(pane, &el, action) }>
            {move || t(key, ctx.lang.get())}
        </button>
    };
    move || (left.get() > 0).then(|| view! {
        // The textarea keeps the focus and its caret
        <div class="find-bar conflict-bar" role="toolbar" on:mousedown=|e: web_sys::MouseEvent| e.prevent_default()>
            <div class="find-row">
                <span class="conflict-bar-count">{move || format!("⚠ {} {}", left.get(), t("git_conflicts_left", ctx.lang.get()))}</span>
                {button(EditorAction::ConflictOurs, "conflict_ours", "shortcut_conflict_ours")}
                {button(EditorAction::ConflictTheirs, "conflict_theirs", "shortcut_conflict_theirs")}
                {button(EditorAction::ConflictBoth, "conflict_both", "shortcut_conflict_both")}
            </div>
        </div>
    })
}
