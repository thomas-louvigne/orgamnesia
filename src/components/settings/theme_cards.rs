//! The themes of the settings as cards, each a small view of the app drawn in its
//! colours (the CSS variables of its file, on the card). A theme with a light and
//! a dark version has three buttons: light, dark, as the system.

use leptos::prelude::*;

use orgamnesia_core::theme::{colors, light_shown, shown, Theme, BUILTINS};

use crate::{i18n::t, state::{AppCtx, Prefs}};

/// The modes of a theme with two versions: the value of `theme`, its text, its tooltip.
const MODES: [(&str, &str, &str); 3] = [
    ("light", "theme_mode_light", "theme_mode_light_title"),
    ("dark", "theme_mode_dark", "theme_mode_dark_title"),
    ("auto", "theme_mode_system", "theme_mode_system_title"),
];

/// The colours of `css` as the inline style of a card: `--name: value;` each.
fn card_style(css: &str) -> String {
    colors(css).into_iter().map(|(n, v)| format!("--{n}:{v};")).collect()
}

/// The small view of the app in the theme's colours.
#[component]
fn CardView() -> impl IntoView {
    view! {
        <div class="theme-card-view" aria-hidden="true">
            <div class="tc-side">
                <span class="tc-bar"></span>
                <span class="tc-bar tc-chosen"></span>
                <span class="tc-bar"></span>
            </div>
            <div class="tc-page">
                <div class="tc-h1">"* Orgamnesia"</div>
                <div><span class="tc-todo">"TODO"</span>" "<span class="tc-bar tc-text"></span>" "<span class="tc-tag">"#tag"</span></div>
                <div><span class="tc-bar tc-text"></span>" "<span class="tc-link">"[[page]]"</span></div>
                <div class="tc-diff tc-add">"+ "<span class="tc-bar"></span></div>
                <div class="tc-diff tc-del">"- "<span class="tc-bar"></span></div>
            </div>
        </div>
    }
}

/// One card, drawn in the version the present mode shows: a click shows the theme
/// in that mode, a click on one of its buttons in the mode of the button. `css`:
/// that of a user's file.
#[component]
fn ThemeCard(theme: Theme, name: Signal<String>, #[prop(optional)] css: String, draft: RwSignal<Prefs>) -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let lang = move || ctx.lang.get();
    let two = theme.light.is_some() && theme.dark.is_some();
    let only = if theme.light.is_some() { "theme_only_light" } else { "theme_only_dark" };
    let theme = StoredValue::new(theme);
    let active = Memo::new(move |_| {
        let light = ctx.ui.system_light.get();
        draft.with(|p| theme.with_value(|t| t.is_shown(p, light)))
    });
    let style = move || {
        let light = ctx.ui.system_light.get();
        let light = draft.with(|p| light_shown(p, light));
        theme.with_value(|t| card_style(crate::theme::builtin(t.version(light)).unwrap_or(&css)))
    };
    let choose = move |mode: Option<&str>| draft.update(|p| theme.with_value(|t| t.choose(p, mode)));
    view! {
        <div class="theme-card" class:active=active style=style>
            <button class="theme-card-pick" aria-pressed=move || active.get().to_string() on:click=move |_| choose(None)>
                <CardView />
                <div class="theme-card-name">{name}</div>
            </button>
            {if two {
                view! {
                    <div class="theme-modes">
                        {MODES.into_iter().map(|(mode, key, title)| {
                            let on = move || active.get() && draft.with(|p| p.theme == mode);
                            view! {
                                <button class="theme-mode" class:on=on aria-pressed=move || on().to_string()
                                    title=move || t(title, lang()) on:click=move |_| choose(Some(mode))>
                                    {move || t(key, lang())}
                                </button>
                            }
                        }).collect_view()}
                    </div>
                }.into_any()
            } else {
                view! { <div class="theme-only">{move || t(only, lang())}</div> }.into_any()
            }}
        </div>
    }
}

/// The cards: the built-in themes, the user's `files` (name and CSS), and the
/// theme shown when its file is missing (in the colours in effect).
#[component]
pub fn ThemeCards(draft: RwSignal<Prefs>, files: RwSignal<Vec<(String, String)>>) -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let lang = move || ctx.lang.get();
    let card = move |file: String, css: String| {
        let name = file.trim_end_matches(".css").to_string();
        view! { <ThemeCard theme=Theme::file(&file, &css) name=Signal::derive(move || name.clone()) css draft /> }
    };
    let missing = Memo::new(move |_| {
        let light = ctx.ui.system_light.get();
        let id = draft.with(|p| shown(p, light).to_string());
        (crate::theme::builtin(&id).is_none() && !files.with(|f| f.iter().any(|(n, _)| *n == id))).then_some(id)
    });
    view! {
        <div class="theme-cards">
            {BUILTINS.iter().map(|&(key, light, dark)| {
                let theme = Theme { light: light.map(Into::into), dark: dark.map(Into::into) };
                view! { <ThemeCard theme name=Signal::derive(move || t(key, lang()).to_string()) draft /> }
            }).collect_view()}
            {move || files.get().into_iter().map(|(file, css)| card(file, css)).collect_view()}
            {move || missing.get().map(|file| card(file, String::new()))}
        </div>
    }
}
