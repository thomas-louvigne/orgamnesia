//! A Markdown page as a board, as Obsidian's Kanban plugin writes it: a column
//! for each `##` title, a card for each item of the list under it (`- [ ] Écrire`,
//! done once ticked `[x]`), its end date `@{2026-12-30}` (a time `@@{10:00}`), its
//! people `@name`; its sub-tasks and description indented under it. What follows
//! a line `***` (the plugin's archive) or its `%% kanban:settings` is left out.

use super::{edits::one_line, indent, Card, Column, Item, Moved, Page, View};
use crate::agenda::{self, Day, NotADate};
use crate::{edit::Stamp, people};

/// The parts of the text of an item: its title, its end date, its people.
fn read_item(raw: &str) -> (String, Option<Stamp>, Vec<String>) {
    let chars: Vec<char> = raw.chars().collect();
    let mut cut: Vec<(usize, usize)> = vec![];
    let (mut date, mut time) = (None, None);
    let mut n = 0;
    while n < chars.len() {
        let double = chars.get(n..n + 3) == Some(&['@', '@', '{']);
        if double || chars.get(n..n + 2) == Some(&['@', '{']) {
            let open = n + 1 + double as usize;
            if let Some(close) = chars[open..].iter().position(|&c| c == '}').map(|p| open + p) {
                let inside: String = chars[open + 1..close].iter().collect();
                if double { time = Some(inside); } else { date = Some(inside); }
                cut.push((n, close + 1));
                n = close + 1;
                continue;
            }
        }
        n += 1;
    }
    let names = people::at_names(raw);
    cut.extend(names.iter().map(|(a, b, _)| (*a, *b)));
    let deadline = date.and_then(|d| Stamp::from_fields(d.trim(), time.as_deref().unwrap_or("").trim(), true, ""));
    (people::without(raw, &cut), deadline, names.into_iter().map(|n| n.2).collect())
}

/// `lines` without their common indentation.
fn dedented(lines: &[&str]) -> Vec<String> {
    let common = lines.iter().filter(|l| !l.trim().is_empty()).map(|l| indent(l)).min().unwrap_or(0);
    lines.iter().map(|l| l.chars().skip(common).collect::<String>().trim_end().to_string()).collect()
}

impl Page<'_> {
    /// Where the board ends: at the plugin's archive or settings, else the page's end.
    fn board_end(&self) -> usize {
        (0..self.lines.len()).find(|&n| {
            let t = self.lines[n].trim();
            !self.code.contains(&n) && (t == "***" || t.starts_with("%% kanban:settings"))
        }).unwrap_or(self.lines.len())
    }

    /// The columns: the line of each `##` title, and the line after what is under it.
    fn lanes(&self) -> Vec<(usize, usize)> {
        let end = self.board_end();
        (0..end).filter(|&n| self.levels[n] == Some(2)).map(|h| {
            (h, (h + 1..end).find(|&m| self.levels[m].is_some_and(|l| l <= 2)).unwrap_or(end))
        }).collect()
    }

    /// The columns of the page, with their cards.
    pub(super) fn lists(&self) -> Vec<Column> {
        self.lanes().into_iter().map(|(h, end)| {
            let mut cards = vec![];
            let mut n = h + 1;
            while n < end {
                match self.item(n).filter(|i| i.indent == 0) {
                    Some(item) => {
                        let mut to = n + 1;
                        while to < end && self.levels[to].is_none() && (self.blank(to) || indent(self.lines[to]) > 0) { to += 1; }
                        let to = self.trimmed(n + 1, to);
                        cards.push(self.item_card(n, to, &item));
                        n = to;
                    }
                    None => n += 1,
                }
            }
            Column { title: self.heading_title(h), done: false, shown: true, cards }
        }).collect()
    }

    fn item_card(&self, n: usize, end: usize, item: &Item) -> Card {
        let raw: String = self.lines[n].chars().skip(item.text).collect();
        let (title, deadline, people) = read_item(&raw);
        let under = dedented(&self.lines[n + 1..end]);
        let summary = under.iter().enumerate().filter(|(m, _)| self.item(n + 1 + m).is_none_or(|i| i.tick.is_none()))
            .flat_map(|(_, l)| l.split_whitespace()).collect::<Vec<_>>().join(" ");
        Card {
            line: n, end, level: 0, title,
            keyword: None,
            done: item.tick == Some(super::Tick::Done),
            tick: item.tick,
            priority: None,
            tags: vec![],
            scheduled: None,
            deadline,
            description: under.join("\n"),
            summary,
            tasks: self.tasks(n + 1, end),
            parent: None,
            people,
        }
    }
}

/// The lines of `text`, owned.
fn owned(text: &str) -> Vec<String> { text.split('\n').map(String::from).collect() }

