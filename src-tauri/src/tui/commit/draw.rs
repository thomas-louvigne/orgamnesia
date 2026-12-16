//! How the screen of the commit is drawn.

use orgamnesia_core::GitChangeKind as Kind;
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Wrap};
use ratatui::Frame;

use super::{Done, Form, Step, Work};
use crate::tui::editor::columns;

/// The columns of a file's tick (a click there changes it).
pub const TICK: u16 = 3;

const DIM: Style = Style::new().fg(Color::DarkGray);
const BOLD: Style = Style::new().add_modifier(Modifier::BOLD);

fn block(title: String, style: Style) -> Block<'static> {
    Block::bordered().title(Span::styled(title, style.add_modifier(Modifier::BOLD))).border_style(style)
}

/// The colour of what has the keys.
fn focus(on: bool) -> Style {
    if on { Style::new().fg(Color::Cyan) } else { DIM }
}

/// `path` cut at its start to fit `width`: its end says the most.
fn end_of(path: &str, width: usize) -> String {
    if columns(path) <= width { return path.to_string(); }
    let mut chars = path.chars();
    while columns(chars.as_str()) + 1 > width && chars.next().is_some() {}
    format!("…{}", chars.as_str())
}

fn files(n: usize) -> String {
    format!("{n} file{}", if n == 1 { "" } else { "s" })
}

impl Form {
    pub fn draw(&mut self, f: &mut Frame, area: Rect) {
        let outer = block(format!(" Commit on {} ", self.branch), Style::new());
        let inner = outer.inner(area);
        f.render_widget(outer, area);
        let [body, keys] = Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(inner);
        f.render_widget(Line::from(self.keys()), keys);
        match &self.step {
            Step::Working(work) => {
                let text = match work { Work::Commit => format!("Committing {}…", files(self.count())), Work::Push => "Committed. Pushing…".into() };
                f.render_widget(Paragraph::new(vec![Line::default(), Line::from(format!(" {text}")).style(BOLD.fg(Color::Yellow))]), body);
            }
            Step::Passphrase { field, work, again } => {
                let why = match work { Work::Commit => " The SSH key signing the commit is protected.", Work::Push => " Committed. The remote wants the SSH key, which is protected." };
                let [top, input] = Layout::vertical([Constraint::Length(3), Constraint::Length(3)]).areas(body);
                let refused = Line::from(if *again { " Refused: wrong passphrase, or a key it does not know." } else { "" }).style(Style::new().fg(Color::Red));
                f.render_widget(Paragraph::new(vec![Line::default(), Line::from(why), refused]), top);
                let b = block(" Passphrase (kept until the app closes) ".into(), focus(true));
                let at = b.inner(input);
                let n = field.text().chars().count().min(at.width.saturating_sub(1) as usize);
                f.render_widget(Paragraph::new("•".repeat(n)).block(b), input);
                f.set_cursor_position(Position::new(at.x + field.cursor.min(n) as u16, at.y));
            }
            Step::Done(d) => self.draw_done(f, body, d),
            Step::Write(_) => self.draw_form(f, body),
        }
    }

