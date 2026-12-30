//! Small frames: the name of the app, the settings, graph and quit buttons.

use leptos::prelude::*;

use crate::{
    i18n::t,
    keybindings::AppAction,
    state::AppCtx,
};

/// Name and logo of the app.
#[component]
pub fn Brand() -> impl IntoView {
    view! {
        <div class="frame app-brand">
            <super::CloseFrame frame=orgamnesia_core::Frame::Brand />
            <img class="app-brand-logo" src="app-icon.svg" alt="" />
            <span class="app-brand-name">"Orgamnesia"</span>
        </div>
    }
}

/// Button opening the settings.
#[component]
pub fn SettingsButton() -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    view! {
        <div class="frame sidebar-footer">
            <super::CloseFrame frame=orgamnesia_core::Frame::Settings />
            <button
                class="btn-settings"
                data-shortcut="open_settings"
                title=move || ctx.with_shortcut("settings_btn", "open_settings")
                on:click=move |_| { crate::actions::open_special(ctx, crate::state::Special::Settings) }
            >
                {move || t("settings_btn", ctx.lang.get())}
            </button>
        </div>
    }
}

/// Button opening (or closing) the graph of the pages, graph extension.
#[component]
pub fn GraphButton() -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    view! {
        <div class="frame bloom-frame">
            <super::CloseFrame frame=orgamnesia_core::Frame::Graph />
            <button
                class="git-btn bloom-btn"
                data-shortcut="graph"
                title=move || ctx.with_shortcut("graph_title", "graph")
                aria-pressed=move || crate::actions::special_shown(ctx, crate::state::Special::Graph).to_string()
                on:click=move |_| crate::app::run_app_action(ctx, AppAction::Graph)
            >
                <span aria-hidden="true">"◎"</span>
                {move || t("graph_button", ctx.lang.get())}
            </button>
        </div>
    }
}

/// Button quitting the app, with its shortcut in its tooltip.
#[component]
pub fn QuitButton() -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    view! {
        <div class="frame quit-frame">
            <super::CloseFrame frame=orgamnesia_core::Frame::Quit />
            <button
                class="btn-quit"
                aria-label=move || t("quit_button_title", ctx.lang.get())
                data-shortcut="quit"
                title=move || ctx.with_shortcut("quit_button_title", "quit")
                on:click=move |_| crate::app::run_app_action(ctx, AppAction::Quit)
            >
                <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor"
                    stroke-width="2.2" stroke-linecap="round" aria-hidden="true">
                    <path d="M12 3v8" />
                    <path d="M6.3 6.8a8 8 0 1 0 11.4 0" />
                </svg>
            </button>
        </div>
    }
}
