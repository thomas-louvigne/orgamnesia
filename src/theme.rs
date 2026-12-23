//! The theme in effect: the CSS of a theme file put in a `<style id="theme">`
//! after the app's own. `index.html` puts back the last one before the app
//! starts (kept in the webview's storage), so no other colours flash first.

use std::cell::Cell;

use leptos::prelude::*;
use orgamnesia_core::theme::shown;
use wasm_bindgen::{closure::Closure, JsCast};
use wasm_bindgen_futures::spawn_local;

use crate::{invoke, state::{AppCtx, Prefs}, storage};

const DARK: &str = include_str!("../public/css/themes/dark.css");
const LIGHT: &str = include_str!("../public/css/themes/light.css");
/// The CSS of the built-in theme files (listed with their names in `core::theme::BUILTINS`).
const BUILTINS: &[(&str, &str)] = &[
    ("dark", DARK),
    ("light", LIGHT),
    ("fjord", include_str!("../public/css/themes/fjord.css")),
    ("paper", include_str!("../public/css/themes/paper.css")),
    ("dracula", include_str!("../public/css/themes/dracula.css")),
    ("catppuccin", include_str!("../public/css/themes/catppuccin.css")),
    ("catppuccin-latte", include_str!("../public/css/themes/catppuccin-latte.css")),
    ("gruvbox", include_str!("../public/css/themes/gruvbox.css")),
    ("gruvbox-light", include_str!("../public/css/themes/gruvbox-light.css")),
    ("tokyo-night", include_str!("../public/css/themes/tokyo-night.css")),
    ("tokyo-day", include_str!("../public/css/themes/tokyo-day.css")),
    ("solarized", include_str!("../public/css/themes/solarized.css")),
    ("solarized-dark", include_str!("../public/css/themes/solarized-dark.css")),
    ("rose-pine", include_str!("../public/css/themes/rose-pine.css")),
    ("rose-pine-dawn", include_str!("../public/css/themes/rose-pine-dawn.css")),
];
/// The webview's storage key of the CSS in effect (read by `index.html`).
const CACHE_KEY: &str = "theme_css";

/// The CSS of a built-in theme.
pub fn builtin(id: &str) -> Option<&'static str> {
    BUILTINS.iter().find(|(b, _)| *b == id).map(|(_, css)| *css)
}

/// The built-in theme of the system's mode (Day or Night), before the settings are known.
fn system_default() -> &'static str {
    if system_is_light() { LIGHT } else { DARK }
}

fn light_query() -> Option<web_sys::MediaQueryList> {
    web_sys::window()?.match_media("(prefers-color-scheme: light)").ok()?
}

pub fn system_is_light() -> bool {
    light_query().is_some_and(|q| q.matches())
}

pub fn set_css(css: &str) {
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else { return };
    let style = doc.get_element_by_id("theme").or_else(|| {
        let el = doc.create_element("style").ok()?;
        el.set_id("theme");
        doc.head()?.append_child(&el).ok()?;
        Some(el)
    });
    if let Some(style) = style { style.set_text_content(Some(css)); }
    storage::store(CACHE_KEY, css);
}

/// The CSS of the theme `id`: a built-in one, or a file of the user's.
pub async fn css_of(id: &str) -> Result<String, String> {
    match builtin(id) {
        Some(css) => Ok(css.to_string()),
        None => invoke::read_theme(id).await,
    }
}

thread_local! {
    /// Counts the themes asked for: only the last one shows, whichever file is read first.
    static ASKED: Cell<u32> = const { Cell::new(0) };
}

/// Put the theme `id` in effect; one that can't be read leaves the system's built-in one.
fn apply(ctx: AppCtx, id: String) {
    let asked = ASKED.get().wrapping_add(1);
    ASKED.set(asked);
    spawn_local(async move {
        let css = css_of(&id).await;
        if ASKED.get() != asked { return; }
        match css {
            Ok(css) => set_css(&css),
            Err(e) => {
                set_css(system_default());
                ctx.error("theme_error", &e);
            }
        }
    });
}

/// The theme to show: the one tried in the settings, else the one of the settings in effect.
fn wanted(ctx: AppCtx) -> String {
    let light = ctx.ui.system_light.get();
    ctx.ui.theme_tried.get().unwrap_or_else(|| ctx.pref(|p| shown(p, light).to_string()))
}

/// Read again the theme that shows (its file changed).
pub fn reload(ctx: AppCtx) {
    apply(ctx, untrack(|| wanted(ctx)));
}

/// While the settings are open, show the theme of their `draft` at once, before
/// it is applied. When they close, the one in effect comes back.
pub fn preview(ctx: AppCtx, draft: RwSignal<Prefs>) {
    Effect::new(move |_| {
        let light = ctx.ui.system_light.get();
        let id = draft.with(|p| shown(p, light).to_string());
        if ctx.ui.theme_tried.with_untracked(|t| t.as_ref() != Some(&id)) { ctx.ui.theme_tried.set(Some(id)); }
    });
    on_cleanup(move || ctx.ui.theme_tried.set(None));
}

/// Follow the `theme` setting, and for `auto` the system's light or dark mode.
pub fn start(ctx: AppCtx) {
    // A theme file changed on disk: the settings list them again
    invoke::listen(invoke::THEMES_CHANGED, move |()| ctx.ui.themes_version.update(|v| *v += 1));
    // Before the settings are read: what the system asks, unless a theme was kept
    if storage::load(CACHE_KEY).is_none() { set_css(system_default()); }
    // Its first run sees the default settings, not the saved ones yet
    Effect::new(move |prev: Option<()>| {
        let id = wanted(ctx);
        if prev.is_some() { apply(ctx, id); }
    });
    if let Some(query) = light_query() {
        let on_change = Closure::<dyn Fn()>::new(move || ctx.ui.system_light.set(system_is_light()));
        let _ = query.add_event_listener_with_callback("change", on_change.as_ref().unchecked_ref());
        // Listens as long as the app runs
        on_change.forget();
    }
}
