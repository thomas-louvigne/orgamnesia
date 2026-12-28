//! The changes of a board, as changes of the text of its page: a card moved to
//! another state or another place, added, renamed; a state added.

use super::{mark::keyword_place, Card, Page, View};
use crate::{agenda, edit::Stamp, todo};

/// The page once changed, and the line of the card there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moved {
    pub text: String,
    pub line: usize,
}

/// `lines` with those of `from..to` put before the line `at` (outside them), changed by `f`.
fn relocated(lines: &[&str], (from, to): (usize, usize), at: usize, f: impl Fn(&str) -> String) -> Moved {
    let own = |l: &&str| l.to_string();
    let block = lines[from..to].iter().map(|l| f(l));
    let (out, line): (Vec<String>, usize) = if at <= from {
        (lines[..at].iter().map(own).chain(block).chain(lines[at..from].iter().chain(&lines[to..]).map(own)).collect(), at)
    } else {
        (lines[..from].iter().chain(&lines[to..at]).map(own).chain(block).chain(lines[at..].iter().map(own)).collect(), at - (to - from))
    };
    Moved { text: out.join("\n"), line }
}

fn inserted(page: &Page, at: usize, new: String) -> Moved {
    let mut lines: Vec<&str> = page.lines.clone();
    lines.insert(at, &new);
    // After the last line of a page not ended by a new line, nothing to add
    Moved { text: lines.join("\n"), line: at }
}

impl View<'_> {
    /// The card at the line `line` moved to the column `column`, at the place
    /// `index` among its other cards (`None`: where it is). Its keyword changes as
    /// org-mode does it (`CLOSED:`, a repeated task planned again and left where it
    /// was), and its text only moves among the headlines under the same one. `None`
    /// when nothing changes.
    pub fn move_card(self, text: &str, line: usize, column: usize, index: Option<usize>, now: &Stamp) -> Option<Moved> {
        let moved = match self.format {
            crate::Format::Org => self.move_state(text, line, column, index, now)?,
            crate::Format::Markdown => self.move_item(text, line, column, index)?,
        };
        (moved.text != text).then_some(moved)
    }

    fn move_state(self, text: &str, line: usize, column: usize, index: Option<usize>, now: &Stamp) -> Option<Moved> {
        let board = self.board(text);
        let (from, _) = board.find(line)?;
        let to = board.columns.get(column)?;
        let text = if from == column { text.to_string() } else {
            agenda::apply(text, &agenda::set_todo(text, line, self.todo?, self.format, &to.title, now)?)
        };
        let here = Moved { text, line };
        let board = self.board(&here.text);
        let Some(index) = index.filter(|_| board.find(line).is_some_and(|(c, _)| c == column)) else { return Some(here) };
        let cards = &board.columns[column].cards;
        let at = cards.iter().position(|c| c.line == line)?;
        let others: Vec<&Card> = cards.iter().filter(|c| c.line != line).collect();
        let index = index.min(others.len());
        if index == at { return Some(here); }
        let card = &cards[at];
        let sibling = |c: &&&Card| c.level == card.level && c.parent.as_ref().map(|p| p.0) == card.parent.as_ref().map(|p| p.0);
        let place = others.get(index).filter(sibling).map(|c| c.line)
            .or_else(|| index.checked_sub(1).and_then(|i| others.get(i)).filter(sibling).map(|c| c.end));
        let Some(place) = place else { return Some(here) };
        let page = Page::read(&here.text, self);
        Some(relocated(&page.lines, (card.line, card.end), place, str::to_string))
    }

    /// A card called `title` added at the end of the column `column`, at the
    /// level of the cards already there. `None` for an empty title.
    pub fn add_card(self, text: &str, column: usize, title: &str) -> Option<Moved> {
        if self.format == crate::Format::Markdown { return self.add_item(text, column, title); }
        let title = one_line(title)?;
        let board = self.board(text);
        let to = board.columns.get(column)?;
        let page = Page::read(text, self);
        let mark = self.format.heading_mark().to_string();
        let last = to.cards.last().or_else(|| board.columns.iter().flat_map(|c| &c.cards).max_by_key(|c| c.line));
        let (level, at) = match last {
            Some(c) => (c.level, page.trimmed(c.line, c.end)),
            None => {
                let mut levels: Vec<usize> = page.levels.iter().flatten().copied().collect();
                let first = levels.first().copied();
                levels.sort();
                let level = match levels[..] {
                    [] => 1,
                    // A headline alone at the top: the title of the page
                    [top, ref rest @ ..] if Some(top) == first && rest.first() != Some(&top) => top + 1,
                    [top, ..] => top,
                };
                (level, page.trimmed(0, page.lines.len()))
            }
        };
        Some(inserted(&page, at, format!("{} {} {title}", mark.repeat(level), to.title)))
    }

    /// A column called `title` added: the page, and the index of the column there.
    /// One more state in the page's `#+TODO:` line (made from the settings when it
    /// has none), the last before the done ones: a single word in capitals, not to
    /// be mistaken for the first one of a title; a state already there leaves the
    /// page as it is. `None` for an empty title.
    pub fn add_column(self, text: &str, title: &str) -> Option<(String, usize)> {
        if self.format == crate::Format::Markdown { return self.add_lane(text, title); }
        let title = one_line(title)?;
        let page = Page::read(text, self);
        let mut lines: Vec<String> = page.lines.iter().map(|l| l.to_string()).collect();
        let name = one_line(&title.replace(['(', ')', '|'], " "))?.replace(' ', "-").to_uppercase();
        let keywords = page.keywords.as_ref()?;
        if let Some(there) = page.states().iter().position(|c| c.title == name) { return Some((text.to_string(), there)); }
        match lines.iter().enumerate().find_map(|(n, l)| Some((n, todo::with_state(l, &name)?))) {
            Some((n, line)) => lines[n] = line,
            None => {
                let s = keywords.sequences.first()?;
                let line = format!("#+TODO: {} | {}", s.todo.join(" "), s.done.join(" "));
                lines.insert(keyword_place(text, self.format), todo::with_state(&line, &name)?);
            }
        }
        let text = lines.join("\n");
        let column = self.board(&text).columns.iter().position(|c| c.title == name)?;
        Some((text, column))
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
