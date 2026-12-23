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

/// What `Tab` reaches in a dialog.
const FOCUSABLE: &str = "button:not([disabled]), input:not([disabled]), select, textarea, a[href]";
/// Marks what had the focus before a dialog, to give it back.
const BEFORE: &str = "data-before-dialog";
/// The same, before a context menu.
const BEFORE_MENU: &str = "data-before-menu";

/// To call when the dialog `root` is built: the keyboard comes to it (to the
/// element with `data-first`, else the first one), `Tab` stays in it, and the
/// focus goes back where it was once it closes.
pub fn hold_focus(root: leptos::prelude::NodeRef<leptos::html::Div>) {
    use leptos::{ev, prelude::*};
    let inside = move |sel: &str| -> Vec<HtmlElement> {
        let Some(list) = root.try_get_untracked().flatten().and_then(|r| r.query_selector_all(sel).ok()) else { return vec![] };
        (0..list.length()).filter_map(|i| list.item(i)?.dyn_into().ok()).collect()
    };
    if let Some(el) = document().active_element().filter(|el| el.tag_name() != "BODY") { let _ = el.set_attribute(BEFORE, ""); }
    Effect::new(move |_| {
        if root.get().is_none() { return; }
        // After the key that opened the dialog: held or released, it must not press the button
        crate::keybindings::after_ms(0, move || {
            // Closed meanwhile: nothing to focus
            let Some(root) = root.try_get_untracked().flatten() else { return };
            if root.contains(document().active_element().as_deref()) { return; }
            if let Some(el) = inside("[data-first]").into_iter().chain(inside(FOCUSABLE)).next() { let _ = el.focus(); }
        });
    });
    let tab = window_event_listener(ev::keydown, move |e: KeyboardEvent| {
        if e.key() != "Tab" || e.default_prevented() { return; }
        let all = inside(FOCUSABLE);
        let (Some(first), Some(last)) = (all.first(), all.last()) else { return };
        let active = document().active_element();
        let at = all.iter().position(|el| active.as_deref() == Some(el));
        let to = match at {
            None => first,
            Some(0) if e.shift_key() => last,
            Some(i) if i + 1 == all.len() && !e.shift_key() => first,
            _ => return,
        };
        e.prevent_default();
        let _ = to.focus();
    });
    on_cleanup(move || {
        tab.remove();
        // Once the dialog is gone, unless what it did took the focus elsewhere
        crate::keybindings::after_ms(0, || {
            let Ok(Some(el)) = document().query_selector(&format!("[{BEFORE}]")) else { return };
            let _ = el.remove_attribute(BEFORE);
            if document().active_element().is_none_or(|a| a.tag_name() == "BODY")
                && let Ok(el) = el.dyn_into::<HtmlElement>() { let _ = el.focus(); }
        });
    });
}

/// Keys on a tab: the arrows, Home and End go along the bar, Enter or Space shows it.
pub fn tab_keys(e: &KeyboardEvent) {
    let Some(tab) = e.current_target().and_then(|t| t.dyn_into::<HtmlElement>().ok()) else { return };
    let parent = tab.parent_element();
    let to = match e.key().as_str() {
        "Enter" | " " => { e.prevent_default(); tab.click(); return; }
        "ArrowRight" => tab.next_element_sibling(),
        "ArrowLeft" => tab.previous_element_sibling(),
        "Home" => parent.and_then(|p| p.first_element_child()),
        "End" => parent.and_then(|p| p.last_element_child()),
        _ => return,
    };
    e.prevent_default();
    if let Some(el) = to.and_then(|el| el.dyn_into::<HtmlElement>().ok()) { let _ = el.focus(); }
}

/// Every context menu (`.ctx-menu` over its `.ctx-overlay`) from the keyboard, for
/// the whole life of the app: it takes the focus as it opens, the arrows go
/// through its lines, Escape or Tab closes it, and the focus goes back.
pub fn listen_menus() {
    use leptos::prelude::*;
    use wasm_bindgen::closure::Closure;
    let items = || -> Vec<HtmlElement> {
        let Ok(list) = document().query_selector_all(".ctx-menu button:not([disabled])") else { return vec![] };
        (0..list.length()).filter_map(|i| list.item(i)?.dyn_into().ok()).collect()
    };
    let give_back = || crate::keybindings::after_ms(0, || {
        if document().query_selector(".ctx-menu").ok().flatten().is_some() { return; }
        let Ok(Some(el)) = document().query_selector(&format!("[{BEFORE_MENU}]")) else { return };
        let _ = el.remove_attribute(BEFORE_MENU);
        if document().active_element().is_none_or(|a| a.tag_name() == "BODY")
            && let Ok(el) = el.dyn_into::<HtmlElement>() { let _ = el.focus(); }
    });
    // Before the handlers opening the menu, which may stop the event: seen on the way down
    let opened = Closure::<dyn FnMut(web_sys::Event)>::new(move |_| {
        if document().query_selector(".ctx-menu").ok().flatten().is_none()
            && let Some(el) = document().active_element().filter(|el| el.tag_name() != "BODY") { let _ = el.set_attribute(BEFORE_MENU, ""); }
        crate::keybindings::after_ms(0, move || {
            let all = items();
            if let Ok(Some(menu)) = document().query_selector(".ctx-menu") { let _ = menu.set_attribute("role", "menu"); }
            for el in &all { let _ = el.set_attribute("role", "menuitem"); }
            if let Some(el) = all.first() { let _ = el.focus(); } else { give_back(); }
        });
    });
    let clicked = Closure::<dyn FnMut(web_sys::Event)>::new(move |_| give_back());
    let keys = Closure::<dyn FnMut(KeyboardEvent)>::new(move |e: KeyboardEvent| {
        let Ok(Some(_)) = document().query_selector(".ctx-menu") else { return };
        let all = items();
        let at = document().active_element().and_then(|a| all.iter().position(|el| **el == a));
        let n = all.len();
        let to = match e.key().as_str() {
            "Escape" | "Tab" => {
                if let Ok(Some(o)) = document().query_selector(".ctx-overlay") && let Ok(o) = o.dyn_into::<HtmlElement>() { o.click(); }
                None
            }
            "ArrowDown" => Some(at.map_or(0, |i| (i + 1) % n.max(1))),
            "ArrowUp" => Some(at.map_or(n.saturating_sub(1), |i| (i + n - 1) % n.max(1))),
            "Home" => Some(0),
            "End" => Some(n.saturating_sub(1)),
            // Enter and Space press the line in focus
            _ => return,
        };
        e.prevent_default();
        e.stop_propagation();
        if let Some(el) = to.and_then(|i| all.get(i)) { let _ = el.focus(); }
    });
    let doc = document();
    let _ = doc.add_event_listener_with_callback_and_bool("contextmenu", opened.as_ref().unchecked_ref(), true);
    let _ = doc.add_event_listener_with_callback_and_bool("click", clicked.as_ref().unchecked_ref(), true);
    let _ = doc.add_event_listener_with_callback_and_bool("keydown", keys.as_ref().unchecked_ref(), true);
    opened.forget();
    clicked.forget();
    keys.forget();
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
