//! A diff of the git extension shown: unified (its lines coloured by what they
//! are) or side by side (`orgamnesia_core::diff`), as the switch of its page says.

use leptos::prelude::*;
use orgamnesia_core::diff::{side_by_side, RowKind};

use crate::{i18n::t, state::AppCtx};

/// Git's lines before the first change of a file, left out.
const HEADERS: &[&str] = &["diff --git", "index ", "--- ", "+++ ", "new file mode", "deleted file mode", "similarity index", "rename from", "rename to"];

/// A unified diff, its lines colored by what they are; git's headers left out.
pub fn diff_view(text: &str) -> impl IntoView + use<> {
    let lines: Vec<(&'static str, String)> = text.lines()
        .filter(|l| !HEADERS.iter().any(|h| l.starts_with(h)))
        .map(|l| {
            let class = match l.chars().next() {
                Some('+') => "diff-line diff-add",
                Some('-') => "diff-line diff-del",
                Some('@') => "diff-line diff-hunk",
                _ => "diff-line",
            };
            (class, l.to_string())
        })
        .collect();
    view! {
        <pre class="diff-view">
            {lines.into_iter().map(|(class, l)| view! { <div class=class>{l}</div> }).collect_view()}
        </pre>
    }
}

/// The same diff side by side: the old text on the left, the new on the right.
pub fn side_view(text: &str) -> impl IntoView + use<> {
    let cell = |s: Option<String>, class: &'static str| view! { <div class=class>{s.unwrap_or_default()}</div> };
    view! {
        <div class="diff-view diff-split">
            {side_by_side(text).into_iter().map(|r| {
                let (left, right) = match r.kind {
                    RowKind::Same => ("diff-line", "diff-line"),
                    RowKind::Changed => ("diff-line diff-del", "diff-line diff-add"),
                    RowKind::Removed => ("diff-line diff-del", "diff-line diff-none"),
                    RowKind::Added => ("diff-line diff-none", "diff-line diff-add"),
                    RowKind::Hunk => ("diff-line diff-hunk diff-span", ""),
                };
                if r.kind == RowKind::Hunk {
                    cell(r.left, left).into_any()
                } else {
                    view! { {cell(r.left, left)}{cell(r.right, right)} }.into_any()
                }
            }).collect_view()}
        </div>
    }
}

/// `text` shown unified or side by side, as chosen (`DiffSwitch`).
pub fn shown(ctx: AppCtx, text: &str) -> AnyView {
    if ctx.ui.diff_split.get() { side_view(text).into_any() } else { diff_view(text).into_any() }
}

/// The choice between a unified diff and one side by side, for every diff shown.
#[component]
pub fn DiffSwitch() -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let lang = move || ctx.lang.get();
    let split = ctx.ui.diff_split;
    let button = move |side: bool, key: &'static str| view! {
        <button class=move || if split.get() == side { "btn-secondary active" } else { "btn-secondary" }
            aria-pressed=move || (split.get() == side).to_string()
            on:click=move |_| split.set(side)>{move || t(key, lang())}</button>
    };
    view! {
        <div class="history-switch" role="group" aria-label=move || t("git_diff_layout", lang())>
            {button(false, "git_diff_unified")}
            {button(true, "git_diff_split")}
        </div>
    }
}