    fn draw_done(&self, f: &mut Frame, area: Rect, d: &Done) {
        let green = Style::new().fg(Color::Green);
        let state = match (&d.error, d.pushed) {
            (Some(_), _) => Span::styled("Not pushed.", BOLD.fg(Color::Red)),
            (None, true) => Span::styled("Pushed.", green),
            (None, false) if self.remote => Span::styled("Not pushed yet.", Style::new().fg(Color::Yellow)),
            (None, false) => Span::raw(""),
        };
        let mut lines = vec![
            Line::default(),
            Line::from(vec![Span::styled(" ✓ Committed ", BOLD.fg(Color::Green)), Span::styled(d.hash.clone(), green), Span::raw(format!("  “{}”", d.subject))]),
            Line::from(vec![Span::raw(format!("   {} on {}. ", files(d.files), self.branch)), state]),
        ];
        lines.extend(d.error.iter().flat_map(|e| e.lines()).map(|l| Line::from(format!("   {l}")).style(Style::new().fg(Color::Red))));
        f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), area);
    }

    fn draw_form(&mut self, f: &mut Frame, area: Rect) {
        let error = match &self.step { Step::Write(Some(e)) => Some(Paragraph::new(e.clone()).wrap(Wrap { trim: false })), _ => None };
        let error_height = error.as_ref().map_or(0, |e| e.line_count(area.width.saturating_sub(2)).min(4) as u16 + 2);
        let text = self.message.text();
        let message_height = text.split('\n').count().min(5) as u16 + 2;
        let left = area.height.saturating_sub(error_height + message_height);
        // The files whole when the changes still have room; on a small screen, no changes
        let all = self.changes.len() as u16 + 2;
        let files_height = if left >= all + 5 { all } else if left >= 12 { left / 2 } else { left };
        let [top, message, list, diff] = Layout::vertical([Constraint::Length(error_height), Constraint::Length(message_height), Constraint::Length(files_height), Constraint::Fill(1)]).areas(area);
        if let Some(e) = error { f.render_widget(e.block(block(" ✗ Not committed ".into(), Style::new().fg(Color::Red))), top); }

        // The message, the one proposed as a selection
        let b = block(" Message ".into(), focus(!self.on_files));
        let at = b.inner(message);
        self.message_area = message;
        self.message.follow_cursor(at.height as usize, at.width as usize);
        let style = if self.proposed && !self.on_files { Style::new().add_modifier(Modifier::REVERSED) } else { Style::new() };
        let lines: Vec<Line> = text.split('\n').map(|l| Line::from(Span::styled(l.to_string(), style))).collect();
        f.render_widget(Paragraph::new(lines).scroll((self.message.top as u16, self.message.left as u16)).block(b), message);
        if !self.on_files {
            f.set_cursor_position(Position::new(at.x + (self.message.screen_col() - self.message.left) as u16, at.y + (self.message.row() - self.message.top) as u16));
        }

        let b = block(format!(" Files: {} of {} ", self.count(), self.changes.len()), focus(self.on_files));
        let at = b.inner(list);
        self.files_area = at;
        f.render_widget(b, list);
        let rows = at.height as usize;
        if self.selected < self.top { self.top = self.selected; }
        if rows > 0 && self.selected >= self.top + rows { self.top = self.selected + 1 - rows; }
        let lines: Vec<Line> = self.changes.iter().zip(&self.ticked).enumerate().skip(self.top).take(rows).map(|(i, (c, ticked))| {
            let (word, colour) = match c.kind {
                Kind::Added => ("added", Color::Green), Kind::Modified => ("modified", Color::Yellow),
                Kind::Deleted => ("deleted", Color::Red), Kind::Renamed => ("renamed", Color::Blue),
            };
            let (kind, path) = if *ticked { (Style::new().fg(colour), Style::new()) } else { (DIM, DIM) };
            // The one whose changes are shown: marked too when the keys are elsewhere
            let row = match (i == self.selected, self.on_files) { (true, true) => Style::new().add_modifier(Modifier::REVERSED), (true, false) => BOLD, _ => Style::new() };
            let name = end_of(&c.path, (at.width as usize).saturating_sub(TICK as usize + 10));
            Line::from(vec![Span::styled(if *ticked { " ✓ " } else { " · " }, kind), Span::styled(format!("{word:<10}"), kind), Span::styled(name, path)]).style(row)
        }).collect();
        f.render_widget(Paragraph::new(lines), at);

        if diff.height < 3 { return; }
        let Some(c) = self.changes.get(self.selected) else { return };
        let b = block(format!(" Changes: {} ", end_of(&c.path, (diff.width as usize).saturating_sub(14))), DIM);
        let lines: Vec<Line> = self.diff.iter().skip(self.scroll).take(diff.height as usize).map(|l| Line::from(l.as_str()).style(match l.as_bytes().first() {
            Some(b'+') => Style::new().fg(Color::Green),
            Some(b'-') => Style::new().fg(Color::Red),
            Some(b'@') => Style::new().fg(Color::Cyan),
            _ => Style::new(),
        })).collect();
        f.render_widget(Paragraph::new(lines).block(b), diff);
    }

    /// The keys that count now, and what each does.
    fn keys(&self) -> Vec<Span<'static>> {
        let commit = format!("Commit {}{}", files(self.count()), if self.push { " and push" } else { "" });
        let keys: Vec<(&str, String)> = match &self.step {
            Step::Working(_) => vec![],
            Step::Passphrase { work, .. } => vec![("Enter", "Go on".into()), ("Esc", if *work == Work::Commit { "No commit" } else { "No push" }.into())],
            Step::Done(d) if !d.pushed && self.remote => vec![("p", "Push".into()), ("Esc", "Back to the page".into())],
            Step::Done(_) => vec![("Esc", "Back to the page".into())],
            Step::Write(_) if self.on_files => vec![("Enter", commit), ("Space", "Tick".into()), ("Tab", "Message".into()), ("PgUp/PgDn", "Changes".into()), ("Esc", "Cancel".into())],
            Step::Write(_) => vec![("Enter", commit), ("Tab", "Files".into()), ("Esc", "Cancel".into())],
        };
        keys.into_iter().enumerate().flat_map(|(i, (key, what))| {
            // The main one stands out
            let style = if i == 0 { Style::new().fg(Color::Black).bg(Color::Green) } else { Style::new().add_modifier(Modifier::REVERSED) };
            [Span::styled(format!(" {key} "), style), Span::raw(format!(" {what}   "))]
        }).collect()
    }
}