impl View<'_> {
    /// `block` put in the column `column` of `text`, before its card `index` (past
    /// the last: after them).
    fn put(self, text: &str, column: usize, index: usize, block: Vec<String>) -> Option<Moved> {
        let page = Page::read(text, self);
        let (head, end) = *page.lanes().get(column)?;
        let cards = page.lists().swap_remove(column).cards;
        let mut lines = owned(text);
        let len = block.len();
        let at = match (cards.get(index), cards.last()) {
            (Some(c), _) => c.line,
            (None, Some(c)) => c.end,
            // The first: a blank line between it and its title
            (None, None) => {
                let at = page.trimmed(head + 1, end);
                lines.insert(at, String::new());
                at + 1
            }
        };
        lines.splice(at..at, block);
        if lines.get(at + len).is_some_and(|l| !l.trim().is_empty() && cards.is_empty()) { lines.insert(at + len, String::new()); }
        Some(Moved { text: lines.join("\n"), line: at })
    }

    /// The card at line `line` moved to the column `column`, before its card
    /// `index` (`None`: where it is, or last in another column).
    pub(super) fn move_item(self, text: &str, line: usize, column: usize, index: Option<usize>) -> Option<Moved> {
        let board = self.board(text);
        let (from, row) = board.find(line)?;
        board.columns.get(column)?;
        let card = board.card((from, row))?;
        let index = index.unwrap_or(if from == column { row } else { usize::MAX });
        let mut lines = owned(text);
        let block: Vec<String> = lines.drain(card.line..card.end).collect();
        // Two blank lines left where it was: one is enough
        let at = card.line;
        if at > 0 && lines.get(at).is_some_and(|l| l.trim().is_empty()) && lines[at - 1].trim().is_empty() { lines.remove(at); }
        self.put(&lines.join("\n"), column, index, block)
    }

    /// A card `title` added at the end of the column `column`.
    pub(super) fn add_item(self, text: &str, column: usize, title: &str) -> Option<Moved> {
        self.put(text, column, usize::MAX, vec![format!("- [ ] {}", one_line(title)?)])
    }

    /// A column `title` added after the others: the page, and its index.
    pub(super) fn add_lane(self, text: &str, title: &str) -> Option<(String, usize)> {
        let title = one_line(title)?;
        let page = Page::read(text, self);
        let columns = page.lists();
        if let Some(there) = columns.iter().position(|c| c.title == title) { return Some((text.to_string(), there)); }
        let at = page.trimmed(0, page.board_end());
        let mut lines = owned(text);
        let mut new = vec![String::new(), format!("## {title}")];
        if at == 0 { new.remove(0); }
        if lines.get(at).is_some_and(|l| !l.trim().is_empty()) { new.push(String::new()); }
        lines.splice(at..at, new);
        Some((lines.join("\n"), columns.len()))
    }

    /// The card at line `line` given its title, description, end date (typed as
    /// in the agenda; empty: none) and people, as one change.
    pub(super) fn edit_item(self, text: &str, line: usize, edit: &super::CardEdit, today: Day) -> Result<Option<Moved>, NotADate> {
        let board = self.board(text);
        let Some(card) = board.find(line).and_then(|at| board.card(at)) else { return Ok(None) };
        let page = Page::read(text, self);
        let Some(item) = page.item(line) else { return Ok(None) };
        let due = match edit.due.trim() {
            "" | "-" => String::new(),
            typed => {
                let (day, time) = agenda::read_date(typed, today).ok_or(NotADate)?;
                let base = card.deadline.clone().unwrap_or(Stamp { year: 1970, month: 1, day: 1, time: None, active: true, rest: String::new() });
                let s = Stamp { time: time.or(base.time), ..base.on(day) };
                let time = if s.time.is_some() { format!(" @@{{{}}}", s.time_field()) } else { String::new() };
                format!(" @{{{}}}{time}", s.date_field())
            }
        };
        let head: String = page.lines[line].chars().take(item.text).collect();
        let title = one_line(edit.title).unwrap_or_else(|| card.title.clone());
        let mut new = vec![format!("{head}{title}{}{due}", people::written(edit.people))];
        let pad = " ".repeat(item.indent + item.mark.chars().count() + 1);
        let description = edit.description.replace("\r\n", "\n");
        let description = description.trim_end();
        if !description.trim().is_empty() {
            new.extend(description.split('\n').map(|l| if l.trim().is_empty() { String::new() } else { format!("{pad}{l}") }));
        }
        let mut lines = owned(text);
        lines.splice(line..card.end, new);
        let out = lines.join("\n");
        Ok((out != text).then_some(Moved { text: out, line }))
    }
}

#[cfg(test)]
mod tests;
