//! What the special screens shown in a tab (the settings, a commit, the history
//! of a page…) have in common.

use leptos::{html, prelude::*};
use wasm_bindgen::JsCast;

/// To call when the screen `root` is built: the keyboard comes to it, and goes
/// back to the editor when it goes.
pub fn opened(root: NodeRef<html::Div>) {
    Effect::new(move |_| {
        if let Some(root) = root.get() { let _ = root.focus(); }
    });
    on_cleanup(|| {
        let editor = document().query_selector(".editor-area.focused textarea, .editor-area.focused .kanban").ok().flatten();
        if let Some(editor) = editor.and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok()) {
            let _ = editor.focus();
        }
    });
}

/// The special screen `special`, in its tab's pane. History, update and video
/// show what their signal holds: nothing once it is cleared.
pub fn screen(ctx: crate::state::AppCtx, special: crate::state::Special) -> AnyView {
    use crate::state::Special;
    use super::*;
    match special {
        Special::Settings => view! { <settings::SettingsPage /> }.into_any(),
        Special::Agenda => view! { <agenda::AgendaPage /> }.into_any(),
        Special::Graph => view! { <graph::GraphPage /> }.into_any(),
        Special::Commit => view! { <commit_page::CommitPage /> }.into_any(),
        Special::Branches => view! { <branch_page::BranchPage /> }.into_any(),
        Special::Clone => view! { <git_setup::ClonePage /> }.into_any(),
        Special::Identity => view! { <git_setup::IdentityPage /> }.into_any(),
        Special::Shortcuts => view! { <shortcuts_help::ShortcutsHelp /> }.into_any(),
        Special::History => (move || ctx.ui.git_history.get().map(|file| view! { <git_history::GitHistoryPage file /> })).into_any(),
        Special::Update => (move || ctx.ui.update.get().map(|info| view! { <update_modal::UpdateModal info /> })).into_any(),
        Special::Video => (move || ctx.ui.video.get().map(|(embed, url)| view! { <video_player::VideoPlayer embed url /> })).into_any(),
        Special::Search => view! { <project_search::ProjectSearchPage /> }.into_any(),
        Special::Diff => view! { <diff::DiffPage /> }.into_any(),
        Special::Changes => view! { <changes_page::ChangesPage /> }.into_any(),
        // The terminal's own
        Special::Trash | Special::Tag | Special::Links | Special::Preview => ().into_any(),
    }
}

/// Whether the screen `special` holds what is typed in it (a form, a draft of
/// the settings, a search): it stays mounted, hidden, while its tab is open in
/// another pane or behind another tab, so that nothing typed is lost.
pub fn kept(special: crate::state::Special) -> bool {
    use crate::state::Special;
    matches!(special, Special::Settings | Special::Commit | Special::Search | Special::Clone | Special::Identity | Special::Branches)
}
