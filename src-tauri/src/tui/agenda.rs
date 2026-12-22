//! The agenda over the page (`agenda`, as org-mode's `C-c a a`): the calendar of
//! the month, the dated headlines of the week, and its keys (as org-mode's).

use orgamnesia_core::{agenda::{self, When}, edit::Stamp, AgendaHit, Format};

use ratatui::{style::{Color, Modifier, Style}, widgets::calendar::CalendarEventStore};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::{commands::Then, frames::{Popup, Target}, App, Mode};

/// A day as the calendar widget takes it.
fn date(day: i64) -> time::Date {
    let (y, m, d) = agenda::date_of(day);
    time::Date::from_calendar_date(y, time::Month::try_from(m as u8).unwrap_or(time::Month::January), d as u8).unwrap_or(time::Date::MIN)
}

/// The calendar of the month of the week from `from`: today reversed, the days
/// having a page in the journal green and underlined, the week shown bold.
fn calendar(from: i64, today: i64, journal: &std::collections::HashSet<i64>) -> (time::Date, CalendarEventStore) {
    let mut store = CalendarEventStore::default();
    for &day in journal { store.add(date(day), Style::new().fg(Color::Green).add_modifier(Modifier::UNDERLINED)); }
    for day in from..from + 7 {
        let style = store.0.get(&date(day)).copied().unwrap_or_default();
        store.add(date(day), style.add_modifier(Modifier::BOLD).fg(Color::Yellow));
    }
    let style = store.0.get(&date(today)).copied().unwrap_or_default();
    store.add(date(today), style.add_modifier(Modifier::REVERSED));
    (date(from), store)
}

/// What puts a headline of the agenda on its day, as org-mode writes it.
fn agenda_label(h: &AgendaHit) -> String {
    match (h.when, h.late) {
        (When::Scheduled, 0) => "Scheduled:".into(),
        (When::Scheduled, n) => format!("Sched.{n}x:"),
        (When::Deadline, 0) => "Deadline:".into(),
        (When::Deadline, n) if n > 0 => format!("{n} d. ago:"),
        (When::Deadline, n) => format!("In {} d.:", -n),
        (When::Timestamp, _) => String::new(),
        (When::Page, _) => "Day page:".into(),
    }
}

impl App {
    /// The agenda of the week from the day `from`, over the page, its line `selected` chosen.
    pub(super) fn agenda(&mut self, from: i64, selected: usize) {
        // Read from the pages as written: those edited are saved first
        if !(self.save() && self.save_other()) { return; }
        self.status.clear();
        let today = super::editor::now().day_number();
        let hits = self.project.agenda(self.prefs.todo().as_ref(), from, 7, today);
        let journal: std::collections::HashSet<i64> = self.project.files().iter().filter_map(|f| agenda::day_of_name(&f.name)).collect();
        let (mut rows, mut items): (Vec<Option<AgendaHit>>, Vec<(String, Target)>) = (vec![], vec![]);
        for day in from..from + 7 {
            let s = Stamp { year: 1970, month: 1, day: 1, time: None, active: true, rest: String::new() }.on(day);
            let name = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"][agenda::weekday(day) as usize];
            items.push((format!("{name}\t{}\t{}", s.date_field(), if day == today { "(today)" } else { "" }), Target::None));
            rows.push(None);
            for h in hits.iter().filter(|h| h.day == day) {
                let time = h.time.as_deref().map(|t| format!("{t} ")).unwrap_or_default();
                let label = agenda_label(h);
                let kw = h.keyword.as_deref().map(|k| format!("{k} ")).unwrap_or_default();
                items.push((format!("  {}\t{time}{label}\t{kw}{}", h.page, h.title), Target::Page(h.path.clone(), h.line)));
                rows.push(Some(h.clone()));
            }
        }
        let mut p = Popup {
            keys: Some("↑/↓ lines · Enter go to the page · t state · s/d plan · S-←/→ ±1 day · ←/→ f/b week · . today · Esc"),
            ..Popup::pick(format!("Agenda, week of {}", Stamp { year: 1970, month: 1, day: 1, time: None, active: true, rest: String::new() }.on(from).date_field()), items)
        };
        if p.targets.get(selected).is_some_and(|t| *t != Target::None) { p.selected = selected; }
        p.agenda = Some((from, rows));
        p.calendar = Some(calendar(from, today, &journal));
        p.table = true;
        self.show_screen(super::screens::Screen::Agenda(from), p);
    }

