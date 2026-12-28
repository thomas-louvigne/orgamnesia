//! A card edited from the board: its end date, its `DEADLINE:` as org-mode and
//! the agenda read it; its description, the text under it; its sub-tasks,
//! checkboxes under it, added and renamed in place.

use super::{edits::one_line, Moved, Page, View};
use crate::agenda::{self, Day, NotADate};
use crate::{people, Format};

/// What the editor of a card gives: its title, its description, its end date
/// (typed as in the agenda; empty: none), its people.
#[derive(Debug, Clone, Copy)]
pub struct CardEdit<'a> {
    pub title: &'a str,
    pub description: &'a str,
    pub due: &'a str,
    pub people: &'a [String],
}

impl Page<'_> {
    /// The lines of the text under the headline `n`: after its planning line,
    /// before any other headline, its blank lines at the end left out.
    pub(super) fn body(&self, n: usize) -> (usize, usize) {
        let plan = self.lines.get(n + 1).is_some_and(|l| agenda::planning(&l.chars().collect::<Vec<_>>()).is_some());
        let from = (n + 1 + plan as usize).min(self.lines.len());
        // Its property drawer is not part of it
        let from = people::drawer(&self.lines, n).map_or(from, |(_, end)| end + 1);
        (from, self.trimmed(from, self.body_end(n).max(from)))
    }
}

impl View<'_> {
    /// The card at line `line` given its title, its description (the text under
    /// it), its end date and its people, as one change. `None` when nothing changes.
    pub fn edit_card(self, text: &str, line: usize, edit: &CardEdit, today: Day) -> Result<Option<Moved>, NotADate> {
        if self.format == Format::Markdown { return self.edit_item(text, line, edit, today); }
        let Some(card) = self.board(text).find(line).and_then(|at| self.board(text).card(at).cloned()) else { return Ok(None) };
        let title = one_line(edit.title).unwrap_or(card.title);
        let named = if self.by_property { String::new() } else { people::written(edit.people) };
        let mut now = self.rename_card(text, line, &format!("{title}{named}")).map_or_else(|| text.to_string(), |m| m.text);
        let page = Page::read(&now, self);
        let (a, b) = page.body(line);
        let description = edit.description.replace("\r\n", "\n");
        let description = description.trim_end();
        let mut lines: Vec<String> = page.lines.iter().map(|l| l.to_string()).collect();
        lines.splice(a..b, description.split('\n').filter(|_| !description.trim().is_empty()).map(String::from));
        people::set_property(&mut lines, line, if self.by_property { edit.people } else { &[] });
        now = lines.join("\n");
        let due = if edit.due.trim().is_empty() { "-" } else { edit.due };
        if let Some(m) = self.set_due(&now, line, due, today)? { now = m.text; }
        Ok(Some(Moved { text: now, line }).filter(|m| m.text != text))
    }


    /// The end date of the card at line `line` set from what was typed (see
    /// `agenda::read_date`; `-` takes it away), as `DEADLINE:`.
    pub fn set_due(self, text: &str, line: usize, typed: &str, today: Day) -> Result<Option<Moved>, NotADate> {
        if self.board(text).find(line).is_none() { return Ok(None); }
        let edit = agenda::plan_typed(text, line, self.format, agenda::DEADLINE, typed, today)?;
        Ok(edit.map(|e| Moved { text: agenda::apply(text, &[e]), line }))
    }

    /// The sub-task at line `line` called `title`, its checkbox kept. `None` for an
    /// empty title, a line without a checkbox, or nothing changed.
    pub fn rename_task(self, text: &str, line: usize, title: &str) -> Option<Moved> {
        let title = one_line(title)?;
        let page = Page::read(text, self);
        if line >= page.lines.len() { return None; }
        let item = page.item(line)?;
        item.tick?;
        let new = format!("{}{title}", page.lines[line].chars().take(item.text).collect::<String>());
        let mut lines = page.lines.clone();
        lines[line] = &new;
        Some(Moved { text: lines.join("\n"), line }).filter(|m| m.text != text)
    }

    /// A sub-task `title` added to the card at line `line`: a checkbox after its
    /// others (as they are written), else under its text. `None` for an empty title.
    pub fn add_task(self, text: &str, line: usize, title: &str) -> Option<Moved> {
        let title = one_line(title)?;
        let board = self.board(text);
        let card = board.card(board.find(line)?)?;
        let page = Page::read(text, self);
        // Not under a sub-headline: what is there is its own
        let at = page.trimmed(line, card.end.min(page.body_end(line)));
        let new = match card.tasks.iter().find(|t| t.depth == 0).and_then(|t| page.item(t.line)) {
            Some(i) => format!("{}{} [ ] {title}", " ".repeat(i.indent), i.mark),
            // Under an item (Markdown), set in: else it would be a card of its own
            None => match page.item(line) {
                Some(i) => format!("{}- [ ] {title}", " ".repeat(i.indent + i.mark.chars().count() + 1)),
                None => format!("- [ ] {title}"),
            },
        };
        let mut lines: Vec<&str> = page.lines.clone();
        lines.insert(at, &new);
        Some(Moved { text: lines.join("\n"), line })
    }
}
