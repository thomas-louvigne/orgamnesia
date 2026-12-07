//! Keyboard access to the panels around the editor: moving between the regions
//! of the window (F6) and through the items of their lists.

use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, KeyboardEvent};

/// The regions F6 cycles through, in the order of the window.
const REGIONS: &str = ".side-column, .editor-area";

/// What takes the focus when a region is entered: the open page in the list, else
/// the first item, the editor's text, or the first field.
const ENTRY: &[&str] = &[".file-item.active", "textarea", ".list-item", "input", "button"];

/// Give the focus to the next (or previous) region of the window: the left column,
/// each editor pane, the right column.
pub fn cycle_region(forward: bool) {
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else { return };
    let Ok(list) = doc.query_selector_all(REGIONS) else { return };
    let regions: Vec<Element> = (0..list.length())
        .filter_map(|i| list.item(i)?.dyn_into::<Element>().ok())
        .collect();
    if regions.is_empty() { return; }
    let active = doc.active_element();
    let current = active.and_then(|a| regions.iter().position(|r| r.contains(Some(&a))));
    let n = regions.len();
    let next = match current {
        Some(i) if forward => (i + 1) % n,
        Some(i) => (i + n - 1) % n,
        None if forward => 0,
        None => n - 1,
    };
    let region = &regions[next];
    let target = ENTRY.iter()
        .find_map(|sel| region.query_selector(sel).ok().flatten())
        .and_then(|el| el.dyn_into::<HtmlElement>().ok());
    if let Some(el) = target { let _ = el.focus(); }
}

/// Bring the frame `frame` into view and give the focus to its first item (the
/// shortcuts of the TODO, tags, backlinks and broken links frames); said when
/// the settings hide it.
pub fn focus_frame(ctx: crate::state::AppCtx, frame: orgamnesia_core::Frame) {
    if !ctx.pref_untracked(|p| p.frame_shown(frame)) {
        ctx.notify_t("frame_off", "");
        return;
    }
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else { return };
    let Ok(Some(el)) = doc.query_selector(&format!("[data-frame='{}']", frame.id())) else { return };
    el.scroll_into_view();
    // The page open in the list of the pages, else the first item
    let target = [".file-item.active", ".file-item", ".list-item", "button", "input", "a"].iter()
        .find_map(|sel| el.query_selector(sel).ok().flatten())
        .and_then(|el| el.dyn_into::<HtmlElement>().ok());
    if let Some(t) = target { let _ = t.focus(); }
}

/// Show in the tags frame the pages and headlines tagged `tag` (a click on a tag
/// in the text): the frame flashes, the caret goes to its search with the tag
/// selected. `false` when the frame is not in the window (hidden, zen mode).
pub fn reveal_tag(ctx: crate::state::AppCtx, tag: String) -> bool {
    use leptos::prelude::*;
    let frame = orgamnesia_core::Frame::Tags;
    if ctx.ui.zen.get_untracked() || !ctx.pref_untracked(|p| p.frame_shown(frame)) { return false; }
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else { return false };
    let Ok(Some(el)) = doc.query_selector(&format!("[data-frame='{}']", frame.id())) else { return false };
    ctx.show_tag(tag);
    el.scroll_into_view();
    // Restart the flash: the class off, a reflow, the class back
    let _ = el.class_list().remove_1("tag-flash");
    let _ = el.dyn_ref::<HtmlElement>().map(HtmlElement::offset_width);
    let _ = el.class_list().add_1("tag-flash");
    // Once the field shows the new search (and the click that led here is over)
    crate::keybindings::after_ms(30, move || {
        if let Ok(Some(input)) = el.query_selector(".tag-search:not(.tag-add) input")
            && let Ok(input) = input.dyn_into::<web_sys::HtmlInputElement>()
        {
            let _ = input.focus();
            input.select();
        }
        crate::keybindings::after_ms(1500, move || { let _ = el.class_list().remove_1("tag-flash"); });
    });
    true
}

/// Keys on an item of a list (pages, backlinks, tags…): Enter or Space opens it
/// like a click, the arrows go to the item above or below.
pub fn list_item_keys(e: KeyboardEvent) {
    if e.ctrl_key() || e.alt_key() || e.meta_key() { return; }
    let Some(item) = e.current_target().and_then(|t| t.dyn_into::<HtmlElement>().ok()) else { return };
    // Keys typed in a field inside the item (renaming a page) are its own
    if e.target().and_then(|t| t.dyn_into::<HtmlElement>().ok()).is_some_and(|t| t != item) { return; }
    let sibling = |down: bool| {
        let mut el = if down { item.next_element_sibling() } else { item.previous_element_sibling() };
        while let Some(s) = el {
            if s.class_list().contains("list-item") { return s.dyn_into::<HtmlElement>().ok(); }
            el = if down { s.next_element_sibling() } else { s.previous_element_sibling() };
        }
        None
    };
    match e.key().as_str() {
        "Enter" | " " => { e.prevent_default(); item.click(); }
        "ArrowDown" => if let Some(s) = sibling(true) { e.prevent_default(); let _ = s.focus(); },
        "ArrowUp" => if let Some(s) = sibling(false) { e.prevent_default(); let _ = s.focus(); },
        _ => {}
    }
}
