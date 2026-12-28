//! The checkboxes of a card (`- [ ] Acheter`, `- [X] Fait`), those under others
//! as sub-tasks: read to be shown on it, ticked from the board.

use super::{plain, Moved, Page, View};
use crate::Format;

/// What a checkbox holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tick {
    /// `[ ]`
    Open,
    /// `[-]`: some of its sub-tasks are done.
    Partly,
    /// `[X]`, `[x]`
    Done,
}

impl Tick {
    pub(super) fn of(c: char) -> Option<Self> {
        match c { ' ' => Some(Self::Open), '-' => Some(Self::Partly), 'x' | 'X' => Some(Self::Done), _ => None }
    }

    /// As text: `[ ]`, `[-]`, `[x]`.
    pub fn mark(self) -> &'static str {
        match self { Self::Open => "[ ]", Self::Partly => "[-]", Self::Done => "[x]" }
    }
}

/// A checkbox under a card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    /// Its line in the page (from 0).
    pub line: usize,
    /// How many of the card's checkboxes it is under.
    pub depth: usize,
    /// Its text as shown: links by their text.
    pub label: String,
    /// Its text as written.
    pub text: String,
    pub tick: Tick,
}

impl Page<'_> {
    /// The checkboxes of the lines `from..to`; not those under a headline that is
    /// a card itself: they are its own.
    pub(super) fn tasks(&self, from: usize, to: usize) -> Vec<Task> {
        let mut out = vec![];
        // The indentations of the checkboxes the next one may be under
        let mut above: Vec<usize> = vec![];
        let mut n = from;
        while n < to {
            if self.levels[n].is_some() {
                above.clear();
                if self.heading(n).keyword.is_some() { n = self.under(n); continue; }
            } else if let Some(item) = self.item(n) {
                while above.last().is_some_and(|i| *i >= item.indent) { above.pop(); }
                if let Some(tick) = item.tick {
                    let text: String = self.lines[n].chars().skip(item.text).collect();
                    let text = text.trim_end().to_string();
                    out.push(Task { line: n, depth: above.len(), label: plain(&text), text, tick });
                    above.push(item.indent);
                }
            }
            n += 1;
        }
        out
    }
}

impl View<'_> {
    /// The checkbox of the line `line` ticked, or unticked. `None` when it has none.
    pub fn tick(self, text: &str, line: usize) -> Option<Moved> {
        let page = Page::read(text, self);
        if line >= page.lines.len() { return None; }
        let done = page.item(line)?.tick? == Tick::Done;
        let new = match (done, self.format) { (true, _) => "[ ]", (_, Format::Org) => "[X]", _ => "[x]" };
        // The first brackets of an item with a checkbox are its own
        let at = page.lines[line].find('[')?;
        let changed = format!("{}{new}{}", &page.lines[line][..at], &page.lines[line][at + 3..]);
        let mut lines = page.lines.clone();
        lines[line] = &changed;
        Some(Moved { text: lines.join("\n"), line })
    }
}
