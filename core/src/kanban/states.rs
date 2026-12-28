//! An org-mode page as a board: a column for each headline of level 1, with a TODO
//! state or not; a card for each headline right under it, in the state of its column.

use std::collections::HashMap;

use super::{mark, Column, Page, View};
use crate::{Format, TodoKeywords};

impl Page<'_> {
    /// The columns of the page, in its order, with the line of their headline.
    pub(super) fn states(&self) -> Vec<(usize, Column)> {
        let mut out = vec![];
        let mut n = 0;
        while n < self.lines.len() {
            if self.levels[n] != Some(1) { n += 1; continue; }
            let (state, done) = self.heading(n).keyword.map_or((None, false), |(s, done)| (Some(s), done));
            let end = self.under(n);
            let mut cards = vec![];
            let mut m = n + 1;
            while m < end {
                if self.levels[m].is_none() { m += 1; continue; }
                let mut card = self.heading_card(m);
                if card.keyword.is_none() { card.done = done; }
                cards.push(card);
                m = self.under(m);
            }
            out.push((n, Column { state, title: self.heading_title(n), done, cards }));
            n = end;
        }
        out
    }
}

/// The headlines of a page opened as a board (org-mode; none for another page): the
/// line of its columns, with `None`, and of its cards, with the state they get from it
/// and whether it is a done one; not those of a column without a state.
pub fn in_columns(text: &str, todo: &TodoKeywords, format: Format) -> HashMap<usize, Option<(String, bool)>> {
    if format != Format::Org || !mark(text, format) { return HashMap::new(); }
    Page::read(text, View::of(format, Some(todo))).states().into_iter().flat_map(|(line, c)| {
        let state = c.state.map(|s| (s, c.done));
        std::iter::once((line, None)).chain(c.cards.into_iter().filter_map(move |k| Some((k.line, Some(state.clone()?)))))
    }).collect()
}
