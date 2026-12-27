//! A page shown as a kanban board: its columns are its TODO states (a card is a
//! headline having one) or its headlines (a card is a sub-headline, or an item
//! of the list under the column). The page stays the only data: a card moved,
//! added or renamed is a change of its text (see `edits`).
//!
//! `#+VIEW: kanban` (org-mode) or `view: kanban` in the front matter (Markdown)
//! opens the page as a board; `kanban headings` takes the headlines as columns.

use std::collections::HashSet;

use crate::{agenda, edit::Stamp, Format, TodoKeywords};

mod edits;
mod mark;
mod tasks;
pub use edits::Moved;
pub use mark::{mark, set_mark};
pub use tasks::{Task, Tick};

/// What the columns of a board are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Columns {
    /// The TODO states of the page.
    States,
    /// The headlines of the page.
    Headings,
}

impl Columns {
    pub fn other(self) -> Self {
        match self { Self::States => Self::Headings, Self::Headings => Self::States }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    /// Its line in the page (from 0), and the line after its last one.
    pub line: usize,
    pub end: usize,
    /// The level of its headline; 0 for an item of a list.
    pub level: usize,
    /// As written, without its keyword, priority and `:tags:`.
    pub title: String,
    pub keyword: Option<String>,
    /// In a done state, or its own checkbox ticked.
    pub done: bool,
    pub priority: Option<char>,
    pub tags: Vec<String>,
    pub scheduled: Option<Stamp>,
    pub deadline: Option<Stamp>,
    /// Its own checkbox, for an item of a list having one.
    pub tick: Option<Tick>,
    /// The checkboxes under it.
    pub tasks: Vec<Task>,
    /// The headline it is under (its line, its title), when that is not its column.
    pub parent: Option<(usize, String)>,
}

impl Card {
    /// Its title as shown: links by their text.
    pub fn label(&self) -> String { plain(&self.title) }

    /// The lines of its checkboxes: its own, then those under it.
    pub fn boxes(&self) -> impl Iterator<Item = usize> + '_ {
        self.tick.map(|_| self.line).into_iter().chain(self.tasks.iter().map(|t| t.line))
    }

    /// The checkboxes under it: ticked, and all.
    pub fn checks(&self) -> (usize, usize) {
        (self.tasks.iter().filter(|t| t.tick == Tick::Done).count(), self.tasks.len())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    pub title: String,
    /// A done state.
    pub done: bool,
    /// The lines of the headline and of what is under it (`None`: a TODO state).
    pub lines: Option<(usize, usize)>,
    /// Not a TODO state without any card, only shown to move one there.
    pub shown: bool,
    pub cards: Vec<Card>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Board {
    pub by: Columns,
    pub columns: Vec<Column>,
}

impl Board {
    /// The column and the row of the card at the line `line`.
    pub fn find(&self, line: usize) -> Option<(usize, usize)> {
        self.columns.iter().enumerate().find_map(|(c, col)| Some((c, col.cards.iter().position(|k| k.line == line)?)))
    }

    pub fn card(&self, (c, r): (usize, usize)) -> Option<&Card> {
        self.columns.get(c)?.cards.get(r)
    }

    /// The states `names` shown too, without any card.
    pub fn keep(&mut self, names: &[String]) {
        for c in &mut self.columns { c.shown |= names.contains(&c.title); }
    }

    /// `at` brought back on the board: a column shown (the last before it, else the
    /// first), its last card.
    pub fn within(&self, (c, r): (usize, usize)) -> (usize, usize) {
        let shown = |c: &usize| self.columns[*c].shown;
        let c = (0..self.columns.len().min(c.saturating_add(1))).rev().find(shown).or_else(|| (0..self.columns.len()).find(shown)).unwrap_or(0);
        (c, r.min(self.columns.get(c).map_or(0, |col| col.cards.len().saturating_sub(1))))
    }

    /// The place `columns` to the right of `at` and `rows` below it, on the board.
    pub fn step(&self, at: (usize, usize), columns: isize, rows: isize) -> (usize, usize) {
        let at = self.within(at);
        let shown: Vec<usize> = (0..self.columns.len()).filter(|c| self.columns[*c].shown).collect();
        let here = shown.iter().position(|c| *c == at.0).unwrap_or(0).saturating_add_signed(columns);
        let column = shown.get(here).or(shown.last()).copied().unwrap_or(0);
        self.within((column, at.1.saturating_add_signed(rows)))
    }
}

/// How the page is read as a board.
#[derive(Debug, Clone, Copy)]
pub struct View<'a> {
    pub format: Format,
    /// The keywords of the settings (`None`: TODO states are off).
    pub todo: Option<&'a TodoKeywords>,
    pub by: Columns,
}

impl<'a> View<'a> {
    /// The board of the page `text`: `by` (else its mark) says what its columns
    /// are; with neither, its TODO states when a headline has one.
    pub fn of(text: &str, format: Format, todo: Option<&'a TodoKeywords>, by: Option<Columns>) -> Self {
        let by = by.or_else(|| mark(text, format)).unwrap_or_else(|| {
            let states = todo.is_some_and(|k| crate::todo::headlines(text, k, format).iter().any(|h| h.level > 0));
            if states { Columns::States } else { Columns::Headings }
        });
        Self { format, todo, by }
    }

