//! Where other pages name the active page without a link: each opens there, or
//! is made a link.

use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

use orgamnesia_core::MentionHit;

use crate::{
    actions,
    i18n::t,
    invoke,
    keybindings::after_ms,
    state::{AppCtx, FileEntry, Goto},
};

/// Unlinked mentions of the active page.
#[component]
pub fn MentionsFrame() -> impl IntoView {
    let ctx = expect_context::<AppCtx>();

    // Refreshed (debounced) when another page becomes active or the links of the project change
    let mentions = RwSignal::new(Vec::<MentionHit>::new());
    let seq = StoredValue::new(0u32);
    Effect::new(move |_| {
        ctx.project.links_version.track();
        ctx.pref(|p| p.case_insensitive_links);
        let page = ctx.work.active_tab_data().map(|t| t.path);
        let n = seq.get_value() + 1;
        seq.set_value(n);
        let Some(page) = page else { mentions.set(vec![]); return };
        after_ms(150, move || {
            if seq.try_get_value() != Some(n) { return; }
            spawn_local(async move {
                if let Ok(list) = invoke::get_unlinked_mentions(&page).await
                    && seq.try_get_value() == Some(n) && mentions.try_get_untracked().is_some_and(|m| m != list)
                {
                    mentions.set(list);
                }
            });
        });
    });

    let open_mention = move |m: MentionHit| {
        actions::open_file(ctx, FileEntry { name: m.page, path: m.path, ..Default::default() }, Some(Goto::Range(m.start, m.end)));
    };
    // The page writing it changed (in its tab when open): the list follows the links
    let link_mention = move |m: MentionHit| {
        let syntax = ctx.tags().links(orgamnesia_core::Format::of_page(&m.path));
        let format = orgamnesia_core::Format::of_page(&m.path);
        // Written as the settings say (`file:` in org-mode's style)
        let m = MentionHit { target: ctx.with_link_writer(&m.path, |w| w.target(&m.target, None)), ..m };
        actions::change_page(ctx, m.path.clone(), move |text| {
            orgamnesia_core::mentions::link(text, m.start, m.end, &m.text, &m.target, format, syntax)
        }, || {});
    };

    view! {
        <div class="frame frame-grow panel-section" data-frame="mentions">
            <super::CloseFrame frame=orgamnesia_core::Frame::Mentions />
            <div class="panel-header">{move || {
                let n = mentions.with(Vec::len);
                let head = t("unlinked_mentions", ctx.lang.get());
                if n == 0 { head.to_string() } else { format!("{head} ({n})") }
            }}</div>
            <div class="panel-body">
                {move || {
                    let ms = mentions.get();
                    let lang = ctx.lang.get();
                    if ms.is_empty() {
                        return view! { <p class="no-backlinks">{t("no_unlinked_mentions", lang)}</p> }.into_any();
                    }
                    ms.into_iter().map(|m| {
                        let (m1, m2) = (m.clone(), m.clone());
                        view! {
                            <div class="mention-item list-item" role="button" tabindex="0" title=m.context.clone()
                                on:keydown=crate::a11y::list_item_keys
                                on:click=move |_| open_mention(m1.clone())>
                                <span class="mention-page">{m.page.clone()}</span>
                                <span class="mention-context">{m.context.clone()}</span>
                                <button class="mention-link" title=t("link_mention_title", lang)
                                    on:click=move |e| { e.stop_propagation(); link_mention(m2.clone()); }>
                                    {t("link_mention", lang)}
                                </button>
                            </div>
                        }
                    }).collect_view().into_any()
                }}
            </div>
        </div>
    }
}
