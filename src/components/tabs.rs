use leptos::{html, prelude::*};

use crate::{actions, i18n::t, state::{AppCtx, FileEntry, SplitKind}};

/// The open pages. With `pane` (false: left / top, true: right / bottom), the bar
/// belongs to one pane of a split: it shows that pane's page and clicking a tab
/// opens the page there. Without, it follows the focused pane.
/// The length of a tab's name, in chars, beyond which its first folders go.
const TAB_NAME_MAX: usize = 24;

#[component]
pub fn TabBar(#[prop(optional)] pane: Option<bool>) -> impl IntoView {
    let ctx = expect_context::<AppCtx>();

    // Right-click on the bar, beside the tabs: a new page
    let menu = RwSignal::new(None::<(i32, i32)>);
    view! {
        <div class="tab-bar" on:contextmenu=move |e: web_sys::MouseEvent| {
            e.prevent_default();
            menu.set(Some((e.client_x(), e.client_y())));
        }>
            <div class="tab-list" role="tablist" aria-label=move || t("open_tabs", ctx.lang.get())>
            <For
                each=move || ctx.work.tabs.get()
                key=|t| t.path.clone()
                let:tab
            >
                <TabItem tab_path=tab.path name=tab.name dirty=tab.dirty pane=pane />
            </For>
            </div>
            // After the last tab: a new page (in this bar's pane)
            <button
                class="tab-new"
                data-shortcut="new_page"
                aria-label=move || t("new_page_title", ctx.lang.get())
                title=move || ctx.with_shortcut("new_page_title", "new_page")
                on:click=move |_| {
                    if let Some(second) = pane { ctx.work.focus_pane(second); }
                    crate::app::run_app_action(ctx, orgamnesia_core::keybindings::AppAction::NewPage);
                }
            >"+"</button>
            {move || menu.get().map(|(x, y)| view! {
                <div>
                    <div class="ctx-overlay" on:click=move |_| menu.set(None)
                        on:contextmenu=move |e: web_sys::MouseEvent| { e.prevent_default(); e.stop_propagation(); menu.set(None); } />
                    <div class="ctx-menu" style=format!("left:{x}px;top:{y}px;")>
                        {new_page_item(ctx, menu)}
                    </div>
                </div>
            })}
        </div>
        // At the end of the top bar; side by side, of the right pane's
        {move || (pane.is_none() || (pane == Some(true)) == (ctx.work.split.get() == Some(SplitKind::Vertical))).then(|| view! { <Tools /> })}
    }
}

