//! Headlines in larger type (`title_sizes`). The textarea has a single size of type and
//! holds the caret: a headline is drawn larger over it, on a line of the same height, and
//! goes back to its size when the caret comes in it, as a drawn table is shown as text.

use std::collections::HashMap;

use leptos::prelude::*;

use super::{dom::{get_pos, set_cursor, set_selection, Textarea}, pane::Pane};
use crate::{highlight, tables};

/// The line of the view (from 0) holding the caret.
pub fn caret_line(pane: Pane, view: Memo<tables::View>) -> Option<usize> {
    let pos = pane.focus_pos.get()?;
    view.with(|v| Some(v.text.chars().take(v.view_pos(pos)).filter(|&c| c == '\n').count()))
}

#[derive(Clone, Copy)]
pub struct Titles {
    wrap: NodeRef<leptos::html::Div>,
    /// The lines of the view drawn larger, and how much.
    sizes: Memo<HashMap<usize, f64>>,
    /// Where the last click on a large headline put the caret, for the second one of a double click.
    clicked: StoredValue<Option<usize>>,
}

impl Titles {
    pub fn new(pane: Pane, wrap: NodeRef<leptos::html::Div>, view: Memo<tables::View>) -> Self {
        let ctx = pane.ctx;
        let on = Memo::new(move |_| !pane.config && ctx.pref(|p| p.title_sizes)
            // What is selected or found is drawn on the textarea's columns
            && !pane.selecting.get() && pane.find.get().is_none()
            && !(pane.mark.get().is_some() && ctx.pref(|p| p.emacs_mark)));
        let sizes = Memo::new(move |_| {
            if !on.get() { return HashMap::new(); }
            let current = caret_line(pane, view);
            view.with(|v| {
                let code = pane.fmt().code_lines(&v.text);
                v.text.split('\n').enumerate()
                    .filter(|(n, line)| Some(*n) != current && !code.contains(n)
                        // An image drawn after the stars
                        && !line.chars().any(|c| tables::tag_index(c).is_some()))
                    .filter_map(|(n, line)| Some((n, pane.fmt().title_scale(line, v.width)?)))
                    .collect()
            })
        });
        Self { wrap, sizes, clicked: StoredValue::new(None) }
    }

    /// The layer `html` with its headlines in larger type.
    pub fn enlarge(self, html: String) -> String {
        self.sizes.with(|s| highlight::enlarge(html, s))
    }

    /// A click on a large headline: the browser put the caret by the textarea's columns,
    /// it goes to the character seen under the mouse. A double click selects its word.
    pub fn on_click(self, el: &Textarea, e: &web_sys::MouseEvent) {
        let chars: Vec<char> = el.value().chars().collect();
        if e.detail() == 2 {
            if let Some(pos) = self.clicked.get_value() {
                let word = |c: &&char| c.is_alphanumeric() || **c == '_';
                let before = chars[..pos.min(chars.len())].iter().rev().take_while(word).count();
                let after = chars.iter().skip(pos).take_while(word).count();
                set_selection(el, pos - before, pos + after);
            }
            return;
        }
        self.clicked.set_value(None);
        let (start, end) = get_pos(el);
        if start != end { return; }
        let line = chars[..start].iter().filter(|&&c| c == '\n').count();
        let Some(title) = self.wrap.get_untracked()
            .and_then(|w| w.query_selector(&format!(".big[data-line='{line}']")).ok().flatten()) else { return };
        let r = title.get_bounding_client_rect();
        let y = e.client_y() as f64;
        if r.width() <= 0.0 || y < r.top() || y > r.bottom() { return; }
        let from = chars[..start].iter().rposition(|&c| c == '\n').map_or(0, |i| i + 1);
        let len = chars[from..].iter().take_while(|&&c| c != '\n').count();
        let column = ((e.client_x() as f64 - r.left()) / r.width() * len as f64).round().clamp(0.0, len as f64);
        let pos = from + column as usize;
        set_cursor(el, pos);
        self.clicked.set_value(Some(pos));
    }
}
