//! The card of the setting `org_compatible` (org-mode, Orgzly, Bloom), set apart
//! at the top of the Links tab: the setting, what it does, and what
//! stands in its way in the project (file names Orgzly can't tell apart).

use leptos::prelude::*;

use super::fields::Check;
use crate::{i18n::t, state::{AppCtx, Prefs}};

#[component]
pub fn OrgCompatCard(draft: RwSignal<Prefs>) -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let lang = move || ctx.lang.get();
    let on = move || draft.with(|p| p.org_compatible);
    // Orgzly finds the page of a `file:` link by its file name alone
    let twins = move || {
        let groups = ctx.project.files.with(|f| orgamnesia_core::pages::same_file_names(f));
        groups.iter().map(|names| names.join(" · ")).collect::<Vec<_>>()
    };
    view! {
        <div class="compat-card" class:on=on>
            <div class="compat-title">
                <span class="compat-icon">"🦄"</span>
                <span>{move || t("org_compatible_title", lang())}</span>
            </div>
            <span class="compat-desc">{move || t("org_compatible_desc", lang())}</span>
            <Check draft get=|p| p.org_compatible set=|p, v| p.org_compatible = v
                label="org_compatible" hint="org_compatible_hint" />
            <Show when=move || on() && !twins().is_empty()>
                <div class="compat-warn">
                    <span>{move || t("org_compatible_twins", lang())}</span>
                    <ul>{move || twins().into_iter().map(|g| view! { <li>{g}</li> }).collect_view()}</ul>
                </div>
            </Show>
        </div>
    }
}
