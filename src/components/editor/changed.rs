//! The lines changed since the last commit (git extension), marked beside their
//! number: the page as it is typed beside its text in that commit. A click on a
//! mark shows what was there, with a button putting it back.

use std::collections::HashSet;

use leptos::prelude::*;
use orgamnesia_core::diff::{block_at, blocks, changed_lines, revert, Block};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;

use super::{dom::{caret, Textarea}, pane::Pane};
use crate::{i18n::t, invoke};

/// The lines (from 0) of the page changed; none when they aren't marked. Its text
/// in the last commit is kept in the pane.
pub fn lines(pane: Pane) -> Memo<HashSet<usize>> {
    let ctx = pane.ctx;
    let committed = pane.committed;
    let on = Memo::new(move |_| crate::git::history_available(ctx));
    let marked = Memo::new(move |_| ctx.pref(|p| p.git_changed_lines && p.show_line_numbers));
    let seq = StoredValue::new(0u32);
    Effect::new(move |_| {
        // Read again when the git state moves: a commit, a pull, another branch
        ctx.project.git.track();
        let n = seq.get_value() + 1;
        seq.set_value(n);
        if !on.get() { committed.set(None); return; }
        let path = pane.path.get_value();
        spawn_local(async move {
            let text = invoke::git_committed(&path).await.ok().flatten();
            // Only the answer to the last question counts
            if seq.try_get_value() == Some(n) && committed.with_untracked(|c| *c != text) { committed.set(text); }
        });
    });
    Memo::new(move |_| {
        if !marked.get() { return HashSet::new(); }
        committed.with(|old| old.as_ref()
            .map(|old| pane.content.with(|new| changed_lines(old, new).into_iter().collect()))
            .unwrap_or_default())
    })
}

/// The block shown over the page, and where.
pub type Shown = RwSignal<Option<(i32, i32, Block)>>;

/// The line (from 0) of the mark, or its number, under the mouse.
pub fn mark_at(wrap: &web_sys::HtmlElement, x: f64, y: f64) -> Option<usize> {
    let marks = wrap.query_selector_all(".ln.changed").ok()?;
    (0..marks.length()).filter_map(|i| marks.item(i)?.dyn_into::<web_sys::Element>().ok()).find_map(|m| {
        let r = m.get_bounding_client_rect();
        let inside = x >= r.left() - 4.0 && x <= r.right() && y >= r.top() && y <= r.bottom();
        if inside { m.text_content()?.parse::<usize>().ok()?.checked_sub(1) } else { None }
    })
}

/// A click on the mark of a changed line: its block shown. Whether it was one.
pub fn click(pane: Pane, wrap: &web_sys::HtmlElement, e: &web_sys::MouseEvent, shown: Shown) -> bool {
    let Some(line) = mark_at(wrap, e.client_x() as f64, e.client_y() as f64) else { return false };
    // The first one from there: under a fold, it is further down
    let block = all(pane).into_iter().find(|b| !b.new.is_empty() && b.new.end > line);
    shown.set(block.map(|b| (e.client_x(), e.client_y(), b)));
    true
}

fn all(pane: Pane) -> Vec<Block> {
    pane.committed.with_untracked(|old| old.as_ref().map(|old| pane.content.with_untracked(|page| blocks(old, page)))).unwrap_or_default()
}

/// The block changed at the caret.
pub fn at_caret(pane: Pane, el: &Textarea) -> Option<Block> {
    let pos = pane.page_pos(el, caret(el));
    let line = pane.content.with_untracked(|c| c.chars().take(pos).filter(|&c| c == '\n').count());
    block_at(&all(pane), line).cloned()
}

/// The block changed at the caret put back as in the last commit; said when there is none.
pub fn revert_at_caret(pane: Pane, el: &Textarea) {
    match at_caret(pane, el) {
        Some(b) => put_back(pane, &b),
        None => pane.ctx.notify_t("git_no_block", ""),
    }
}

/// `block` put back as in the last commit, as an edit: undo takes it back.
fn put_back(pane: Pane, block: &Block) {
    // The page, or the last commit, may have changed since it was shown
    if !all(pane).contains(block) { return; }
    let Some(old) = pane.committed.get_untracked() else { return };
    let page = pane.content.get_untracked();
    let (a, b, with) = revert(&old, &page, block);
    let grown = with.chars().count() as isize - (b - a) as isize;
    // A fold hiding some of it opens, those below move
    pane.folds.update(|f| {
        f.retain(|&(x, y)| if a < b { !(x < b && y > a) } else { !(x < a && a <= y) });
        for f in f.iter_mut().filter(|f| f.0 >= b) { *f = (f.0.saturating_add_signed(grown), f.1.saturating_add_signed(grown)); }
    });
    let text = page.chars().take(a).chain(with.chars()).chain(page.chars().skip(b)).collect();
    pane.mark.set(None);
    pane.set_page(text, a);
    pane.focus();
}

/// The block clicked: its lines in the last commit, and the button putting them back.
pub fn popup(pane: Pane, shown: Shown) -> impl IntoView {
    let ctx = pane.ctx;
    let close = move || { shown.set(None); pane.focus(); };
    move || shown.get().map(|(x, y, block)| {
        let lang = ctx.lang.get();
        let old: Vec<String> = pane.committed.with_untracked(|c| c.iter()
            .flat_map(|c| c.lines().skip(block.old.start).take(block.old.len())).map(String::from).collect());
        let button = NodeRef::<leptos::html::Button>::new();
        Effect::new(move |_| if let Some(b) = button.get() { let _ = b.focus(); });
        view! {
            <div class="ctx-overlay" on:click=move |_| close()
                on:contextmenu=move |e: web_sys::MouseEvent| { e.prevent_default(); close(); } />
            <div class="ctx-menu block-popup" role="dialog" aria-label=t("git_before", lang)
                style=format!("left:{x}px;top:min({y}px, calc(100vh - 340px))")
                on:keydown=move |e: web_sys::KeyboardEvent| { e.stop_propagation(); if e.key() == "Escape" { close(); } }>
                <span class="setting-hint">{t(if old.is_empty() { "git_block_added" } else { "git_before" }, lang)}</span>
                {(!old.is_empty()).then(|| view! {
                    <pre class="diff-view">{old.into_iter().map(|l| view! { <div class="diff-line diff-del">{l}</div> }).collect_view()}</pre>
                })}
                <button node_ref=button class="btn-secondary" title=ctx.with_shortcut("shortcut_git_revert_block", "git_revert_block")
                    on:click=move |_| { shown.set(None); put_back(pane, &block); }>
                    {format!("↶ {}", t("git_revert_block", lang))}
                </button>
            </div>
        }
    })
}
