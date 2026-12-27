//! The changes of a board, as changes of the text of its page: a card moved to
//! another column or another place, added, renamed; a column added.

use super::{mark::keyword_place, Card, Columns, Page, View};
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
    /// `index` among its other cards (`None`: anywhere, at the end of a headline).
    /// Between TODO states, its keyword changes as org-mode does it (`CLOSED:`, a
    /// repeated task planned again and left where it was), and its text only moves
    /// among the headlines under the same one. `None` when nothing changes.
    pub fn move_card(self, text: &str, line: usize, column: usize, index: Option<usize>, now: &Stamp) -> Option<Moved> {
        let moved = match self.by {
            Columns::States => self.move_state(text, line, column, index, now)?,
            Columns::Headings => self.move_block(text, line, column, index)?,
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

    fn move_block(self, text: &str, line: usize, column: usize, index: Option<usize>) -> Option<Moved> {
        let board = self.board(text);
        let at = board.find(line)?;
        let card = board.card(at)?;
        let to = board.columns.get(column)?;
        let others: Vec<&Card> = to.cards.iter().filter(|c| c.line != line).collect();
        // The items of a list stay before the sub-headlines, which would take them
        let items = others.iter().filter(|c| c.level == 0).count();
        let index = index.unwrap_or(others.len());
        let index = if card.level == 0 { index.min(items) } else { index.clamp(items, others.len()) };
        if at == (column, index) { return None; }
        let page = Page::read(text, self);
        let (next, previous) = (others.get(index), index.checked_sub(1).and_then(|i| others.get(i)));
        let place = match (next, previous) {
            (Some(c), _) if (c.level == 0) == (card.level == 0) => c.line,
            (_, Some(c)) if (c.level == 0) == (card.level == 0) => c.end,
            _ => page.free_place(to.lines?, card.level == 0),
        };
        // At the level of the headlines it comes among
        let level = [next, previous].into_iter().flatten().map(|c| c.level).find(|l| *l > 0).unwrap_or(card.level);
        let mark = self.format.heading_mark();
        let shifted = |l: &str| match self.format.heading_level_of(l) {
            Some(n) if card.level > 0 => mark.to_string().repeat((n + level).saturating_sub(card.level).max(1)) + &l[n..],
            _ => l.to_string(),
        };
        Some(relocated(&page.lines, (card.line, card.end), place, shifted))
    }

    /// A card called `title` added at the end of the column `column`, made as the
    /// cards already there. `None` for an empty title.
    pub fn add_card(self, text: &str, column: usize, title: &str) -> Option<Moved> {
        let title = one_line(title)?;
        let board = self.board(text);
        let to = board.columns.get(column)?;
        let page = Page::read(text, self);
        let written = |c: &Card| page.trimmed(c.line, c.end);
        let mark = self.format.heading_mark().to_string();
        let all = || board.columns.iter().flat_map(|c| &c.cards);
        if self.by == Columns::States {
            let last = to.cards.last().or_else(|| all().max_by_key(|c| c.line));
            let (level, at) = match last {
                Some(c) => (c.level, written(c)),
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
            return Some(inserted(&page, at, format!("{} {} {title}", mark.repeat(level), to.title)));
        }
        let lines = to.lines?;
        let like = to.cards.last().or_else(|| all().next());
        // A headline under the only one of the page would turn it into its title
        let alone = board.columns.len() == 1 && page.levels.iter().flatten().count() == 1;
        let item = like.map_or(self.format == crate::Format::Markdown || alone, |c| c.level == 0);
        if !item {
            let level = like.map_or(page.levels[lines.0].unwrap_or(1) + 1, |c| c.level);
            return Some(inserted(&page, page.free_place(lines, false), format!("{} {title}", mark.repeat(level))));
        }
        let last = to.cards.iter().rfind(|c| c.level == 0);
        let at = last.map_or_else(|| page.free_place(lines, true), written);
        let new = match like.and_then(|c| page.item(c.line)) {
            Some(i) => {
                let mark = match i.mark.trim_end_matches(['.', ')']).parse::<usize>() {
                    Ok(n) => format!("{}{}", if last.is_some() { n + 1 } else { 1 }, &i.mark[i.mark.len() - 1..]),
                    Err(_) => i.mark,
                };
                format!("{}{mark} {}{title}", " ".repeat(i.indent), if i.tick.is_some() { "[ ] " } else { "" })
            }
            None => format!("- [ ] {title}"),
        };
        Some(inserted(&page, at, new))
    }

    /// A column called `title` added: the page, and the index of the column there.
    /// By headlines, a headline at the end of the page. By TODO states, one more in
    /// the page's `#+TODO:` line (made from the settings when it has none), the last
    /// before the done ones: a single word in capitals, not to be mistaken for the
    /// first one of a title; a state already there leaves the page as it is. `None` for
    /// an empty title.
    pub fn add_column(self, text: &str, title: &str) -> Option<(String, usize)> {
        let title = one_line(title)?;
        let page = Page::read(text, self);
        let mut lines: Vec<String> = page.lines.iter().map(|l| l.to_string()).collect();
        if self.by == Columns::Headings {
            let columns = page.headings();
            let last = columns.last().and_then(|c| c.lines).map(|l| l.0);
            let level = last.and_then(|n| page.levels[n]).unwrap_or(1);
            let at = page.trimmed(0, lines.len());
            lines.insert(at, format!("{} {title}", self.format.heading_mark().to_string().repeat(level)));
            // Apart from the others as they are from one another
            if last.is_some_and(|n| n > 0 && page.blank(n - 1)) { lines.insert(at, String::new()); }
            return Some((lines.join("\n"), columns.len()));
        }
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
        let (a, b) = match page.item(line) {
            Some(i) => (i.text, chars.len()),
            None => page.heading(line).title,
        };
        let before: String = chars[..a].iter().collect();
        let after: String = chars[b..].iter().collect();
        let space = if before.ends_with(' ') { "" } else { " " };
        let new = format!("{before}{space}{title}{after}");
        let mut lines = page.lines.clone();
        lines[line] = &new;
        Some(Moved { text: lines.join("\n"), line }).filter(|m| m.text != text)
    }
}

impl Page<'_> {
    /// Where a first card goes in the column of the lines `from..to`: after the
    /// text of its headline (an item of a list), or at its end.
    fn free_place(&self, (from, to): (usize, usize), item: bool) -> usize {
        self.trimmed(from, if item { self.body_end(from) } else { to })
    }
}

fn one_line(title: &str) -> Option<String> {
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    (!title.is_empty()).then_some(title)
}
