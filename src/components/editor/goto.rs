//! The cursor sent somewhere in the page by the rest of the app: a link, a
//! line, a place, an editing action, a template, a capture, a split.

use leptos::prelude::*;

use super::{dom, keys, Find, Images, Insert, Pane, Preview};
use crate::{edit, state::{Goto, Tab}};

/// Jump to a link (from the "pages not created" list), a line (from a tag search)
/// or the place a link names, asked for this page, in the focused pane; or an
/// editing action to do there.
pub(super) fn goto_target(pane: Pane, find: Find, insert: Insert, images: Images, preview: Preview, tab: Tab, second: bool) {
    let ctx = pane.ctx;
    Effect::new(move |_| {
        let Some((path, goto)) = ctx.work.goto.get() else { return };
        if path != tab.path || ctx.work.focus_second.get_untracked() != second { return; }
        // Once the editor is there
        if pane.area.get().is_none() { return; }
        ctx.work.goto.set(None);
        let chars: Vec<char> = tab.content.get_untracked().chars().collect();
        let range = match goto {
            Goto::Link(target) => {
                let ci = ctx.pref_untracked(|p| p.case_insensitive_links);
                crate::links::find_link(&chars, &target, ci, ctx.tags_untracked())
            }
            Goto::Line(n) => {
                let start = edit::nth_line_start(&chars, n);
                Some((start, start))
            }
            Goto::Range(a, b) => Some((a.min(chars.len()), b.min(chars.len()))),
            Goto::Place(place) => {
                let text = tab.content.get_untracked();
                let found = orgamnesia_core::links::find(&text, &place, pane.todo_keywords.get_untracked().as_ref(), pane.fmt());
                if found.is_none() { ctx.notify_t("link_place_missing", &place); }
                // The caret at the start of the headline or target, nothing selected
                found.map(|(a, _)| (a, a))
            }
            Goto::Focus => {
                pane.focus();
                None
            }
            // The textarea kept its selection while the command list had the focus
            Goto::Action(action) => {
                if let Some(el) = pane.area.get_untracked() {
                    // Now, not at the next tick (`pane.focus`): the action may open a window, which takes it
                    let _ = el.focus();
                    keys::run_action(pane, find, insert, images, preview, &el, action);
                }
                None
            }
            Goto::Lines(kind) => {
                pane.focus();
                if let Some(el) = pane.area.get_untracked() {
                    let view: Vec<char> = el.value().chars().collect();
                    let (start, end) = dom::get_pos(&el);
                    let _format = crate::motion::FormatGuard::set(pane.fmt());
                    let (a, b, text, from, to) = edit::toggle_lines(&view, start, end, kind, pane.fmt());
                    dom::splice(&el, a, b, &text);
                    dom::set_selection(&el, from, to);
                    pane.commit(&el);
                }
                None
            }
            Goto::Capture(now) => {
                pane.focus();
                if let Some(el) = pane.area.get_untracked() {
                    // Now, not at the next tick (`pane.focus`): the browser inserts only in the element focused
                    let _ = el.focus();
                    let value = el.value();
                    let len = value.chars().count();
                    let end = dom::splice(&el, len, len, &orgamnesia_core::capture::entry(&value, now));
                    dom::set_cursor(&el, end);
                    pane.track_caret(&el);
                }
                None
            }
            // Read here, where the folds of this pane give the place in the page
            Goto::Twin => {
                if let Some(el) = pane.area.get_untracked() {
                    let at = pane.page_pos(&el, dom::caret(&el));
                    ctx.work.focus_pane(!second);
                    ctx.work.goto.set(Some((tab.path.clone(), Goto::Range(at, at))));
                }
                None
            }
            Goto::Insert { text, whole } => {
                pane.focus();
                if let Some(el) = pane.area.get_untracked() {
                    // Now, not at the next tick (`pane.focus`): the browser inserts only in the element focused
                    let _ = el.focus();
                    let value = el.value();
                    let (from, to) = if whole || orgamnesia_core::templates::replaces(&value) {
                        (0, value.chars().count())
                    } else {
                        dom::get_pos(&el)
                    };
                    let (text, at) = orgamnesia_core::templates::take_cursor(&text);
                    let end = dom::splice(&el, from, to, &text);
                    dom::set_cursor(&el, at.map_or(end, |at| from + at));
                    pane.track_caret(&el);
                }
                // A page made a board by its template: shown as one
                if whole && orgamnesia_core::kanban::mark(&text, orgamnesia_core::Format::of_page(&tab.path)) {
                    let (tab, goto) = (tab.clone(), ctx.work.goto);
                    dom::after_tick(move || {
                        tab.kanban.set(true);
                        goto.set(Some((tab.path.clone(), Goto::Focus)));
                    });
                }
                None
            }
        };
        if let Some((start, end)) = range { pane.select_page_range(start, end, true); }
    });
}
