//! The changes of a board, as changes of the text of its page: a card moved to
//! another column or another place, added, renamed; a column added.

use super::{Page, View};
use crate::{agenda, edit::Stamp};

/// The page once changed, and the line of the card there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moved {
    pub text: String,
    pub line: usize,
}

fn inserted(page: &Page, at: usize, new: String) -> Moved {
    let mut lines: Vec<&str> = page.lines.clone();
    lines.insert(at, &new);
    // After the last line of a page not ended by a new line, nothing to add
    Moved { text: lines.join("\n"), line: at }
}

impl View<'_> {
    /// The card at the line `line` moved to the column `column`, before its other card
    /// `index` (`None`: where it is, or last in another column). `None` when nothing changes.
    pub fn move_card(self, text: &str, line: usize, column: usize, index: Option<usize>, now: &Stamp) -> Option<Moved> {
        let moved = match self.format {
            crate::Format::Org => self.move_heading(text, line, column, index, now)?,
            crate::Format::Markdown => self.move_item(text, line, column, index)?,
        };
        (moved.text != text).then_some(moved)
    }

    /// The headline of a card, all that is under it with it, put under that of the
    /// column `column`, at the level of the cards there. In another column with a state,
    /// a keyword of its own goes, with its `CLOSED:`: it has the state of its column.
    fn move_heading(self, text: &str, line: usize, column: usize, index: Option<usize>, now: &Stamp) -> Option<Moved> {
        let board = self.board(text);
        let (from, row) = board.find(line)?;
        let bare = if from == column || board.columns.get(column)?.state.is_none() { None } else { self.without_state(text, line, now) };
        let text = bare.as_deref().unwrap_or(text);
        let page = Page::read(text, self);
        let columns = page.states();
        let card = columns[from].1.cards.get(row)?;
        let (head, to) = columns.get(column)?;
        let others: Vec<_> = to.cards.iter().filter(|c| c.line != line).collect();
        let at = match others.get(index.unwrap_or(if from == column { row } else { usize::MAX })) {
            Some(c) => c.line,
            None => others.last().map_or_else(|| page.trimmed(head + 1, page.under(*head)), |c| c.end),
        };
        let level = others.first().map_or(page.levels[*head]? + 1, |c| c.level);
        let block = (card.line..card.end).map(|n| match page.levels[n] {
            Some(l) => format!("{}{}", "*".repeat(l - card.level + level), &page.lines[n][l..]),
            None => page.lines[n].to_string(),
        });
        let own = |l: &&str| l.to_string();
        let (a, b) = (card.line, card.end);
        let (before, after) = if at <= a { (at, a) } else { (a, at) };
        let mut lines: Vec<String> = page.lines[..before].iter().map(own).collect();
        if at > a { lines.extend(page.lines[b.min(at)..at].iter().map(own)); }
        let line = lines.len();
        lines.extend(block);
        if at <= a { lines.extend(page.lines[at..a].iter().map(own)); }
        lines.extend(page.lines[after.max(b)..].iter().map(own));
        Some(Moved { text: lines.join("\n"), line })
    }

    /// `text` with the headline at `line` without its keyword; `None` when it has none.
    fn without_state(self, text: &str, line: usize, now: &Stamp) -> Option<String> {
        let mut edits = agenda::set_todo(text, line, self.todo?, self.format, "", now)?;
        // The space after it too
        let state = edits.first_mut()?;
        if text.chars().nth(state.b) == Some(' ') { state.b += 1; }
        Some(agenda::apply(text, &edits))
    }

    /// A card called `title` added at the end of the column `column`, at the
    /// level of the cards already there. `None` for an empty title.
    pub fn add_card(self, text: &str, column: usize, title: &str) -> Option<Moved> {
        if self.format == crate::Format::Markdown { return self.add_item(text, column, title); }
        let title = one_line(title)?;
        let page = Page::read(text, self);
        let (head, to) = page.states().into_iter().nth(column)?;
        let level = to.cards.first().map_or(page.levels[head]? + 1, |c| c.level);
        Some(inserted(&page, page.trimmed(head + 1, page.under(head)), format!("{} {title}", "*".repeat(level))))
    }

    /// A column called `title` added after the others: the page, and the index of the
    /// column there. In org-mode a headline as typed (`Idées`, `DONE Fini`). One already
    /// there leaves the page as it is. `None` for an empty title.
    pub fn add_column(self, text: &str, title: &str) -> Option<(String, usize)> {
        if self.format == crate::Format::Markdown { return self.add_lane(text, title); }
        let title = one_line(title)?;
        let page = Page::read(text, self);
        let columns = page.states();
        let named = |c: &super::Column| [c.state.as_deref().unwrap_or_default(), &c.title].join(" ").trim() == title;
        if let Some(there) = columns.iter().position(|(_, c)| named(c)) { return Some((text.to_string(), there)); }
        Some((inserted(&page, page.trimmed(0, page.lines.len()), format!("* {title}")).text, columns.len()))
    }

    /// The card at the line `line` called `title`: its state, priority and tags
    /// kept. `None` for an empty title, or no card there.
    pub fn rename_card(self, text: &str, line: usize, title: &str) -> Option<Moved> {
        let title = one_line(title)?;
        self.board(text).find(line)?;
        let page = Page::read(text, self);
        let chars: Vec<char> = page.lines[line].chars().collect();
        let (a, b) = page.heading(line).title;
        let before: String = chars[..a].iter().collect();
        let after: String = chars[b..].iter().collect();
        let space = if before.ends_with(' ') { "" } else { " " };
        let new = format!("{before}{space}{title}{after}");
        let mut lines = page.lines.clone();
        lines[line] = &new;
        Some(Moved { text: lines.join("\n"), line }).filter(|m| m.text != text)
    }
}

pub(super) fn one_line(title: &str) -> Option<String> {
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    (!title.is_empty()).then_some(title)
}