    pub fn board(self, text: &str) -> Board {
        let page = Page::read(text, self);
        let columns = match self.by { Columns::States => page.states(), Columns::Headings => page.headings() };
        Board { by: self.by, columns }
    }
}

/// The page cut into its lines, with what they are.
struct Page<'t> {
    format: Format,
    by: Columns,
    lines: Vec<&'t str>,
    /// The level of each line that is a headline.
    levels: Vec<Option<usize>>,
    /// Lines of code, of an org-mode block: no list there.
    code: HashSet<usize>,
    keywords: Option<TodoKeywords>,
}

/// The parts of a headline: its keyword, its priority, where its title is (in
/// chars of the line), its tags.
struct Heading {
    keyword: Option<(String, bool)>,
    priority: Option<char>,
    title: (usize, usize),
    tags: Vec<String>,
}

/// An item of a list: its indentation, its mark (`-`, `1.`), its checkbox, where its text is.
struct Item {
    indent: usize,
    mark: String,
    tick: Option<Tick>,
    text: usize,
}

fn slice(chars: &[char], a: usize, b: usize) -> String { chars[a..b].iter().collect() }

fn indent(line: &str) -> usize { line.chars().take_while(|c| c.is_whitespace()).count() }

impl<'t> Page<'t> {
    fn read(text: &'t str, view: View) -> Self {
        let lines: Vec<&str> = text.split('\n').collect();
        let mut code = view.format.code_lines(text);
        let levels = lines.iter().enumerate().map(|(n, l)| view.format.heading_level_of(l).filter(|_| !code.contains(&n))).collect();
        if view.format == Format::Org {
            let mut inside = false;
            for (n, l) in lines.iter().enumerate() {
                let l = l.trim_start().to_ascii_lowercase();
                if l.starts_with("#+begin") { inside = true; }
                if inside { code.insert(n); }
                if l.starts_with("#+end") { inside = false; }
            }
        }
        Self { format: view.format, by: view.by, lines, levels, code, keywords: view.todo.map(|k| TodoKeywords::for_page(text, k)) }
    }

    fn blank(&self, n: usize) -> bool { self.lines[n].trim().is_empty() }

    /// The line after the last written one of `from..to`.
    fn trimmed(&self, from: usize, to: usize) -> usize {
        (from..to).rev().find(|&n| !self.blank(n)).map_or(from, |n| n + 1)
    }

    /// The end of what is under the headline `n`: the next one of its level or above.
    fn under(&self, n: usize) -> usize {
        let level = self.levels[n].unwrap_or(0);
        (n + 1..self.lines.len()).find(|&m| self.levels[m].is_some_and(|l| l <= level)).unwrap_or(self.lines.len())
    }

