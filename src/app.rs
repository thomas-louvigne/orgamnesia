use leptos::{ev, prelude::*};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;

use crate::{
    actions,
    components::{
        dialogs,
        frames::Column,
        editor::EditorSplit,
        quick_open::QuickOpenModal,
        new_page_modal::NewPageModal,
        tabs::TabBar,
    },
    i18n::t,
    invoke,
    keybindings::{AppAction, EditorAction, Resolution, Scope},
    state::{AppCtx, Drag, Special, SplitKind},
    session,
    storage,
    text_field,
    watchers,
};

const SIDEBAR_KEY: &str = "sidebar_width";
const PANEL_KEY: &str = "panel_width";
const BROKEN_KEY: &str = "broken_height";
const TERMINAL_KEY: &str = "terminal_height";
const MIN_SIDE: i32 = 140;
const MIN_BROKEN: i32 = 40;
const MIN_TERMINAL: i32 = 80;
fn load_size(key: &str, default: i32) -> i32 {
    storage::load(key).and_then(|v| v.parse().ok()).unwrap_or(default)
}
/// Draggable bar between a side column and the workspace.
#[component]
fn Resizer(which: Drag) -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    view! {
        <div
            class="resizer"
            on:mousedown=move |e: web_sys::MouseEvent| {
                e.prevent_default();
                ctx.ui.drag.set(Some(which));
            }
        />
    }
}
/// Run an application action (shortcut).
pub fn run_app_action(ctx: AppCtx, action: AppAction) {
    // What acts on the pages of a project has nothing to act on in the "preference" one
    let project_only = matches!(action, AppAction::NewPage | AppAction::ProjectSearch | AppAction::ProjectReplace
        | AppAction::AddTag | AppAction::GitCommit | AppAction::GitPull | AppAction::GitPush | AppAction::GitHistory | AppAction::GitDiff
        | AppAction::GitMerge | AppAction::GitMergeAbort | AppAction::GitConflictNext | AppAction::GitStashPop | AppAction::GitStashDrop
        | AppAction::ExportPdf | AppAction::ExportHtml | AppAction::Graph | AppAction::RenamePage
        | AppAction::TodosPanel | AppAction::TagsPanel | AppAction::BacklinksPanel | AppAction::BrokenPanel);
    if project_only && ctx.project.preference.get_untracked() {
        ctx.notify_t("pref_unavailable", "");
        return;
    }
    let tab_count = ctx.work.tabs.with_untracked(|t| t.len());
    let active = ctx.work.active_tab.get_untracked();
    match action {
        AppAction::NewPage      => actions::new_untitled(ctx, ""),
        AppAction::OpenSettings => { crate::actions::open_special(ctx, crate::state::Special::Settings) }
        AppAction::ShowShortcuts => actions::toggle_special(ctx, Special::Shortcuts),
        AppAction::QuickOpen    => ctx.ui.show_quick_open.set(true),
        AppAction::ProjectSearch  => crate::components::project_search::open(ctx, false),
        AppAction::ProjectReplace => crate::components::project_search::open(ctx, true),
        AppAction::AddTag => if ctx.work.active_tab_data().is_some() {
            ctx.ui.tag_add.set(true);
        } else {
            ctx.notify(t("tag_add_no_page", ctx.lang.get_untracked()));
        },
        AppAction::CloseTab     => if let Some(idx) = active { actions::ask_close_tab(ctx, idx) },
        AppAction::Save         => if let Some(tab) = ctx.work.active_tab_data() { actions::save_tab(ctx, tab) },
        AppAction::NextTab | AppAction::PrevTab => {
            let step = if action == AppAction::NextTab { 1 } else { -1 };
            if let Some(idx) = cycle(active, tab_count, step) { ctx.work.show_tab(idx); }
        }
        AppAction::PageBack        => actions::history_step(ctx, true),
        AppAction::PageForward     => actions::history_step(ctx, false),
        AppAction::SplitVertical | AppAction::SplitHorizontal => {
            let new = ctx.work.split.get_untracked().is_none();
            ctx.split_window(if action == AppAction::SplitVertical { SplitKind::Vertical } else { SplitKind::Horizontal });
            if new && let Some(tab) = ctx.work.active_tab_data() { ctx.work.goto.set(Some((tab.path, crate::state::Goto::Twin))); }
        }
        // With a single pane, closes the tab instead
        AppAction::CloseSplit => if ctx.work.split.get_untracked().is_some() {
            ctx.work.close_window()
        } else if let Some(idx) = active {
            actions::ask_close_tab(ctx, idx)
        },
        AppAction::SingleWindow    => ctx.work.single_window(),
        AppAction::OtherWindow     => ctx.work.other_window(),
        AppAction::NextRegion      => crate::a11y::cycle_region(true),
        AppAction::PrevRegion      => crate::a11y::cycle_region(false),
        AppAction::GitCommit       => crate::git::open_commit(ctx),
        AppAction::GitPull         => crate::git::pull(ctx),
        AppAction::GitPush         => crate::git::push(ctx),
        AppAction::GitHistory      => crate::git::open_active_history(ctx),
        AppAction::GitDiff         => crate::git::open_diff(ctx),
        AppAction::GitMerge        => crate::git::open_branches(ctx),
        AppAction::GitMergeAbort   => crate::git::merge_abort(ctx),
        AppAction::GitConflictNext => crate::git::open_next_conflict(ctx),
        AppAction::GitStashPop     => crate::git::stash_pop(ctx),
        AppAction::GitStashDrop    => crate::git::stash_drop(ctx),
        AppAction::Graph => if !ctx.pref_untracked(|p| p.graph) {
            ctx.notify_t("graph_off", "");
        } else {
            actions::toggle_special(ctx, Special::Graph);
        },
        AppAction::Agenda => actions::toggle_special(ctx, Special::Agenda),
        AppAction::Kanban => match ctx.work.active_tab_data().filter(|t| crate::preferences::config_file(&t.path).is_none()) {
            Some(tab) => {
                tab.kanban.update(|k| *k = !*k);
                ctx.work.goto.set(Some((tab.path, crate::state::Goto::Focus)));
            }
            None => ctx.notify_t("export_no_page", ""),
        },
        // The title of the page opens its field to rename it
        AppAction::RenamePage => if ctx.work.active_tab_data().is_none() {
            ctx.notify_t("export_no_page", "");
        } else if !ctx.pref_untracked(|p| p.show_page_title) {
            ctx.notify_t("rename_no_title", "");
        } else {
            ctx.ui.rename_request.update(|n| *n += 1);
        },
        // The frames shown around the editor take the focus (the terminal shows them as panels)
        AppAction::TodosPanel => crate::a11y::focus_frame(ctx, orgamnesia_core::Frame::Todos),
        AppAction::TagsPanel => crate::a11y::focus_frame(ctx, orgamnesia_core::Frame::Tags),
        AppAction::BacklinksPanel => crate::a11y::focus_frame(ctx, orgamnesia_core::Frame::Backlinks),
        AppAction::BrokenPanel => crate::a11y::focus_frame(ctx, orgamnesia_core::Frame::Broken),
        AppAction::PagesPanel => crate::a11y::focus_frame(ctx, orgamnesia_core::Frame::Pages),
        AppAction::Terminal => crate::components::terminal::toggle(ctx),
        AppAction::S3Sync => if ctx.pref_untracked(|p| p.s3.ready()) {
            ctx.ui.s3_asked.set(true);
            spawn_local(async { let _ = invoke::s3_sync().await; });
        } else {
            ctx.notify_t("s3_off", "");
        },
        AppAction::Journal => if !ctx.pref_untracked(|p| p.journal) {
            ctx.notify_t("journal_off", "");
        } else {
            actions::open_journal(ctx);
        },
        AppAction::JournalPrevious | AppAction::JournalNext => if !ctx.pref_untracked(|p| p.journal) {
            ctx.notify_t("journal_off", "");
        } else {
            actions::journal_step(ctx, action == AppAction::JournalNext);
        },
        AppAction::ZenMode => {
            let on = !ctx.ui.zen.get_untracked();
            ctx.ui.zen.set(on);
            spawn_local(async move {
                if let Err(err) = invoke::set_fullscreen(on).await { ctx.error("error", &err); }
            });
        }
        AppAction::Capture => actions::capture(ctx),
        AppAction::NewFolder => actions::new_folder(ctx, None),
        AppAction::MovePage => actions::move_current_page(ctx),
        AppAction::RenameFolder => actions::rename_folder(ctx, None),
        AppAction::DeleteFolder => actions::delete_folder(ctx, None),
        // From the commands: the page shown (the key itself is the list's, see `PagesFrame`)
        AppAction::DeletePage | AppAction::NoExport => {
            let path = ctx.work.active_tab_data().map(|t| t.path);
            match ctx.project.files.with_untracked(|fs| fs.iter().find(|f| Some(&f.path) == path.as_ref()).cloned()) {
                Some(file) if action == AppAction::NoExport => actions::tag_page(ctx, file, "noexport"),
                Some(file) => actions::delete_page(ctx, file),
                None => ctx.notify_t("export_no_page", ""),
            }
        }
        AppAction::ConvertLinks => actions::convert_links(ctx),
        AppAction::PrepareForAi => actions::prepare_for_ai(ctx),
        AppAction::LinkMentions => if let Some(page) = ctx.work.active_tab_data().map(|t| t.path) {
            spawn_local(async move {
                let hits = match invoke::get_unlinked_mentions(&page).await { Ok(h) => h, Err(e) => return ctx.error("error", &e) };
                if hits.is_empty() { return ctx.notify_t("no_unlinked_mentions", ""); }
                let mut paths: Vec<String> = hits.iter().map(|h| h.path.clone()).collect();
                paths.dedup();
                ctx.notify_t("mentions_linked", &hits.len().to_string());
                for path in paths {
                    let format = orgamnesia_core::Format::of_page(&path);
                    // Each link written as the settings say (`file:` in org-mode's style)
                    let mine: Vec<_> = ctx.with_link_writer(&path, |w| hits.iter().filter(|h| h.path == path)
                        .map(|h| orgamnesia_core::MentionHit { target: w.target(&h.target, None), ..h.clone() }).collect());
                    let syntax = ctx.tags().links(format);
                    actions::change_page(ctx, path, move |text| orgamnesia_core::mentions::link_all(text, &mine, format, syntax), || {});
                }
            });
        },
        AppAction::RandomPage => {
            let shown = ctx.work.active_tab_data().map(|t| t.path);
            let page = ctx.project.files.with_untracked(|fs| orgamnesia_core::pages::random_page(fs, shown.as_deref(), js_sys::Math::random()).cloned());
            match page {
                Some(file) => actions::open_file(ctx, file, Some(crate::state::Goto::Focus)),
                None => ctx.notify_t("random_no_page", ""),
            }
        }
        // The menu lives in the project frame
        AppAction::OpenFile => actions::pick_and_open_file(ctx),
        AppAction::SwitchProject => if !ctx.pref_untracked(|p| p.frame_shown(orgamnesia_core::Frame::Project)) {
            ctx.notify_t("project_frame_off", "");
        } else {
            ctx.ui.show_projects.update(|v| *v = !*v);
        },
        AppAction::ExportPdf | AppAction::ExportHtml => match ctx.work.active_tab_data() {
            Some(tab) if action == AppAction::ExportPdf => crate::export::export_pdf(ctx, tab),
            Some(tab) => crate::export::export_html(ctx, tab),
            None => ctx.notify_t("export_no_page", ""),
        },
        AppAction::Quit => {
            // With the automatic sync on, the project is synced first
            let quit = move || crate::git::sync_then(ctx, move || spawn_local(async move {
                if let Err(err) = invoke::quit_app().await {
                    ctx.error("quit_error", &err);
                }
            }));
            if ctx.work.has_unsaved_tabs() || crate::preferences::aside_unsaved(ctx) {
                ctx.ask_confirm_danger(t("quit_unsaved_confirm", ctx.lang.get_untracked()).to_string(), "quit_anyway", quit);
            } else {
                quit();
            }
        }
    }
}
/// The tab `step` places after `active` among `count` tabs, wrapping around.
fn cycle(active: Option<usize>, count: usize, step: isize) -> Option<usize> {
    if count == 0 { return None; }
    let from = active.unwrap_or(0) as isize;
    Some((from + step).rem_euclid(count as isize) as usize)
}
#[component]
pub fn App() -> impl IntoView {
    let ctx = AppCtx::new();
    provide_context(ctx);
    // The backend's errors and the crash message are worded in the chosen language
    // and the page says it to the screen readers
    Effect::new(move |_| {
        let lang = ctx.lang.get();
        crate::i18n::set_current(lang);
        if let Some(html) = document().document_element() { let _ = html.set_attribute("lang", lang.as_str()); }
    });
    actions::track_recent(ctx);
    // The folders of the pages, read again when the pages change (or the project)
    Effect::new(move |_| {
        ctx.project.files.track();
        ctx.project.vault_path.track();
        actions::refresh_folders(ctx);
    });

    // Sizes of the side menus and of the "pages not created" block, remembered between runs
    let sidebar_w = RwSignal::new(load_size(SIDEBAR_KEY, 220));
    let panel_w = RwSignal::new(load_size(PANEL_KEY, 200));
    let broken_h = RwSignal::new(load_size(BROKEN_KEY, 160));
    // 0: never dragged, the height of the CSS
    let terminal_h = RwSignal::new(load_size(TERMINAL_KEY, 0));
    let drag_move = window_event_listener(ev::mousemove, move |e: web_sys::MouseEvent| {
        let Some(which) = ctx.ui.drag.get_untracked() else { return };
        let win = web_sys::window();
        let dim = |f: fn(&web_sys::Window) -> Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue>| {
            win.as_ref().and_then(|w| f(w).ok()).and_then(|v| v.as_f64()).unwrap_or(1000.0) as i32
        };
        let (win_w, win_h) = (dim(|w| w.inner_width()), dim(|w| w.inner_height()));
        match which {
            Drag::Sidebar => sidebar_w.set(e.client_x().clamp(MIN_SIDE, (win_w / 2).max(MIN_SIDE))),
            Drag::Panel => panel_w.set((win_w - e.client_x()).clamp(MIN_SIDE, (win_w / 2).max(MIN_SIDE))),
            Drag::Terminal => {
                let Some(panel) = document().query_selector(".terminal-panel").ok().flatten() else { return };
                let h = panel.get_bounding_client_rect().bottom() as i32 - e.client_y();
                terminal_h.set(h.clamp(MIN_TERMINAL, (win_h * 8 / 10).max(MIN_TERMINAL)));
            }
            Drag::Broken { above } => {
                // Height of the list = from the bar to the other edge of the block, minus its title
                let doc = win.as_ref().and_then(|w| w.document());
                let find = |sel: &str| doc.as_ref().and_then(|d| d.query_selector(sel).ok().flatten());
                let Some(block) = find(".broken-links") else { return };
                let header = find(".broken-links-header")
                    .and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok())
                    .map(|el| el.offset_height()).unwrap_or(30);
                let rect = block.get_bounding_client_rect();
                let h = if above { rect.bottom() as i32 - e.client_y() } else { e.client_y() - rect.top() as i32 };
                broken_h.set((h - header).clamp(MIN_BROKEN, (win_h * 7 / 10).max(MIN_BROKEN)));
            }
        }
    });
    let drag_up = window_event_listener(ev::mouseup, move |_| {
        let Some(which) = ctx.ui.drag.get_untracked() else { return };
        let (key, size) = match which {
            Drag::Sidebar => (SIDEBAR_KEY, sidebar_w),
            Drag::Panel => (PANEL_KEY, panel_w),
            Drag::Broken { .. } => (BROKEN_KEY, broken_h),
            Drag::Terminal => (TERMINAL_KEY, terminal_h),
        };
        storage::store(key, &size.get_untracked().to_string());
        ctx.ui.drag.set(None);
    });
    // Mouse side buttons (3 = back, 4 = forward), like in a browser
    let side_buttons = window_event_listener(ev::mouseup, move |e| {
        let back = match e.button() { 3 => true, 4 => false, _ => return };
        e.prevent_default();
        actions::history_step(ctx, back);
    });
    on_cleanup(move || { drag_move.remove(); drag_up.remove(); side_buttons.remove(); });

    spawn_local(session::load_startup(ctx, Owner::current().expect("App owner")));
    watchers::start(ctx);
    crate::theme::start(ctx);
    crate::update::at_start(ctx);

    // Page history: each time the focused pane shows another page, the one it
    // left is recorded (not when the focus only moves to the other pane).
    Effect::new(move |prev: Option<(Option<String>, bool)>| {
        let page = ctx.work.active_tab_data().map(|t| t.path);
        let second = ctx.work.focus_second.get();
        if let Some((Some(left), was_second)) = prev
            && was_second == second && page.as_ref() != Some(&left)
        {
            actions::record_visit(ctx, left, page.as_deref());
        }
        (page, second)
    });

    // Drop the split when the page shown in the other pane is closed
    Effect::new(move |_| {
        let tabs = ctx.work.tabs.get();
        if ctx.work.split.get_untracked().is_none() { return; }
        let gone = match ctx.work.other_path.get_untracked() {
            Some(p) => !tabs.iter().any(|t| t.path == p),
            None => true,
        };
        if gone || tabs.is_empty() { ctx.work.single_window(); }
    });

    crate::a11y::listen_menus();
    crate::emoji::listen();
    crate::components::frames::project::listen(ctx);
    crate::keybindings::listen_tips(ctx);
    crate::components::terminal::listen(ctx);
    // Global keyboard shortcuts (app-level; editor actions are handled in the editor)
    let kb_handle = window_event_listener(ev::keydown, move |e: web_sys::KeyboardEvent| {
        // WebKitGTK opens its emoji picker on these keys unless the page keeps them
        if e.ctrl_key() && !e.shift_key() && !e.alt_key() && !e.meta_key()
            && matches!(e.key().as_str(), "." | ";" | "m" | "M")
            && !ctx.pref_untracked(|p| p.webkit_emoji_shortcuts)
        {
            e.prevent_default();
        }
        // In the terminal the keys are the shell's, but the one hiding it
        if crate::components::terminal::has_focus() {
            if crate::components::terminal::is_toggle(ctx, &e) {
                e.prevent_default();
                run_app_action(ctx, AppAction::Terminal);
            }
            return;
        }
        if text_field::on_zap_key(ctx, &e) { return; }
        let resolution = ctx.keybindings.with_untracked(|kb| crate::keybindings::resolve(kb, &e));
        match resolution {
            // Its key is the list of the pages' (done there), elsewhere it keeps its work
            Resolution::Action(Scope::App, id) if id == "delete_page" => ctx.clear_chord_status(),
            Resolution::Action(Scope::App, id) => {
                ctx.clear_chord_status();
                e.prevent_default();
                if let Some(action) = AppAction::from_id(&id) { run_app_action(ctx, action); }
            }
            // The editor runs its own; the other text fields get the ones that make sense there
            Resolution::Action(Scope::Editor, id) => {
                ctx.clear_chord_status();
                if let Some(action) = EditorAction::from_id(&id) && text_field::run(ctx, &e, action) {
                    e.prevent_default();
                } else if id == "keyboard_quit" {
                    // With no mark to let go of, C-g is Escape: it closes the popup, cancels the dialog
                    e.prevent_default();
                    press_escape(&e);
                }
            }
            Resolution::Pending(keys) => {
                e.prevent_default();
                ctx.set_chord_status(&keys);
            }
            Resolution::Aborted => {
                e.prevent_default();
                ctx.clear_chord_status();
            }
            _ => ctx.clear_chord_status(),
        }
    });
    on_cleanup(move || kb_handle.remove());

    // No webview context menu (Back / Forward / Stop / Reload) outside text
    // fields; the editor and inputs keep theirs for cut / copy / paste.
    let ctx_menu_handle = window_event_listener(ev::contextmenu, move |e: web_sys::MouseEvent| {
        let editable = e.target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            .is_some_and(|el| el.closest("textarea, input").ok().flatten().is_some());
        if !editable { e.prevent_default(); }
    });
    on_cleanup(move || ctx_menu_handle.remove());

    // Whether a column has a frame to show; a Memo, so that the column isn't
    // mounted again on every change of the settings
    let left = Memo::new(move |_| !ctx.pref(|p| p.column(false)).is_empty());
    let right = Memo::new(move |_| !ctx.pref(|p| p.column(true)).is_empty());
    let has_column = move |r: bool| if r { right.get() } else { left.get() };
    // A Memo too: the terminal mounted again would lose its shell
    let terminal_on = Memo::new(move |_| ctx.pref(|p| p.terminal));

    view! {
        <div class=move || format!("app{}{}", if ctx.ui.drag.get().is_some() { " resizing" } else { "" }, if ctx.ui.zen.get() { " zen" } else { "" })>
            <div
                class="app-main"
                style=move || format!(
                    "--sidebar-w: {}px; --panel-w: {}px; --broken-h: {}px;{}",
                    sidebar_w.get(), panel_w.get(), broken_h.get(),
                    Some(terminal_h.get()).filter(|h| *h > 0).map(|h| format!(" --terminal-h: {h}px;")).unwrap_or_default()
                )
            >
                {move || has_column(false).then(|| view! {
                    <Column right=false />
                    <Resizer which=Drag::Sidebar />
                })}
                <main class="workspace">
                    // Side by side, each pane has its own tabs under its title (see EditorArea)
                    {move || {
                        let split = ctx.work.split.get();
                        (split != Some(SplitKind::Vertical)).then(|| view! {
                            <div class="workspace-topbar">
                                {match split {
                                    None => view! { <TabBar /> }.into_any(),
                                    _ => view! { <TabBar pane=false /> }.into_any(),
                                }}
                            </div>
                        })
                    }}
                    <EditorSplit />
                    {move || terminal_on.get().then(|| view! { <crate::components::terminal::TerminalPanel /> })}
                </main>
                {move || has_column(true).then(|| view! {
                    <Resizer which=Drag::Panel />
                    <Column right=true />
                })}
            </div>
            // The way out of zen mode, discreet
            {move || ctx.ui.zen.get().then(|| view! {
                <div class="zen-hint">{move || t("zen_hint", ctx.lang.get()).replace("{key}", &ctx.shortcut("zen_mode").unwrap_or_default())}</div>
            })}
            {move || ctx.ui.show_quick_open.get().then(|| view! { <QuickOpenModal /> })}
            {move || ctx.ui.confirm.get().is_some().then(|| view! { <dialogs::ConfirmDialog /> })}
            {move || ctx.ui.prompt.get().is_some().then(|| view! { <dialogs::PromptDialog /> })}
            {move || ctx.ui.disk_conflicts.with(|q| !q.is_empty()).then(|| view! { <dialogs::DiskConflictDialog /> })}
            {move || ctx.ui.git_whole.get().is_some().then(|| view! { <dialogs::WholeConflictDialog /> })}
            {move || ctx.ui.show_new_page.get().then(|| view! { <NewPageModal /> })}
            {move || ctx.ui.key_toast.get().map(|(_, label, keys)| view! {
                <div class="key-toast" role="status">
                    <span class="key-toast-keys">{crate::keybindings::key_caps(&keys).into_iter().map(|cap| match cap {
                        Some(k) => view! { <kbd>{k}</kbd> }.into_any(),
                        None => view! { <em>"+"</em> }.into_any(),
                    }).collect_view()}</span>
                    {label.map(|l| view! { <span class="key-toast-label">{l}</span> })}
                </div>
            })}
            <crate::components::status_bar::StatusBar />
        </div>
    }
}
#[cfg(test)]
mod tests {
    use super::cycle;

    #[test]
    fn tabs_cycle_both_ways() {
        assert_eq!(cycle(Some(2), 3, 1), Some(0));
        assert_eq!(cycle(Some(0), 3, -1), Some(2));
        assert_eq!(cycle(None, 3, 1), Some(1));
        assert_eq!(cycle(Some(0), 0, 1), None);
    }
}

/// Press Escape where `e` was pressed: the popups and dialogs close on it.
fn press_escape(e: &web_sys::KeyboardEvent) {
    let init = web_sys::KeyboardEventInit::new();
    init.set_key("Escape");
    init.set_code("Escape");
    init.set_bubbles(true);
    init.set_cancelable(true);
    let target = e.target().or_else(|| web_sys::window().map(Into::into));
    if let (Some(target), Ok(esc)) = (target, web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init)) {
        let _ = target.dispatch_event(&esc);
    }
}