/// The ways to what has no frame of its own: the pages and commands, the search,
/// the agenda and the cheat sheet, each with its shortcut in its tooltip.
#[component]
fn Tools() -> impl IntoView {
    use orgamnesia_core::{agenda, keybindings::AppAction};
    use wasm_bindgen_futures::spawn_local;
    let ctx = expect_context::<AppCtx>();
    // The agenda only when the week it opens on has something dated (the pages of
    // the journal are no events); read again after every write
    let events = RwSignal::new(false);
    let seq = StoredValue::new(0u32);
    Effect::new(move |_| {
        ctx.project.files.track();
        ctx.project.links_version.track();
        let open = ctx.project.vault_path.get().is_some();
        let n = seq.get_value() + 1;
        seq.set_value(n);
        crate::keybindings::after_ms(400, move || {
            if seq.try_get_value() != Some(n) { return; }
            spawn_local(async move {
                let from = agenda::week_start(actions::today());
                let hits = if open { crate::invoke::get_agenda(from, 7).await.unwrap_or_default() } else { vec![] };
                // Only the answer to the last question counts
                if seq.try_get_value() == Some(n) { events.set(hits.iter().any(|h| h.when != agenda::When::Page)); }
            });
        });
    });
    let tool = move |action: AppAction, id: &'static str, label: &'static str, path: &'static str| view! {
        <button class="tool-btn" data-shortcut=id aria-label=move || t(label, ctx.lang.get()) title=move || ctx.with_shortcut(label, id)
            on:click=move |_| crate::app::run_app_action(ctx, action)>
            <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8"
                stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d=path /></svg>
        </button>
    };
    // A page marked to open as a board: from its text to its board, and back
    let board = Memo::new(move |_| ctx.work.active_tab_data().and_then(|tab| {
        let format = orgamnesia_core::Format::of_page(&tab.path);
        let shown = tab.kanban.get();
        (shown || tab.content.with(|text| orgamnesia_core::kanban::mark(text, format).is_some())).then_some(shown)
    }));
    let switch = move || board.get().map(|shown| view! {
        <button class="tool-btn tool-view" data-shortcut="kanban" title=move || ctx.with_shortcut("shortcut_kanban", "kanban")
            on:click=move |_| crate::app::run_app_action(ctx, AppAction::Kanban)>
            <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8"
                stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d=if shown { "M5 6h14M5 10h14M5 14h14M5 18h8" } else { "M4 5h4.5v14H4zM9.8 5h4.5v9H9.8zM15.5 5H20v11.5h-4.5z" } />
            </svg>
            {move || t(if shown { "kanban_text" } else { "kanban_view" }, ctx.lang.get())}
        </button>
    });
    view! {
        <div class="tab-tools" role="toolbar" aria-label=move || t("tools", ctx.lang.get())>
            {switch}
            {tool(AppAction::QuickOpen, "quick_open", "tool_go_to", "M13 4H6v16h5M13 4l5 5v3M13 4v5h5M14 17h7M18 14l3 3-3 3")}
            {tool(AppAction::ProjectSearch, "project_search", "shortcut_project_search", "M11 4a7 7 0 1 0 0 14a7 7 0 1 0 0-14M16.2 16.2L20.5 20.5")}
            {move || events.get().then(|| tool(AppAction::Agenda, "agenda", "shortcut_agenda", "M5 6h14v14H5zM5 10.5h14M9 3.5V7M15 3.5V7"))}
            {tool(AppAction::ShowShortcuts, "show_shortcuts", "shortcut_show_shortcuts", "M9 9.2a3 3 0 1 1 4.4 2.7c-.9.5-1.4 1.1-1.4 2.1M12 17.4v.1M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18")}
        </div>
    }
}

/// The menu line making a new page (as its shortcut does), with that shortcut.
fn new_page_item(ctx: AppCtx, menu: RwSignal<Option<(i32, i32)>>) -> impl IntoView {
    view! {
        <button class="ctx-menu-item" data-shortcut="new_page" on:click=move |e: web_sys::MouseEvent| {
            e.stop_propagation();
            menu.set(None);
            crate::app::run_app_action(ctx, orgamnesia_core::keybindings::AppAction::NewPage);
        }>
            <span>{move || t("new_page_title", ctx.lang.get())}</span>
            {move || ctx.shortcut("new_page").map(|k| view! { <span class="ctx-menu-key">{k}</span> })}
        </button>
    }
}

