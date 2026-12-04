//! The branches of the git extension, in the main area: one picked (or the
//! remote branch of this one) compared with this one, file by file with what
//! differs in each, then merged in.

use leptos::{ev, prelude::*};
use wasm_bindgen_futures::spawn_local;

use crate::{
    components::diff::{shown, DiffSwitch},
    git,
    i18n::t,
    invoke,
    state::{AppCtx, GitChange},
};

use super::panel;

/// The remote branch of the current one, for git.
const UPSTREAM: &str = "@{u}";

#[component]
pub fn BranchPage() -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let lang = move || ctx.lang.get();
    let close = move || ctx.ui.show_branches.set(false);
    let root = NodeRef::<leptos::html::Div>::new();
    panel::opened(ctx, root, close);
    let current = move || ctx.project.git.with(|g| g.as_ref().and_then(|g| g.branch.clone())).unwrap_or_default();
    let upstream = ctx.project.git.with_untracked(|g| g.as_ref().is_some_and(|g| g.upstream));

    // The branches but this one; the remote one of this one first
    let names = RwSignal::new(Vec::<String>::new());
    let picked = RwSignal::new(None::<String>);
    spawn_local(async move {
        let here = current();
        let mut list: Vec<String> = invoke::git_branches().await.unwrap_or_default().into_iter().filter(|b| *b != here).collect();
        if upstream { list.insert(0, UPSTREAM.into()); }
        let _ = picked.try_set(list.first().cloned());
        let _ = names.try_set(list);
    });
    // What differs (None while read), the file whose diff is shown and it
    let changes = RwSignal::new(None::<Result<Vec<GitChange>, String>>);
    let open_diff = RwSignal::new(None::<String>);
    let diff_text = RwSignal::new(None::<Result<String, String>>);
    Effect::new(move |_| {
        let Some(name) = picked.get() else { return };
        changes.set(None);
        open_diff.set(None);
        spawn_local(async move {
            let got = invoke::git_branch_changes(&name).await;
            if picked.get_untracked().as_deref() == Some(name.as_str()) { let _ = changes.try_set(Some(got)); }
        });
    });
    let show_diff = move |c: GitChange| {
        if open_diff.get_untracked().as_deref() == Some(c.path.as_str()) { open_diff.set(None); return; }
        let Some(name) = picked.get_untracked() else { return };
        open_diff.set(Some(c.path.clone()));
        diff_text.set(None);
        spawn_local(async move {
            let got = invoke::git_branch_diff(&name, &c.path, c.old_path.as_deref()).await;
            if open_diff.get_untracked().as_deref() == Some(c.path.as_str()) { let _ = diff_text.try_set(Some(got)); }
        });
    };
    let label = move |n: &str| if n == UPSTREAM { t("git_upstream_branch", lang()).to_string() } else { n.to_string() };
    let merge = move || {
        let Some(name) = picked.get_untracked() else { return };
        close();
        git::merge(ctx, name);
    };

    let esc = window_event_listener(ev::keydown, move |e| {
        if e.key() == "Escape" && ctx.ui.confirm.with_untracked(Option::is_none) { close(); }
    });
    on_cleanup(move || esc.remove());

    view! {
        <div node_ref=root class="main-panel" tabindex="-1" role="region" aria-label=move || t("git_branches_title", lang())>
            <div class="modal-header">
                <h2>{move || t("git_branches_title", lang())}</h2>
                <button class="btn-close" aria-label=move || t("close", lang()) on:click=move |_| close()>"×"</button>
            </div>
            <div class="modal-body commit-body">
                <label class="commit-label">
                    {move || format!("{} ({})", t("git_compare_with", lang()), current())}
                    <select class="setting-input" prop:disabled=move || names.with(Vec::is_empty)
                        on:change=move |e| picked.set(Some(event_target_value(&e)))>
                        {move || names.get().into_iter().map(|n| {
                            let selected = picked.get_untracked().as_deref() == Some(n.as_str());
                            view! { <option value=n.clone() selected=selected>{label(&n)}</option> }
                        }).collect_view()}
                    </select>
                </label>
                {move || match (names.with(Vec::is_empty), changes.get()) {
                    (true, _) => view! { <p class="setting-hint">{t("git_no_other_branch", lang())}</p> }.into_any(),
                    (_, None) => view! { <p class="setting-hint">{t("git_reading", lang())}</p> }.into_any(),
                    (_, Some(Err(e))) => view! { <p class="setting-hint">{e}</p> }.into_any(),
                    (_, Some(Ok(list))) if list.is_empty() => view! { <p class="setting-hint">{t("git_same_branches", lang())}</p> }.into_any(),
                    (_, Some(Ok(list))) => view! {
                        <p class="commit-files-title">{format!("{} ({})", t("git_files_differ", lang()), list.len())}</p>
                        <ul class="commit-files">
                            {list.into_iter().map(|c| {
                                let (p_open, p_diff) = (c.path.clone(), c.path.clone());
                                let change = c.clone();
                                view! {
                                    <li>
                                        <span class=format!("commit-kind commit-{:?}", c.kind).to_lowercase()>
                                            {t(git::kind_key(c.kind), lang()).trim_end_matches([':', ' ']).to_string()}
                                        </span>
                                        <button class="commit-path" title=move || t("git_show_diff", lang())
                                            aria-expanded=move || (open_diff.get().as_deref() == Some(p_open.as_str())).to_string()
                                            on:click=move |_| show_diff(change.clone())>
                                            {c.path.clone()}
                                        </button>
                                    </li>
                                    {move || (open_diff.get().as_deref() == Some(p_diff.as_str())).then(|| view! {
                                        <li class="commit-diff">
                                            {move || match diff_text.get() {
                                                None => view! { <p class="setting-hint">{t("git_reading", lang())}</p> }.into_any(),
                                                Some(Err(e)) => view! { <p class="setting-hint">{e}</p> }.into_any(),
                                                Some(Ok(text)) => view! { <DiffSwitch />{shown(ctx, &text)} }.into_any(),
                                            }}
                                        </li>
                                    })}
                                }
                            }).collect_view()}
                        </ul>
                    }.into_any(),
                }}
                <span class="setting-hint">{move || t("git_merge_hint", lang())}</span>
            </div>
            <div class="modal-footer">
                <button class="btn-secondary" on:click=move |_| close()>{move || t("close", lang())}</button>
                <button class="btn-primary"
                    prop:disabled=move || picked.with(Option::is_none) || !changes.with(|c| matches!(c, Some(Ok(l)) if !l.is_empty()))
                    on:click=move |_| merge()>
                    {move || format!("{} {} → {}", t("git_merge", lang()), picked.get().map(|n| label(&n)).unwrap_or_default(), current())}
                </button>
            </div>
        </div>
    }
}
