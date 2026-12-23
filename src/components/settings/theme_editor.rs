//! The theme editor of the settings: the colours of a theme file of the user's,
//! one row each (picker and value), seen at once in the app, saved to the file.

use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

use orgamnesia_core::theme::{colors, hex6, set_color};

use crate::{i18n::t, invoke, state::AppCtx};

/// The label key of a colour the built-in themes set, if it is one of them.
fn label_key(name: &str) -> Option<&'static str> {
    Some(match name {
        "bg" => "theme_color_bg", "bg2" => "theme_color_bg2", "bg3" => "theme_color_bg3",
        "border" => "theme_color_border", "fg" => "theme_color_fg", "fg-dim" => "theme_color_fg_dim",
        "fg-strong" => "theme_color_fg_strong", "accent" => "theme_color_accent", "accent2" => "theme_color_accent2",
        "link" => "theme_color_link", "green" => "theme_color_green", "yellow" => "theme_color_yellow",
        "orange" => "theme_color_orange", "red" => "theme_color_red", "purple" => "theme_color_purple",
        "cyan" => "theme_color_cyan", "diff-add" => "theme_color_diff_add", "diff-del" => "theme_color_diff_del",
        "diff-hunk" => "theme_color_diff_hunk", "git-ours" => "theme_color_git_ours",
        "git-theirs" => "theme_color_git_theirs", "git-conflict" => "theme_color_git_conflict",
        _ => return None,
    })
}

/// The editor of the theme file `file`, whose CSS was `original` when opened.
/// Closing without saving puts `original` back in effect; `on_close` then runs.
#[component]
pub fn ThemeEditor(file: String, original: String, on_close: Callback<()>) -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let lang = move || ctx.lang.get();
    let css = RwSignal::new(original.clone());
    let saved = RwSignal::new(original.clone());
    let file = StoredValue::new(file);
    let original = StoredValue::new(original);
    let change = move |name: String, value: String| {
        css.update(|c| *c = set_color(c, &name, &value));
        crate::theme::set_css(&css.get_untracked());
    };
    let save = move |_| spawn_local(async move {
        let text = css.get_untracked();
        match invoke::write_theme(&file.get_value(), &text).await {
            Ok(()) => {
                saved.set(text);
                ctx.notify_t("theme_saved", &file.get_value());
            }
            Err(e) => ctx.error("theme_error", &e),
        }
    });
    // Back to the file as last saved (or as opened)
    let close = move |_| {
        crate::theme::set_css(&saved.get_untracked());
        on_close.run(());
    };
    let reset = move |_| {
        css.set(original.get_value());
        crate::theme::set_css(&original.get_value());
    };
    view! {
        <div class="theme-editor">
            <div class="theme-editor-head">
                <strong>{move || format!("{} {}", t("theme_edit_title", lang()), file.get_value().trim_end_matches(".css"))}</strong>
                <span class="setting-hint">{move || t("theme_edit_hint", lang())}</span>
            </div>
            <div class="theme-colors">
                // The rows once (a picker being dragged keeps its element); their values follow
                {colors(&original.get_value()).into_iter().map(|(name, _)| {
                    let name = StoredValue::new(name);
                    let label = move || {
                        let n = name.get_value();
                        label_key(&n).map(|k| t(k, lang()).to_string()).unwrap_or(n)
                    };
                    let value = move || colors(&css.get()).into_iter().find(|(n, _)| *n == name.get_value()).map(|(_, v)| v).unwrap_or_default();
                    let id = format!("theme-color-{}", name.get_value());
                    view! {
                        <div class="theme-color">
                            <input type="color" id=id.clone() aria-label=label
                                disabled=move || hex6(&value()).is_none()
                                prop:value=move || hex6(&value()).unwrap_or_else(|| "#000000".into())
                                on:input=move |e| change(name.get_value(), event_target_value(&e)) />
                            <label for=id>{label}<code>{format!("--{}", name.get_value())}</code></label>
                            <input type="text" class="setting-input theme-color-value" spellcheck="false"
                                prop:value=value
                                on:change=move |e| change(name.get_value(), event_target_value(&e)) />
                        </div>
                    }
                }).collect_view()}
            </div>
            <div class="setting-input-row">
                <button class="btn-primary" disabled=move || css.with(|c| saved.with(|s| c == s)) on:click=save>{move || t("theme_edit_save", lang())}</button>
                <button class="btn-secondary" on:click=reset>{move || t("theme_edit_reset", lang())}</button>
                <button class="btn-secondary" on:click=close>{move || t("close", lang())}</button>
            </div>
        </div>
    }
}