    fn heading(&self, n: usize) -> Heading {
        let chars: Vec<char> = self.lines[n].chars().collect();
        let past = |mut at: usize| { while chars.get(at) == Some(&' ') { at += 1; } at };
        let mut at = past(self.levels[n].unwrap_or(0));
        let keyword = self.keywords.as_ref().and_then(|k| k.keyword(&chars, self.format)).map(|k| {
            at = past(k.end);
            (slice(&chars, k.start, k.end), k.done)
        });
        let priority = match chars.get(at..at + 4) {
            Some(['[', '#', p, ']']) => { let p = *p; at = past(at + 4); Some(p) }
            _ => None,
        };
        let mut end = chars.iter().rposition(|c| !c.is_whitespace()).map_or(at, |e| (e + 1).max(at));
        let mut tags = vec![];
        let last = chars[at..end].iter().rposition(|&c| c == ' ').map_or(at, |s| at + s + 1);
        if end - last > 2 && chars[last] == ':' && chars[end - 1] == ':' {
            tags = slice(&chars, last + 1, end - 1).split(':').map(String::from).collect();
            end = last;
            while end > at && chars[end - 1] == ' ' { end -= 1; }
        }
        Heading { keyword, priority, title: (at, end), tags }
    }

    fn heading_title(&self, n: usize) -> String {
        let (a, b) = self.heading(n).title;
        self.lines[n].chars().skip(a).take(b - a).collect()
    }

    fn item(&self, n: usize) -> Option<Item> {
        if self.code.contains(&n) || self.levels[n].is_some() { return None; }
        let chars: Vec<char> = self.lines[n].chars().collect();
        let indent = indent(self.lines[n]);
        let digits = chars[indent..].iter().take_while(|c| c.is_ascii_digit()).count();
        let end = match chars.get(indent + digits)? {
            '.' | ')' if digits > 0 => indent + digits + 1,
            '-' | '+' | '*' if digits == 0 => indent + 1,
            _ => return None,
        };
        if chars.get(end) != Some(&' ') { return None; }
        let past = |mut at: usize| { while chars.get(at) == Some(&' ') { at += 1; } at };
        let mut text = past(end);
        let tick = match chars.get(text..text + 3) {
            Some(['[', c, ']']) if matches!(chars.get(text + 3), None | Some(' ')) => Tick::of(*c),
            _ => None,
        };
        if tick.is_some() { text = past(text + 3); }
        Some(Item { indent, mark: slice(&chars, indent, end), tick, text })
    }

    /// The card of the headline `n`. The blank lines after it are its own when
    /// a headline of its level follows, so that they stay between the two.
    fn heading_card(&self, n: usize) -> Card {
        let level = self.levels[n].unwrap_or(0);
        let under = self.under(n);
        let end = if self.levels.get(under).copied().flatten() == Some(level) { under } else { self.trimmed(n, under) };
        let h = self.heading(n);
        let plan = self.lines.get(n + 1).and_then(|l| agenda::planning(&l.chars().collect::<Vec<_>>())).unwrap_or_default();
        let date = |key: &str| plan.iter().find(|p| p.0 == key).map(|p| p.3.clone());
        Card {
            line: n, end, level,
            title: self.heading_title(n),
            done: h.keyword.as_ref().is_some_and(|k| k.1),
            keyword: h.keyword.map(|k| k.0),
            priority: h.priority,
            tags: h.tags,
            scheduled: date(agenda::SCHEDULED),
            deadline: date(agenda::DEADLINE),
            tick: None,
            tasks: self.tasks(n + 1, end),
            parent: None,
        }
    }