/// One tab. Rows are keyed by path, so the tab's position is looked up when
/// needed: tabs closed before it shift it.
#[component]
fn TabItem(
    tab_path: String,
    name: String,
    dirty: RwSignal<bool>,
    pane: Option<bool>,
) -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let config = crate::preferences::config_file(&tab_path).is_some();
    // A special screen (the settings…): no page to rename, export or delete
    let special = orgamnesia_core::special::is_special(&tab_path);
    let path = StoredValue::new(tab_path);
    let index = move || path.with_value(|p| ctx.work.tab_index(p));

    let is_active = move || {
        let shown = match pane {
            Some(second) => ctx.work.pane_path(second),
            None => ctx.work.active_tab_any().map(|t| t.path),
        };
        // Also re-run when the pane is closed (C-x 0), after this tab is disposed
        path.try_with_value(|p| shown.as_ref() == Some(p)).unwrap_or(false)
    };

    let editing    = RwSignal::new(false);
    let edit_value = RwSignal::new(String::new());
    let input_ref  = NodeRef::<html::Input>::new();
    let menu       = RwSignal::new(None::<(i32, i32)>);

    // Auto-focus + select-all when edit mode starts
    Effect::new(move |_| {
        if editing.get() && let Some(el) = input_ref.get() {
            let _ = el.focus();
            el.select();
        }
    });

    let name_for_edit = name.clone();
    let start_rename = move || {
        if special { return; }
        edit_value.set(name_for_edit.clone());
        editing.set(true);
    };
    let do_rename = move || {
        if !editing.get_untracked() { return; }
        editing.set(false);
        actions::rename_page(ctx, path.get_value(), edit_value.get_untracked());
    };

    let close = move |e: web_sys::MouseEvent| {
        e.stop_propagation();
        if let Some(idx) = index() { actions::ask_close_tab(ctx, idx); }
    };

    let select = move |_| {
        if editing.get_untracked() { return; }
        let Some(idx) = index() else { return };
        match pane {
            Some(second) => ctx.work.show_in_pane(second, idx),
            None => ctx.work.active_tab.set(Some(idx)),
        }
    };

    let hidden_while_editing = move || if editing.get() { "display:none;" } else { "" };
    let start_rename_dbl = start_rename.clone();
    let name_for_delete = name.clone();

    view! {
        <div
            class=move || match (is_active(), editing.try_get().unwrap_or(false)) {
                (_, true)      => "tab active editing",
                (true, false)  => "tab active",
                (false, false) => "tab",
            }
            role="tab"
            tabindex=move || if is_active() { "0" } else { "-1" }
            aria-selected=move || is_active().to_string()
            // The arrows go along the tabs, Enter shows one, Delete closes it
            on:keydown=move |e: web_sys::KeyboardEvent| {
                if e.target() != e.current_target() || e.ctrl_key() || e.alt_key() || e.meta_key() { return; }
                match e.key().as_str() {
                    "Delete" => if let Some(idx) = index() { e.prevent_default(); actions::ask_close_tab(ctx, idx); },
                    _ => crate::a11y::tab_keys(&e),
                }
            }
            on:click=select
            on:dblclick=move |e: web_sys::MouseEvent| {
                e.prevent_default();
                e.stop_propagation();
                start_rename_dbl();
            }
            on:contextmenu=move |e: web_sys::MouseEvent| {
                e.prevent_default();
                e.stop_propagation();
                menu.set(Some((e.client_x(), e.client_y())));
            }
        >
            <input
                node_ref=input_ref
                class="tab-rename-input"
                type="text"
                style=move || if editing.get() { "" } else { "display:none;" }
                prop:value=move || edit_value.get()
                on:input=move |e| edit_value.set(event_target_value(&e))
                on:keydown=move |e: web_sys::KeyboardEvent| {
                    e.stop_propagation();
                    match e.key().as_str() {
                        "Escape" => editing.set(false),
                        "Enter"  => do_rename(),
                        _        => {}
                    }
                }
                on:blur=move |_| do_rename()
                on:click=|e: web_sys::MouseEvent| e.stop_propagation()
                on:dblclick=|e: web_sys::MouseEvent| e.stop_propagation()
            />
            // A page deep in folders: its last names only (`…/Quêtes/Dragon`), the whole path over it
            <span class="tab-name" style=hidden_while_editing title=name.clone()>{orgamnesia_core::names::short_path(&name, TAB_NAME_MAX)}</span>
            // With auto-save the dot would only flicker on each keystroke; config files are not auto-saved
            {move || (dirty.get() && (config || !ctx.pref(|p| p.autosave))).then(|| view! {
                <span
                    class="tab-dot"
                    style=hidden_while_editing
                    title={move || t("unsaved", ctx.lang.get())}
                >"•"</span>
            })}
            <button
                class="tab-close"
                tabindex="-1"
                aria-label=move || t("shortcut_close_tab", ctx.lang.get())
                data-shortcut="close_tab"
                title=move || ctx.with_shortcut("shortcut_close_tab", "close_tab")
                style=hidden_while_editing
                on:click=close
                on:dblclick=|e: web_sys::MouseEvent| e.stop_propagation()
            >"×"</button>

            {move || menu.get().map(|(x, y)| {
                let start_rename = start_rename.clone();
                let name = name_for_delete.clone();
                let name_for_history = name.clone();
                view! {
                    <div>
                        <div class="ctx-overlay" on:click=move |_| menu.set(None) />
                        <div class="ctx-menu" style=format!("left:{x}px;top:{y}px;")>
                            {new_page_item(ctx, menu)}
                            <div class="ctx-menu-sep" role="separator" />
                            <button
                                class="ctx-menu-item"
                                data-shortcut="close_tab"
                                on:click=move |e: web_sys::MouseEvent| {
                                    // Not to the tab underneath, which may be gone
                                    e.stop_propagation();
                                    menu.set(None);
                                    if let Some(idx) = index() { actions::ask_close_tab(ctx, idx); }
                                }
                            >
                                <span>{move || t("close_this_tab", ctx.lang.get())}</span>
                                {move || ctx.shortcut("close_tab").map(|k| view! { <span class="ctx-menu-key">{k}</span> })}
                            </button>
                            <button
                                class="ctx-menu-item"
                                on:click=move |e: web_sys::MouseEvent| {
                                    // Not to the tab underneath, which may be gone
                                    e.stop_propagation();
                                    menu.set(None);
                                    actions::ask_close_all_tabs(ctx);
                                }
                            >
                                {move || t("close_all_tabs", ctx.lang.get())}
                            </button>
                            {(!special).then(|| view! {
                            <div class="ctx-menu-sep" role="separator" />
                            <button
                                class="ctx-menu-item"
                                on:click=move |_| {
                                    menu.set(None);
                                    start_rename();
                                }
                            >
                                {move || t("rename", ctx.lang.get())}
                            </button>
                            {move || crate::git::history_available(ctx).then(|| {
                                let name = name_for_history.clone();
                                view! {
                                    <button
                                        class="ctx-menu-item"
                                        on:click=move |e: web_sys::MouseEvent| {
                                            e.stop_propagation();
                                            menu.set(None);
                                            crate::git::open_history(ctx, FileEntry { name: name.clone(), path: path.get_value(), ..Default::default() });
                                        }
                                    >
                                        {move || t("git_history_menu", ctx.lang.get())}
                                    </button>
                                }
                            })}
                            <div class="ctx-menu-sep" role="separator" />
                            {[(false, "export_pdf_menu", "export_pdf"), (true, "export_html_menu", "export_html")].map(|(html, label, action)| view! {
                                <button
                                    class="ctx-menu-item"
                                    data-shortcut=action
                                    on:click=move |e: web_sys::MouseEvent| {
                                        e.stop_propagation();
                                        menu.set(None);
                                        let tab = path.with_value(|p| ctx.work.tabs.with_untracked(|tabs| tabs.iter().find(|t| &t.path == p).cloned()));
                                        match tab {
                                            Some(tab) if html => crate::export::export_html(ctx, tab),
                                            Some(tab) => crate::export::export_pdf(ctx, tab),
                                            None => {}
                                        }
                                    }
                                >
                                    <span>{move || t(label, ctx.lang.get())}</span>
                                    {move || ctx.shortcut(action).map(|k| view! { <span class="ctx-menu-key">{k}</span> })}
                                </button>
                            })}
                            <div class="ctx-menu-sep" role="separator" />
                            <button
                                class="ctx-menu-item ctx-menu-danger"
                                on:click=move |_| {
                                    menu.set(None);
                                    actions::delete_page(ctx, FileEntry { name: name.clone(), path: path.get_value(), ..Default::default() });
                                }
                            >
                                {move || t("delete_page", ctx.lang.get())}
                            </button>
                            })}
                        </div>
                    </div>
                }
            })}
        </div>
    }
}
