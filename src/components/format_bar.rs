//! The formatting bar of the page title (`format_bar`): bold, italic, underlined, link,
//! image, date, lists, quote… Each button does what its shortcut does, at the cursor of the page.

use leptos::prelude::*;
use orgamnesia_core::edit::LineKind;

use super::frames::change;
use crate::{i18n::t, keybindings::EditorAction, state::{AppCtx, Goto}};

/// What a button does: an editing action with its label, its shortcut's id and its letter
/// or drawing. The kinds of lines (`LINES`) go before the last group.
const ACTIONS: [&[(EditorAction, &str, &str, &str)]; 4] = [
    &[
        (EditorAction::Undo, "shortcut_undo_edit", "undo",
            "<svg viewBox='0 0 24 24'><path d='M8 4L4 8l4 4M4 8h10a5.5 5.5 0 0 1 0 11h-4'/></svg>"),
        (EditorAction::Redo, "shortcut_redo", "redo",
            "<svg viewBox='0 0 24 24'><path d='M16 4l4 4-4 4M20 8H10a5.5 5.5 0 0 0 0 11h4'/></svg>"),
    ],
    &[
        (EditorAction::Bold, "shortcut_bold", "bold", "<b>B</b>"),
        (EditorAction::Italic, "shortcut_italic", "italic", "<i>I</i>"),
        (EditorAction::Underline, "shortcut_underline", "underline", "<u>U</u>"),
        (EditorAction::Strikethrough, "shortcut_strikethrough", "strikethrough", "<s>S</s>"),
    ],
    &[
        (EditorAction::InsertLink, "shortcut_insert_link", "insert_link",
            "<svg viewBox='0 0 24 24'><path d='M10 14a4 4 0 0 0 6 .4l3-3a4 4 0 0 0-5.7-5.7L12 7M14 10a4 4 0 0 0-6-.4l-3 3a4 4 0 0 0 5.7 5.7L12 17'/></svg>"),
        (EditorAction::InsertImage, "image_add", "insert_image",
            "<svg viewBox='0 0 24 24'><rect x='3' y='4' width='18' height='16' rx='2'/><circle cx='9' cy='10' r='1.8'/><path d='M21 16l-5-5-9 9'/></svg>"),
        (EditorAction::InsertDate, "shortcut_insert_date", "insert_date",
            "<svg viewBox='0 0 24 24'><rect x='4' y='5' width='16' height='15' rx='2'/><path d='M4 10h16M8 3v4M16 3v4'/></svg>"),
        (EditorAction::InsertFootnote, "shortcut_insert_footnote", "insert_footnote", "<span>x<sup>1</sup></span>"),
    ],
    &[
        (EditorAction::Quote, "shortcut_quote", "quote",
            "<svg viewBox='0 0 24 24'><path d='M4 5v14M9 7h11M9 12h11M9 17h7'/></svg>"),
        (EditorAction::Comment, "shortcut_comment", "comment",
            "<svg viewBox='0 0 24 24'><path d='M4 5h16v11H11l-4 4v-4H4z'/></svg>"),
    ],
];

const LINES: [(LineKind, &str, &str); 4] = [
    (LineKind::Bullets, "list_bullets",
        "<svg viewBox='0 0 24 24'><path d='M9 6h11M9 12h11M9 18h11M4 6h.01M4 12h.01M4 18h.01'/></svg>"),
    (LineKind::Numbers, "list_numbers",
        "<svg viewBox='0 0 24 24'><path d='M10 6h10M10 12h10M10 18h10M4 4l1.5-1v6M3.5 15.5c.5-1.5 3-1 2.5.5L3.5 20H6.5'/></svg>"),
    (LineKind::Checkboxes, "list_checkboxes",
        "<svg viewBox='0 0 24 24'><path d='M12 6h8M12 17h8M3 6l2 2 4-4'/><rect x='3' y='14' width='6' height='6' rx='1'/></svg>"),
    (LineKind::Headline, "line_headline", "<b>H</b>"),
];

/// The bar of the page at `path`; always there, or only while the mouse is on the title (`hover`).
#[component]
pub fn FormatBar(path: String, hover: bool) -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let path = StoredValue::new(path);
    let run = move |goto: Goto| ctx.work.goto.set(Some((path.get_value(), goto)));
    let group = move |actions: &'static [(EditorAction, &'static str, &'static str, &'static str)]| {
        actions.iter().map(|&(action, label, id, icon)| view! {
            <button data-shortcut=id title=move || ctx.with_shortcut(label, id) aria-label=move || t(label, ctx.lang.get())
                on:click=move |_| run(Goto::Action(action)) inner_html=icon />
        }).collect_view()
    };
    let close_label = move || t("format_bar_close", ctx.lang.get());
    let [history, emphasis, inserts, blocks] = ACTIONS;
    view! {
        <div
            class=if hover { "format-bar hover" } else { "format-bar" }
            role="toolbar"
            aria-label=move || t("format_bar", ctx.lang.get())
            // The page keeps the keyboard and its selection
            on:mousedown=|e: web_sys::MouseEvent| e.prevent_default()
            // The title's menu is not the bar's
            on:contextmenu=|e: web_sys::MouseEvent| { e.prevent_default(); e.stop_propagation(); }
        >
            {group(history)}
            <span class="format-sep" />
            {group(emphasis)}
            <span class="format-sep" />
            {group(inserts)}
            <span class="format-sep" />
            {LINES.iter().map(|&(kind, label, icon)| view! {
                <button title=move || t(label, ctx.lang.get()) aria-label=move || t(label, ctx.lang.get())
                    on:click=move |_| run(Goto::Lines(kind)) inner_html=icon />
            }).collect_view()}
            <span class="format-sep" />
            {group(blocks)}
            <span class="format-sep" />
            <button class="format-close" title=close_label aria-label=close_label on:click=move |_| close(ctx)>"×"</button>
        </div>
    }
}

/// The bar hidden, as in Settings › Display; the status bar offers to undo it.
fn close(ctx: AppCtx) {
    let was = ctx.pref_untracked(|p| p.format_bar.clone());
    change(ctx, |p| p.format_bar = "off".into());
    ctx.notify_undo(t("format_bar_closed", ctx.lang.get_untracked()), move || {
        let was = was.clone();
        change(ctx, |p| p.format_bar = was);
    });
}
