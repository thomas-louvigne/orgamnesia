//! The card of the setting `org_compatible` (org-mode, Orgzly, Bloom), set apart
//! at the top of the Links tab: the setting, what it does, and what
//! Orgzly reads of the project only when told to (the pages in folders).

use leptos::prelude::*;

use super::fields::Check;
use crate::{i18n::t, state::{AppCtx, Prefs}};

#[component]
pub fn OrgCompatCard(draft: RwSignal<Prefs>) -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let lang = move || ctx.lang.get();
    let on = move || draft.with(|p| p.org_compatible);
    let folders = Memo::new(move |_| {
        let vault = ctx.project.vault_path.get().unwrap_or_default();
        ctx.project.files.with(|f| orgamnesia_core::pages::page_folders(f, &vault))
    });
    view! {
        <div class="compat-card" class:on=on>
            <div class="compat-title">
                <span class="compat-icon">"🦄"</span>
                <span>{move || t("org_compatible_title", lang())}</span>
                <span class="graph-beta">{move || t("graph_beta", lang())}</span>
            </div>
            <span class="compat-desc">{move || t("org_compatible_desc", lang())}</span>
            <Check draft get=|p| p.org_compatible set=|p, v| p.org_compatible = v
                label="org_compatible" hint="org_compatible_hint" />
            <Check draft get=|p| p.org_id_links set=|p, v| p.org_id_links = v
                label="org_id_links" hint="org_id_links_hint" sub=true disabled=|p| !p.org_compatible />
            <Show when=move || on() && folders.with(|f| !f.is_empty())>
                <div class="compat-warn">
                    <span>{move || t("org_compatible_folders", lang())}</span>
                    <ul>{move || folders.get().into_iter().map(|f| view! { <li>{format!("{f}/")}</li> }).collect_view()}</ul>
                </div>
            </Show>
        </div>
    }
}
