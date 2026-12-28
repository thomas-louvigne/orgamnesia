//! The people a list is filtered by: everyone, the tasks of nobody, or those of
//! one person (see `orgamnesia_core::people`). Shared by the kanban board, the
//! agenda and the To do panel; a click on a name shown sets it too.

use leptos::prelude::*;

use crate::{i18n::t, state::AppCtx};

/// What the filter keeps: `None` everything, `Some(None)` the tasks of nobody.
pub type Who = Option<Option<String>>;

/// Whether the tasks of `people` are kept by `who`.
pub fn keeps(who: &Who, people: &[String]) -> bool {
    match who {
        None => true,
        Some(None) => people.is_empty(),
        Some(Some(name)) => people.iter().any(|p| p == name),
    }
}

/// The names of `lists`, each once, in their order.
pub fn names<'a>(lists: impl IntoIterator<Item = &'a Vec<String>>) -> Vec<String> {
    let mut all: Vec<String> = lists.into_iter().flatten().cloned().collect();
    all.sort_by_key(|n| n.to_lowercase());
    all.dedup();
    all
}

/// A person's name, a click on it filtering by them.
#[component]
pub fn PersonChip(name: String, who: RwSignal<Who>) -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let label = format!("@{name}");
    view! {
        <button class="kanban-person" tabindex="-1" title=move || t("kanban_only", ctx.lang.get())
            on:mousedown=|e: web_sys::MouseEvent| e.stop_propagation()
            on:dblclick=|e: web_sys::MouseEvent| e.stop_propagation()
            on:click=move |e: web_sys::MouseEvent| { e.stop_propagation(); who.set(Some(Some(name.clone()))); }>{label}</button>
    }
}

/// The menu choosing whose tasks are shown.
#[component]
pub fn WhoFilter(who: RwSignal<Who>, #[prop(into)] people: Signal<Vec<String>>) -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let lang = move || ctx.lang.get();
    // The values of the menu: "" everyone, "\u{1}" nobody, else a name
    const NOBODY: &str = "\u{1}";
    let value = move || match who.get() { None => String::new(), Some(None) => NOBODY.to_string(), Some(Some(n)) => n };
    view! {
        <select class="who-filter" aria-label=move || t("who_filter", lang()) title=move || t("who_filter", lang())
            prop:value=value
            on:mousedown=|e: web_sys::MouseEvent| e.stop_propagation()
            on:keydown=|e: web_sys::KeyboardEvent| e.stop_propagation()
            on:change=move |e| {
                let v = event_target_value(&e);
                who.set(match v.as_str() { "" => None, NOBODY => Some(None), _ => Some(Some(v)) });
            }>
            <option value="">{move || t("who_everyone", lang())}</option>
            <option value=NOBODY>{move || t("who_nobody", lang())}</option>
            {move || {
                // The one chosen stays in the menu, even without a task any more
                let mut all = people.get();
                if let Some(Some(n)) = who.get() && !all.contains(&n) { all.push(n); }
                all.into_iter().map(|p| { let label = format!("@{p}"); view! { <option value=p.clone() selected=move || who.get() == Some(Some(p.clone()))>{label}</option> } }).collect_view()
            }}
        </select>
    }
}
