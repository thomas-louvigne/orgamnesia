use leptos::prelude::*;

use super::format_bar::FormatBar;
use crate::{actions, i18n::t, state::{AppCtx, Tab}};

/// What the title's inline field is editing.
#[derive(Clone, Copy, PartialEq)]
enum EditMode {
    /// The file name.
    Rename,
    /// The `#+TITLE:` keyword.
    Title,
}

/// Name of the page in large type above the editor: its `#+TITLE:` when it
/// has one, else its name. Double-click to rename the file, right-click to
/// rename it or set the title (not a configuration file's: its name is fixed).
#[component]
pub fn PageTitle(tab: Tab) -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let lang = move || ctx.lang.get();
    let content = tab.content;
    let title_path = tab.path.clone();
    let title = Memo::new(move |_| content.with(|c| orgamnesia_core::Format::of_page(&title_path).title(c)));
    let fixed = crate::preferences::config_file(&tab.path).is_some();
    // A page with a block of links (template Tag): the menu brings it up to date
    let refresh_path = tab.path.clone();
    let links_path = tab.path.clone();
    let has_links = Memo::new(move |_| content.with(|c| orgamnesia_core::templates::has_links(c, orgamnesia_core::Format::of_page(&links_path))));

    let bar_path = tab.path.clone();
    let kanban = tab.kanban;

    let menu = RwSignal::new(None::<(i32, i32)>);
    let editing = RwSignal::new(None::<EditMode>);
    let value = RwSignal::new(String::new());
    let input_ref = NodeRef::<leptos::html::Input>::new();

    Effect::new(move |_| {
        if editing.get().is_some() && let Some(el) = input_ref.get() {
            let _ = el.focus();
            el.select();
        }
    });

    let path = tab.path.clone();
    let name = tab.name.clone();
    let commit = move || {
        let Some(mode) = editing.get_untracked() else { return };
        editing.set(None);
        let v = value.get_untracked().trim().to_string();
        match mode {
            EditMode::Rename => actions::rename_page(ctx, path.clone(), v),
            EditMode::Title => {
                if v.is_empty() || title.get_untracked().as_deref() == Some(v.as_str()) { return; }
                tab.dirty.set(true);
                content.update(|c| *c = orgamnesia_core::Format::of_page(&path).set_title(c, &v));
            }
        }
    };
    let start = move |mode: EditMode| {
        menu.set(None);
        value.set(match mode {
            EditMode::Rename => name.clone(),
            EditMode::Title => title.get_untracked().unwrap_or_else(|| name.clone()),
        });
        editing.set(Some(mode));
    };
    // The shortcut renaming the page: the field of the active page's title
    // (each request seen once: switching tabs later doesn't open it again)
    let seen = StoredValue::new(ctx.ui.rename_request.get_untracked());
    let start_asked = start.clone();
    let own_path = tab.path.clone();
    Effect::new(move |_| {
        let n = ctx.ui.rename_request.get();
        if n == seen.get_value() { return; }
        seen.set_value(n);
        let active = untrack(|| ctx.work.active_tab_data()).is_some_and(|t| t.path == own_path);
        if active && !fixed { start_asked(EditMode::Rename); }
    });
    // A page just made (`Sans titre`): its name to type straight away
    let start_new = start.clone();
    let new_path = tab.path.clone();
    Effect::new(move |_| {
        if ctx.ui.rename_new.with(|p| p.as_ref() != Some(&new_path)) { return; }
        ctx.ui.rename_new.set(None);
        if !fixed { start_new(EditMode::Rename); }
    });
    let start_rename = start.clone();
    let start_dbl = start.clone();
    let shown = {
        let name = tab.name.clone();
        move || title.get().unwrap_or_else(|| name.clone())
    };

    view! {
        <div
            class="page-title"
            // The board of a kanban has no line numbers
            style=move || if kanban.get() { String::new() } else { content.with(|c| super::editor::text_edge(ctx, c, fixed)) }
            on:contextmenu=move |e: web_sys::MouseEvent| {
                e.prevent_default();
                if !fixed { menu.set(Some((e.client_x(), e.client_y()))); }
            }
        >
            // Back / forward in the pages visited, as in a browser: only when there is one
            {move || (ctx.pref(|p| p.show_page_nav) && !ctx.work.history_back.with(Vec::is_empty)).then(|| view! {
                <button class="page-nav" data-shortcut="page_back" title=move || ctx.with_shortcut("shortcut_page_back", "page_back")
                    on:click=move |_| actions::history_step(ctx, true)>"←"</button>
            })}
            {move || if editing.get().is_some() {
                let commit_blur = commit.clone();
                let commit_key = commit.clone();
                view! {
                    <input
                        node_ref=input_ref
                        class="page-title-input"
                        type="text"
                        prop:value=move || value.get()
                        on:input=move |e| value.set(event_target_value(&e))
                        on:keydown=move |e: web_sys::KeyboardEvent| {
                            e.stop_propagation();
                            match e.key().as_str() {
                                "Enter" => commit_key(),
                                "Escape" => editing.set(None),
                                _ => {}
                            }
                        }
                        on:blur=move |_| commit_blur()
                    />
                }.into_any()
            } else {
                // Double click: rename the file (the links to it follow)
                let start_dbl = start_dbl.clone();
                view! {
                    <h1 class="page-title-text" on:dblclick=move |_| if !fixed { start_dbl(EditMode::Rename) }>
                        {shown.clone()}
                    </h1>
                }.into_any()
            }}
            {move || (ctx.pref(|p| p.show_page_nav) && !ctx.work.history_forward.with(Vec::is_empty)).then(|| view! {
                <button class="page-nav" data-shortcut="page_forward" title=move || ctx.with_shortcut("shortcut_page_forward", "page_forward")
                    on:click=move |_| actions::history_step(ctx, false)>"→"</button>
            })}
            {move || {
                let bar = ctx.pref(|p| p.format_bar.clone());
                // Always shown, it stays while renaming: the text doesn't move
                (!fixed && bar != "off" && (bar != "hover" || editing.get().is_none()) && !kanban.get())
                    .then(|| view! { <FormatBar path=bar_path.clone() hover={bar == "hover"} /> })
            }}
            {move || menu.get().map(|(x, y)| {
                let start_rename = start_rename.clone();
                let start_title = start.clone();
                view! {
                    <div
                        class="ctx-overlay"
                        on:click=move |_| menu.set(None)
                        on:contextmenu=move |e: web_sys::MouseEvent| {
                            e.prevent_default();
                            e.stop_propagation();
                            menu.set(None);
                        }
                    />
                    <div class="ctx-menu" style=format!("left:{x}px;top:{y}px")>
                        <button class="ctx-menu-item" on:click=move |_| start_rename(EditMode::Rename)>
                            {move || t("rename_file", lang())}
                        </button>
                        <button class="ctx-menu-item" on:click=move |_| start_title(EditMode::Title)>
                            {move || if title.get().is_some() {
                                t("edit_title_tag", lang())
                            } else {
                                t("add_title_tag", lang())
                            }}
                        </button>
                        {has_links.get().then(|| {
                            let path = refresh_path.clone();
                            view! {
                                <button class="ctx-menu-item" on:click=move |_| { menu.set(None); actions::refresh_links(ctx, path.clone()); }>
                                    {move || t("shortcut_refresh_links", lang())}
                                </button>
                            }
                        })}
                    </div>
                }
            })}
        </div>
    }
}
