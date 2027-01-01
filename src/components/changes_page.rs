//! The git diff of the project, in the main area: the files changed since the
//! last commit, and what changed in the one chosen, side by side: each block, or
//! the file, goes back to the older version or is kept (then folded). A click on a
//! line of the new text edits the page there.

use std::collections::HashSet;

use leptos::prelude::*;
use orgamnesia_core::{diff::{hunks, side_by_side, Hunk}, GitChangeKind};
use wasm_bindgen_futures::spawn_local;

use crate::{
    git,
    i18n::t,
    invoke,
    state::{AppCtx, GitChange, Special},
};

use super::{diff, panel};

#[component]
pub fn ChangesPage() -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let lang = move || ctx.lang.get();
    let close = move || crate::actions::close_special(ctx, Special::Changes);
    let root = NodeRef::<leptos::html::Div>::new();
    panel::opened(root);

    // None while git is read; both read again when the git state moves
    let changes = RwSignal::new(None::<Result<Vec<GitChange>, String>>);
    Effect::new(move |_| {
        ctx.project.git.track();
        spawn_local(async move {
            let got = Some(invoke::git_changes().await);
            if changes.try_with_untracked(|c| *c != got) == Some(true) { changes.set(got); }
        });
    });
    // The file picked, or that of the page this was asked from; the first one when it doesn't differ
    let picked = ctx.ui.diff_file;
    let current = move || changes.with(|c| {
        let list = c.as_ref()?.as_ref().ok()?;
        picked.with(|p| list.iter().find(|c| Some(&c.path) == p.as_ref())).or(list.first()).cloned()
    });
    // What changed in a file, with its path
    let shown = RwSignal::new(None::<(String, Result<String, String>)>);
    // The full path of a file, with its path in the repository
    let found = RwSignal::new(None::<(String, String)>);
    let seq = StoredValue::new(0u32);
    Effect::new(move |_| {
        ctx.project.git.track();
        let Some(c) = current() else { return };
        let n = seq.get_value() + 1;
        seq.set_value(n);
        spawn_local(async move {
            let got = invoke::git_diff(&c.path, c.old_path.as_deref()).await;
            let full = invoke::git_full_path(&c.path).await.ok().flatten();
            // Only the answer to the last question counts; the same one keeps the scrolling
            if seq.try_get_value() != Some(n) { return; }
            found.set(full.map(|f| (c.path.clone(), f)));
            let got = Some((c.path, got));
            if shown.with_untracked(|s| *s != got) { shown.set(got); }
        });
    });

    // The change shown, once read, and its blocks
    let ready = Memo::new(move |_| {
        let c = current()?;
        shown.with(|s| match s {
            Some((p, Ok(text))) if *p == c.path => Some((c.clone(), text.clone())),
            _ => None,
        })
    });
    let blocks = Memo::new(move |_| ready.with(|r| r.as_ref().map(|(_, text)| hunks(text)).unwrap_or_default()));
    // The blocks kept: seen, folded; nothing changes in the file
    let kept = RwSignal::new(HashSet::<(String, String)>::new());
    let key = move |h: &Hunk| (ready.with_untracked(|r| r.as_ref().map(|(c, _)| c.path.clone()).unwrap_or_default()), h.lines.clone());
    let back = move |path: &str, patch: String| {
        git::take_back(ctx, path.to_string(), patch);
        // The button goes with its block: the keyboard stays in the screen
        if let Some(r) = root.get_untracked() { let _ = r.focus(); }
    };
    // Another file: from its top
    let sheet = NodeRef::<leptos::html::Div>::new();
    let path = Memo::new(move |_| current().map(|c| c.path));
    Effect::new(move |_| {
        path.track();
        if let Some(s) = sheet.get() { s.set_scroll_top(0); }
    });

    // The page of the file shown, when it is one of the project's
    let page = Memo::new(move |_| {
        let (of, full) = found.get()?;
        if path.get()? != of { return None; }
        ctx.project.files.with(|fs| fs.iter().find(|f| f.path == full).cloned())
    });
    let edit = Callback::new(move |line: usize| if let Some(file) = page.get_untracked() { crate::actions::edit_line(ctx, file, line); });
    let on_line = move || page.with(Option::is_some).then(|| (edit, t("git_edit_line", lang())));

    let block = move |n: usize, count: usize, h: Hunk| {
        let id = key(&h);
        let (id_toggle, patch) = (id.clone(), h.patch.clone());
        let is_kept = Memo::new(move |_| kept.with(|k| k.contains(&id)));
        let toggle = move |_| kept.update(|k| if !k.remove(&id_toggle) { k.insert(id_toggle.clone()); });
        let rows: Vec<_> = side_by_side(&h.patch).into_iter().skip(1).collect();
        view! {
            <div class="diff-span diff-block" class:kept=move || is_kept.get()>
                <h4>{move || format!("{} {n}/{count} · {} {}", t("git_block", lang()), t("git_block_line", lang()), h.line)}</h4>
                <Show when=move || !is_kept.get()>
                    {
                        let patch = patch.clone();
                        view! {
                            <button class="btn-secondary btn-pick-danger" title=move || t("git_block_old_tip", lang())
                                on:click=move |_| if let Some((c, _)) = ready.get_untracked() { back(&c.path, patch.clone()); }>
                                {move || format!("↶ {}", t("git_block_old", lang()))}
                            </button>
                        }
                    }
                </Show>
                <button class="btn-secondary" title=move || t("git_block_new_tip", lang())
                    aria-pressed=move || is_kept.get().to_string() on:click=toggle>
                    {move || format!("✓ {}", t(if is_kept.get() { "git_block_kept" } else { "git_block_new" }, lang()))}
                </button>
            </div>
            {move || (!is_kept.get()).then(|| diff::side_rows(rows.clone(), on_line()))}
        }
    };
    let kind_name = move |c: &GitChange| t(git::kind_key(c.kind), lang()).trim_end_matches([':', ' ']).to_string();
    let kind_class = |c: &GitChange| format!("history-meta commit-{:?}", c.kind).to_lowercase();
    // A new file has no older version, a renamed one goes back block by block
    let whole = move || ready.with(|r| r.as_ref().is_some_and(|(c, text)|
        matches!(c.kind, GitChangeKind::Modified | GitChangeKind::Deleted) && text.lines().any(|l| l.starts_with("@@ "))));
    let all_kept = move || blocks.with(|b| kept.with(|k| b.iter().all(|h| k.contains(&key(h)))));

    view! {
        <div node_ref=root class="main-panel" tabindex="-1" role="region" aria-label=move || t("git_diff", lang())
            on:keydown=move |e: web_sys::KeyboardEvent| if e.key() == "Escape" && ctx.ui.confirm.with_untracked(Option::is_none) { close(); }>
            <div class="modal-header">
                <h2>{move || t("git_diff", lang())}</h2>
                <button class="btn-close" aria-label=move || t("close", lang()) on:click=move |_| close()>"×"</button>
            </div>
            <div class="modal-body history-body">
                {move || match changes.get() {
                    None => view! { <p class="setting-hint">{t("git_reading", lang())}</p> }.into_any(),
                    Some(Err(e)) => view! { <p class="setting-hint">{e}</p> }.into_any(),
                    Some(Ok(list)) if list.is_empty() => view! { <p class="setting-hint">{t("git_nothing_to_commit", lang())}</p> }.into_any(),
                    Some(Ok(list)) => view! {
                        <div class="history-view">
                            <h3 class="diff-title">{format!("{} ({})", t("git_files_changed", lang()), list.len())}</h3>
                            <ul class="history-list" role="listbox" aria-label=move || t("git_files_changed", lang())>
                                {list.into_iter().map(|c| {
                                    let pick = c.path.clone();
                                    let of = c.path.clone();
                                    let active = Memo::new(move |_| path.with(|p| p.as_ref() == Some(&of)));
                                    view! {
                                        <li class=move || if active.get() { "history-item list-item active" } else { "history-item list-item" }
                                            role="option" tabindex="0" title=c.path.clone()
                                            aria-selected=move || active.get().to_string()
                                            on:keydown=crate::a11y::list_item_keys
                                            on:click=move |_| picked.set(Some(pick.clone()))>
                                            <span class="history-subject">{c.path.clone()}</span>
                                            <span class=kind_class(&c)>{kind_name(&c)}</span>
                                        </li>
                                    }
                                }).collect_view()}
                            </ul>
                        </div>
                        <div class="history-view">
                            <h3 class="diff-title">
                                {move || current().map(|c| view! {
                                    <span class="history-subject" title=c.path.clone()>{c.path.clone()}</span>
                                    <span class=kind_class(&c)>{kind_name(&c)}</span>
                                })}
                            </h3>
                            <div node_ref=sheet class="diff-view diff-split">
                                <div class="diff-side">{move || t("git_side_old", lang())}</div>
                                <div class="diff-side">{move || t("git_side_new", lang())}</div>
                                {move || {
                                    let hint = |s: String| view! { <p class="setting-hint diff-span">{s}</p> }.into_any();
                                    if let Some((_, text)) = ready.get() {
                                        let list = blocks.get();
                                        if list.is_empty() { return diff::side_rows(side_by_side(&text), on_line()).into_any(); }
                                        let count = list.len();
                                        return list.into_iter().enumerate().map(|(i, h)| block(i + 1, count, h)).collect_view().into_any();
                                    }
                                    match shown.get() {
                                        Some((p, Err(e))) if Some(&p) == path.get().as_ref() => hint(e),
                                        _ => hint(t("git_reading", lang()).to_string()),
                                    }
                                }}
                            </div>
                        </div>
                    }.into_any(),
                }}
            </div>
            <div class="modal-footer">
                <button class="btn-secondary" on:click=move |_| close()>{move || t("close", lang())}</button>
                <button class="btn-secondary" prop:disabled=move || page.with(Option::is_none)
                    title=move || if page.with(Option::is_none) { t("git_edit_none", lang()) } else { "" }
                    on:click=move |_| edit.run(blocks.with_untracked(|b| b.first().map_or(0, |h| h.line.saturating_sub(1))))>
                    {move || format!("✎ {}", t("git_edit_page", lang()))}
                </button>
                <button class="btn-secondary btn-pick-danger" prop:disabled=move || !whole()
                    title=move || t(if whole() { "git_block_old_tip" } else { "git_file_no_old" }, lang())
                    on:click=move |_| if let Some((c, text)) = ready.get_untracked() { back(&c.path, text); }>
                    {move || format!("↶ {}", t("git_file_old", lang()))}
                </button>
                <button class="btn-primary" prop:disabled=all_kept title=move || t("git_block_new_tip", lang())
                    on:click=move |_| kept.update(|k| k.extend(blocks.get_untracked().iter().map(key)))>
                    {move || format!("✓ {}", t("git_file_new", lang()))}
                </button>
            </div>
        </div>
    }
}
