//! The tab of the extensions: a grid of cards, one per extension (its emoji,
//! name, what it does, its switch; its shortcut once open); a click on a card opens it
//! across the grid, as an accordion, on the settings of the extension.

use super::*;
use super::extensions::{BloomConfig, GitConfig, JournalConfig, TerminalConfig};
use super::ext_s3::S3Config;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ext { Git, OrgBloom, Graph, Terminal, Journal, S3 }

/// What a card shows of its extension.
struct Card {
    ext: Ext,
    emoji: &'static str,
    /// An image in place of the emoji: SVG markup (public/images/extensions/, see CREDITS.md).
    image: Option<&'static str>,
    /// The name: a text key, or (`Err`) the same in every language (`Git`).
    name: Result<&'static str, &'static str>,
    desc: &'static str,
    get: fn(&Prefs) -> bool,
    set: fn(&mut Prefs, bool),
    /// The explanation, at the top of its settings.
    hint: &'static str,
    /// The action whose shortcut the card shows (and the hint's `{key}`).
    shortcut: Option<&'static str>,
}

const CARDS: [Card; 6] = [
    Card { ext: Ext::Git, emoji: "🌿", image: Some(include_str!("../../../../public/images/extensions/git.svg")), name: Err("Git"), desc: "ext_git_desc", get: |p| p.git_ext, set: |p, v| p.git_ext = v, hint: "git_ext_hint", shortcut: Some("git_commit") },
    Card { ext: Ext::OrgBloom, emoji: "🌸", image: None, name: Err("org-bloom"), desc: "ext_org_bloom_desc", get: |p| p.org_bloom, set: |p, v| p.org_bloom = v, hint: "org_bloom_hint", shortcut: None },
    Card { ext: Ext::Graph, emoji: "🕸️", image: None, name: Ok("ext_graph"), desc: "ext_graph_desc", get: |p| p.graph, set: |p, v| p.graph = v, hint: "graph_hint", shortcut: Some("graph") },
    Card { ext: Ext::Terminal, emoji: "💻", image: Some(include_str!("../../../../public/images/extensions/terminal.svg")), name: Err("Terminal"), desc: "ext_terminal_desc", get: |p| p.terminal, set: |p, v| p.terminal = v, hint: "terminal_hint", shortcut: Some("terminal") },
    Card { ext: Ext::Journal, emoji: "📅", image: None, name: Ok("ext_journal"), desc: "ext_journal_desc", get: |p| p.journal, set: |p, v| p.journal = v, hint: "journal_hint", shortcut: Some("journal") },
    Card { ext: Ext::S3, emoji: "🪣", image: None, name: Err("S3"), desc: "ext_s3_desc", get: |p| p.s3.enabled, set: |p, v| p.s3.enabled = v, hint: "s3_hint", shortcut: Some("s3_sync") },
];

/// The extensions, as cards.
#[component]
pub fn ExtensionsTab(draft: RwSignal<Prefs>) -> impl IntoView {
    // The card open on its settings
    let open = RwSignal::new(None::<Ext>);
    view! {
        <div class="tab-content">
            <div class="ext-grid">
                {CARDS.iter().map(|card| view! { <ExtCard draft open card /> }).collect_view()}
            </div>
        </div>
    }
}

#[component]
fn ExtCard(draft: RwSignal<Prefs>, open: RwSignal<Option<Ext>>, card: &'static Card) -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let lang = move || ctx.lang.get();
    let ext = card.ext;
    let is_open = move || open.get() == Some(ext);
    let on = move || draft.with(card.get);
    // org-bloom does not run on Windows
    let locked = ext == Ext::OrgBloom && crate::preferences::on_windows();
    let name = move || match card.name { Ok(key) => t(key, lang()), Err(name) => name };
    let hint = move || {
        let h = t(if locked { "org_bloom_windows" } else { card.hint }, lang());
        h.replace("{key}", &card.shortcut.and_then(|id| ctx.shortcut(id)).unwrap_or_else(|| "—".into()))
    };
    let body_id = format!("ext-body-{}", CARDS.iter().position(|c| c.ext == ext).unwrap_or(0));
    view! {
        <div class="ext-card" class:open=is_open class:on=on>
            <div class="ext-head">
                <button class="ext-open" aria-expanded=move || is_open().to_string() aria-controls=body_id.clone()
                    title=move || t("ext_configure", lang())
                    on:click=move |_| open.update(|o| *o = if *o == Some(ext) { None } else { Some(ext) })>
                    {match card.image {
                        Some(svg) => view! { <span class="ext-emoji ext-image" aria-hidden="true" inner_html=svg></span> }.into_any(),
                        None => view! { <span class="ext-emoji" aria-hidden="true">{card.emoji}</span> }.into_any(),
                    }}
                    <span class="ext-text">
                        <span class="ext-name">{name}</span>
                        <span class="ext-desc">{move || t(card.desc, lang())}</span>
                        // Says that the card opens (the graph's only explains it)
                        <span class="ext-more">
                            {(ext != Ext::Graph).then(|| view! { <span>{move || t("ext_settings", lang())}</span> })}
                            <span class="ext-chevron" aria-hidden="true">"›"</span>
                        </span>
                    </span>
                    // The shortcut only once open: folded, the card keeps room for its name
                    {move || is_open().then(|| card.shortcut.and_then(|id| ctx.shortcut(id))).flatten().map(|k| view! { <kbd class="ext-key">{k}</kbd> })}
                </button>
                <label class="toggle-switch" title=name>
                    <input type="checkbox" aria-label=name
                        prop:disabled=locked
                        prop:checked=on
                        on:change=move |e| draft.update(|p| (card.set)(p, event_target_checked(&e))) />
                    <span class="toggle-slider"></span>
                </label>
            </div>
            {move || is_open().then(|| view! {
                <div class="ext-body" id=body_id.clone()>
                    // Its title and what it does, above its settings (as the themes' tab)
                    <div class="setting-row ext-title">
                        <label>{name}</label>
                        <p class="setting-hint">{hint}</p>
                    </div>
                    {match ext {
                        Ext::Git => view! { <GitConfig draft /> }.into_any(),
                        Ext::OrgBloom => view! { <BloomConfig draft /> }.into_any(),
                        Ext::Terminal => view! { <TerminalConfig draft /> }.into_any(),
                        Ext::Journal => view! { <JournalConfig draft /> }.into_any(),
                        Ext::S3 => view! { <S3Config draft /> }.into_any(),
                        Ext::Graph => view! { <p class="setting-hint">{move || t("ext_nothing_to_set", lang())}</p> }.into_any(),
                    }}
                </div>
            })}
        </div>
    }
}
