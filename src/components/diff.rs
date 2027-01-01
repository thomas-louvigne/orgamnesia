//! A diff of the git extension shown: unified (its lines coloured by what they
//! are) or side by side (`orgamnesia_core::diff`), as the switch of its page says;
//! a file's changes in their own tab, beside the list they come from.

use leptos::prelude::*;
use orgamnesia_core::diff::{new_lines, side_by_side, Row, RowKind};

use crate::{i18n::t, state::{AppCtx, Special}};

/// Git's lines before the first change of a file, left out.
const HEADERS: &[&str] = &["diff --git", "index ", "--- ", "+++ ", "new file mode", "deleted file mode", "similarity index", "rename from", "rename to"];

/// A unified diff, its lines colored by what they are; git's headers left out.
pub fn diff_view(text: &str, on_line: Option<OnLine>) -> impl IntoView + use<> {
    let lines: Vec<(&'static str, String, Option<usize>)> = text.lines().zip(new_lines(text))
        .filter(|(l, _)| !HEADERS.iter().any(|h| l.starts_with(h)))
        .map(|(l, line)| {
            let class = match l.chars().next() {
                Some('+') => "diff-line diff-add",
                Some('-') => "diff-line diff-del",
                Some('@') => "diff-line diff-hunk",
                _ => "diff-line",
            };
            (class, l.to_string(), line)
        })
        .collect();
    view! {
        <pre class="diff-view">
            {lines.into_iter().map(|(class, l, line)| cell(l, class, line, on_line)).collect_view()}
        </pre>
    }
}

/// The same diff side by side: the old text on the left, the new on the right.
pub fn side_view(text: &str, on_line: Option<OnLine>) -> impl IntoView + use<> {
    view! { <div class="diff-view diff-split">{side_rows(side_by_side(text), on_line)}</div> }
}

/// What a click on a line of the new text does, given the line (from 0), and its tooltip.
pub type OnLine = (Callback<usize>, &'static str);

/// Some text is selected: the click ends a selection, to copy.
fn selecting() -> bool {
    web_sys::window().and_then(|w| w.get_selection().ok().flatten()).is_some_and(|s| !s.is_collapsed())
}

/// A line of a diff; clickable with `on_line` when it is in the new text, at `line`.
fn cell(text: String, class: &'static str, line: Option<usize>, on_line: Option<OnLine>) -> AnyView {
    match (on_line, line) {
        (Some((open, tip)), Some(line)) => view! {
            <div class=format!("{class} diff-open") title=tip
                on:click=move |_| if !selecting() { open.run(line); }>{text}</div>
        }.into_any(),
        _ => view! { <div class=class>{text}</div> }.into_any(),
    }
}

/// The cells of `rows`, two a row; those of the new text clickable with `on_line`.
pub fn side_rows(rows: Vec<Row>, on_line: Option<OnLine>) -> impl IntoView + use<> {
    rows.into_iter().map(|r| {
        let (left, right) = match r.kind {
            RowKind::Same => ("diff-line", "diff-line"),
            RowKind::Changed => ("diff-line diff-del", "diff-line diff-add"),
            RowKind::Removed => ("diff-line diff-del", "diff-line diff-none"),
            RowKind::Added => ("diff-line diff-none", "diff-line diff-add"),
            RowKind::Hunk => ("diff-line diff-hunk diff-span", ""),
        };
        if r.kind == RowKind::Hunk {
            cell(r.left.unwrap_or_default(), left, None, None)
        } else {
            view! {
                {cell(r.left.unwrap_or_default(), left, None, None)}
                {cell(r.right.unwrap_or_default(), right, r.line, on_line)}
            }.into_any()
        }
    }).collect_view()
}

/// `text` shown unified or side by side, as chosen (`DiffSwitch`).
pub fn shown(ctx: AppCtx, text: &str, on_line: Option<OnLine>) -> AnyView {
    if ctx.ui.diff_split.get() { side_view(text, on_line).into_any() } else { diff_view(text, on_line).into_any() }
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

/// Show the changes of `title`, read by `read`, in their tab beside the screen
/// they come from.
pub fn open(ctx: AppCtx, title: String, read: impl std::future::Future<Output = Result<String, String>> + 'static) {
    ctx.ui.diff.set(Some((title.clone(), None)));
    crate::actions::open_special_beside(ctx, Special::Diff);
    wasm_bindgen_futures::spawn_local(async move {
        let got = read.await;
        // Only if they are still the ones asked for
        ctx.ui.diff.update(|d| if let Some((shown, text)) = d && *shown == title { *text = Some(got); });
    });
}

/// What changed in a file since the last commit, in its tab.
pub fn open_change(ctx: AppCtx, c: orgamnesia_core::GitChange) {
    open(ctx, c.path.clone(), async move { crate::invoke::git_diff(&c.path, c.old_path.as_deref()).await });
}

/// The tab of the changes of a file.
#[component]
pub fn DiffPage() -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let lang = move || ctx.lang.get();
    let close = move || {
        crate::actions::close_special(ctx, Special::Diff);
        ctx.ui.diff.set(None);
    };
    let title = move || ctx.ui.diff.with(|d| d.as_ref().map(|(t, _)| t.clone()).unwrap_or_default());
    view! {
        <div class="main-panel" tabindex="-1" role="region" aria-label=title
            on:keydown=move |e: web_sys::KeyboardEvent| if e.key() == "Escape" { close(); }>
            <div class="modal-header">
                <h2>{title}</h2>
                <button class="btn-close" aria-label=move || t("close", lang()) on:click=move |_| close()>"×"</button>
            </div>
            <div class="modal-body">
                {move || match ctx.ui.diff.with(|d| d.as_ref().map(|(_, text)| text.clone())).flatten() {
                    None => view! { <p class="setting-hint">{t("git_reading", lang())}</p> }.into_any(),
                    Some(Err(e)) => view! { <p class="setting-hint">{e}</p> }.into_any(),
                    Some(Ok(text)) => view! { <DiffSwitch />{shown(ctx, &text, None)} }.into_any(),
                }}
            </div>
        </div>
    }
}