    /// The card of the item `n`, among the lines up to `to`: the lines indented under it are its own.
    fn item_card(&self, n: usize, item: &Item, to: usize) -> Card {
        let next = (n + 1..to).find(|&m| !self.blank(m) && indent(self.lines[m]) <= item.indent).unwrap_or(to);
        let end = if next < to && self.item(next).is_some() { next } else { self.trimmed(n, next) };
        Card {
            line: n, end, level: 0,
            title: self.lines[n].chars().skip(item.text).collect::<String>().trim_end().to_string(),
            keyword: None,
            done: item.tick == Some(Tick::Done),
            priority: None, tags: vec![], scheduled: None, deadline: None,
            tick: item.tick,
            tasks: self.tasks(n + 1, end),
            parent: None,
        }
    }

    fn states(&self) -> Vec<Column> {
        let mut columns: Vec<Column> = vec![];
        for s in self.keywords.iter().flat_map(|k| &k.sequences) {
            for (title, done) in s.todo.iter().map(|t| (t, false)).chain(s.done.iter().map(|t| (t, true))) {
                if columns.iter().any(|c| c.title == *title) { continue; }
                columns.push(Column { title: title.clone(), done, lines: None, shown: false, cards: vec![] });
            }
        }
        for n in 0..self.lines.len() {
            let Some(level) = self.levels[n] else { continue };
            let mut card = self.heading_card(n);
            let Some(column) = columns.iter_mut().find(|c| Some(&c.title) == card.keyword.as_ref()) else { continue };
            card.parent = (0..n).rev().find(|&m| self.levels[m].is_some_and(|l| l < level)).map(|m| (m, self.heading_title(m)));
            column.cards.push(card);
        }
        // All of them on a page without any card, to add the first one
        let blank = columns.iter().all(|c| c.cards.is_empty());
        for c in &mut columns { c.shown = blank || !c.cards.is_empty(); }
        columns
    }

    /// The level of the headlines that are columns: the highest one, but under a
    /// headline alone at the top, which is the title of the page.
    fn column_level(&self) -> Option<usize> {
        let top = self.levels.iter().flatten().min().copied()?;
        let alone = self.levels.iter().flatten().filter(|l| **l == top).count() == 1 && self.levels.iter().flatten().next() == Some(&top);
        alone.then(|| self.levels.iter().flatten().filter(|l| **l > top).min().copied()).flatten().or(Some(top))
    }

    fn headings(&self) -> Vec<Column> {
        let Some(level) = self.column_level() else { return vec![] };
        (0..self.lines.len()).filter(|&n| self.levels[n] == Some(level)).map(|n| {
            let end = self.under(n);
            let mut cards = vec![];
            let mut at = n + 1;
            // The items first: those after a sub-headline are its own
            while at < end && self.levels[at].is_none() {
                at = match self.item(at) {
                    Some(item) => { cards.push(self.item_card(at, &item, self.body_end(n))); cards[cards.len() - 1].end }
                    None => at + 1,
                };
            }
            while at < end {
                if self.levels[at].is_some() { cards.push(self.heading_card(at)); }
                at = self.under(at);
            }
            Column { title: self.heading_title(n), done: false, lines: Some((n, end)), shown: true, cards }
        }).collect()
    }

    /// The end of the text of the headline `n`, before any other one.
    fn body_end(&self, n: usize) -> usize {
        (n + 1..self.lines.len()).find(|&m| self.levels[m].is_some()).unwrap_or(self.lines.len())
    }
}

/// `text` with its links by their text: `[[Page][texte]]`, `[[Page]]`, `[texte](page.md)`.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('[') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let wiki = rest.strip_prefix("[[").and_then(|r| r.split_once("]]"));
        let markdown = || {
            let (label, after) = rest[1..].split_once("](")?;
            let (_, after) = after.split_once(')')?;
            (!label.contains(['[', ']'])).then_some((label, after))
        };
        if let Some((inside, after)) = wiki {
            out.push_str(inside.split_once("][").or_else(|| inside.split_once('|')).map_or(inside, |(_, label)| label));
            rest = after;
        } else if let Some((label, after)) = markdown() {
            out.push_str(label);
            rest = after;
        } else {
            out.push('[');
            rest = &rest[1..];
        }
    }
    out + rest
}

#[cfg(test)]
mod tests;