    /// The keys of the agenda: ↑/↓ (or the keys of the lines, `next`/`previous`)
    /// every line, the days too, Enter the page of an entry (the agenda closed), ←/→ the weeks, S-←/→ a day earlier/later, and
    /// those of `agenda_key`. False when the key is none of those.
    pub(super) fn agenda_keys(&mut self, key: KeyEvent, next: bool, previous: bool) -> bool {
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        let walk = |app: &mut App, by: isize| if let Mode::Popup(p) = &mut app.mode {
            p.selected = p.selected.saturating_add_signed(by).min(p.targets.len().saturating_sub(1));
        };
        match key.code {
            KeyCode::Right if shift => self.agenda_key('+'),
            KeyCode::Left if shift => self.agenda_key('-'),
            KeyCode::Right => self.agenda_key('f'),
            KeyCode::Left => self.agenda_key('b'),
            // An entry: its page, at its line, in the place of the agenda (closed)
            KeyCode::Enter => {
                let Some(target @ Target::Page(..)) = self.popup().and_then(|p| p.targets.get(p.selected).cloned()) else { return true };
                self.close_screen(orgamnesia_core::special::Special::Agenda);
                self.open(target);
                true
            }
            KeyCode::Down => { walk(self, 1); true }
            KeyCode::Up => { walk(self, -1); true }
            _ if next => { walk(self, 1); true }
            _ if previous => { walk(self, -1); true }
            KeyCode::Char(c) => self.agenda_key(c),
            _ => false,
        }
    }

    /// A key on the agenda: `t` the next TODO state, `s`/`d` its dates, `f`/`b`
    /// the next/previous week, `.` this week, `+`/`-` (S-→/S-←) a day later/earlier.
    /// False when the key is none of those.
    pub(super) fn agenda_key(&mut self, key: char) -> bool {
        let Some(Popup { agenda: Some((from, rows)), selected, .. }) = self.popup() else { return false };
        let (from, selected, hit) = (*from, *selected, rows.get(*selected).cloned().flatten());
        let today = super::editor::now().day_number();
        match (key, hit) {
            ('f', _) => self.agenda(from + 7, 0),
            ('b', _) => self.agenda(from - 7, 0),
            ('.', _) => self.agenda(agenda::week_start(today), 0),
            // The page of the day: only opened
            ('t' | 's' | 'd' | '+' | '-', Some(h)) if h.when == When::Page => {}
            ('t', Some(h)) => {
                let Some(keywords) = self.prefs.todo() else { self.status = "TODO states are off (Settings › Editing)".into(); return true };
                let format = Format::of_page(&h.path);
                self.change_page(&h.path, |text| agenda::cycle_todo(text, h.line, &keywords, format, true, &super::editor::now()));
                self.agenda(from, selected);
            }
            ('s' | 'd', Some(h)) => {
                let (key, when) = if key == 's' { (agenda::SCHEDULED, When::Scheduled) } else { (agenda::DEADLINE, When::Deadline) };
                let text = self.page_text(&h.path);
                let typed = agenda::entries(&text, self.prefs.todo().as_ref(), Format::of_page(&h.path)).iter()
                    .find(|e| e.line == h.line).map(|e| agenda::typed_date(e, when)).unwrap_or_default();
                self.ask(&format!("{key} (2026-12-01, +3d, fri, 14:30; - removes): "), &typed, Then::AgendaPlan { path: h.path, line: h.line, key, from, selected });
            }
            ('+' | '-', Some(h)) => {
                let days = if key == '+' { 1 } else { -1 };
                let todo = self.prefs.todo();
                let format = Format::of_page(&h.path);
                self.change_page(&h.path, |text| {
                    let e = agenda::entries(text, todo.as_ref(), format).into_iter().find(|e| e.line == h.line)?;
                    agenda::shift(text, &e, h.when, h.stamp, days).map(|e| vec![e])
                });
                self.agenda(from, selected);
            }
            ('t' | 's' | 'd' | '+' | '-', None) => {}
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_calendar_of_the_agenda() {
        use ratatui::widgets::calendar::DateStyler;
        let day = |d| agenda::day_of(2026, 11, d);
        let (shown, store) = calendar(day(23), day(25), &[day(24), day(30)].into());
        assert_eq!(shown, date(day(23)));
        assert_eq!(store.get_style(date(day(25))), Style::new().fg(Color::Yellow).add_modifier(Modifier::BOLD | Modifier::REVERSED));
        assert_eq!(store.get_style(date(day(24))), Style::new().fg(Color::Yellow).add_modifier(Modifier::UNDERLINED | Modifier::BOLD));
        assert_eq!(store.get_style(date(day(30))), Style::new().fg(Color::Green).add_modifier(Modifier::UNDERLINED));
        assert_eq!(store.get_style(date(day(22))), Style::new());
    }
}
