//! A page shown as a kanban board in its window (see `orgamnesia_core::kanban`):
//! its columns side by side, the card chosen with the arrows, moved with Shift
//! or the mouse, added, renamed. The text edited stays that of the editor.

use orgamnesia_core::{kanban::{self, Board, Card, Columns, Moved, Tick, View}, keybindings::EditorAction, TodoKeywords};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph};

use super::{commands::Then, editor::columns, frames::{Popup, Target}, view, App, Editor, Mode};

/// The narrowest a column gets: the others are then out of sight.
const NARROW: u16 = 24;
const KEYS: &str = " ←↑↓→ · S-arrows move · Enter text · n card · N column · r rename · 1-9 tick · c columns · k keep · u undo ";

/// A column, a row.
type Place = (usize, usize);

/// The board an editor shows in the place of its text.
#[derive(Default)]
pub struct BoardView {
    /// The column and the row of the card chosen.
    pub at: (usize, usize),
    /// What the columns are, when chosen here (else as the page says).
    pub by: Option<Columns>,
    /// The states added here, shown without any card yet.
    kept: Vec<String>,
    /// The first card drawn in each column.
    tops: Vec<usize>,
    /// Where the columns and the cards are drawn, for the mouse.
    column_areas: Vec<(Rect, usize)>,
    card_areas: Vec<(Rect, (usize, usize))>,
    /// Where the checkboxes are drawn, and their lines in the page.
    box_areas: Vec<(Rect, usize)>,
    /// The card the mouse took, and the place it is over.
    dragged: Option<(Place, Option<Place>)>,
    /// Where the mouse is, dragging it.
    mouse: (u16, u16),
}

impl BoardView {
    /// Where the card `n` of those drawn is.
    #[cfg(test)]
    pub(super) fn card_area(&self, n: usize) -> Rect { self.card_areas[n].0 }

    /// The column under (`x`, `y`), and the place there among its cards.
    fn place(&self, x: u16, y: u16) -> Option<(usize, usize)> {
        let at = Position::new(x, y);
        let (_, column) = *self.column_areas.iter().find(|(a, _)| a.contains(at))?;
        let cards = self.card_areas.iter().filter(|(_, (c, _))| *c == column);
        let row = cards.clone().filter(|(a, _)| a.y + a.height / 2 < y).map(|(_, (_, r))| r + 1).max()
            .or_else(|| cards.map(|(_, (_, r))| *r).min()).unwrap_or(0);
        Some((column, row))
    }
}

impl Editor {
    fn board_of(&self, todo: Option<&TodoKeywords>) -> Option<Board> {
        let text = self.text();
        let b = self.board.as_ref()?;
        let mut board = View::of(&text, self.format(), todo, b.by).board(&text);
        board.keep(&b.kept);
        Some(board)
    }

    /// The button at the right of its top border, when the page is marked to open as a board.
    pub fn switch_label(&self) -> Option<&'static str> {
        if self.board.is_some() { return Some(" [Text view] "); }
        (self.page && kanban::mark(&self.text(), self.format()).is_some()).then_some(" [Kanban view] ")
    }

    /// The page as a board when it is marked so.
    pub fn open_board(&mut self) {
        if self.page && kanban::mark(&self.text(), self.format()).is_some() { self.board = Some(Box::default()); }
    }
}

impl App {
    /// The board of the page edited, when it is shown as one.
    fn board(&self) -> Option<Board> {
        self.editor.as_ref()?.board_of(Some(&self.prefs.board_todo()))
    }

    /// The page edited from its text to its board, on the card of the cursor, and
    /// back, the cursor on the card chosen.
    pub(super) fn toggle_board(&mut self) {
        self.edit_previewed();
        let todo = self.prefs.board_todo();
        let Some(e) = self.editor.as_mut().filter(|e| e.page) else { return };
        if e.board.is_some() {
            let line = e.board_of(Some(&todo)).and_then(|b| b.card(b.within(e.board.as_ref()?.at)).map(|c| c.line));
            e.board = None;
            if let Some(line) = line { e.goto_line(line); }
            return;
        }
        let line = e.line();
        (e.board, e.mark) = (Some(Box::default()), None);
        let Some(board) = e.board_of(Some(&todo)) else { return };
        let card = board.columns.iter().flat_map(|c| &c.cards).filter(|c| (c.line..c.end).contains(&line)).max_by_key(|c| c.line);
        if let (Some(at), Some(b)) = (card.and_then(|c| board.find(c.line)), &mut e.board) { b.at = at; }
    }

    /// The page at `path` opened as a board, or as text.
    pub(super) fn open_view(&mut self, path: &str, board: bool) {
        self.mode = Mode::Normal;
        self.edit(path);
        let Some(e) = self.editor.as_mut().filter(|e| e.path == path) else { return };
        if e.board.is_some() != board { self.toggle_board(); }
    }

    /// A right click on a page of the list: as a board, or as text. False elsewhere.
    pub(super) fn page_menu(&mut self, x: u16, y: u16) -> bool {
        let a = self.list_area;
        if !matches!(self.mode, Mode::Normal) || x <= a.x || x + 1 >= a.x + a.width || y <= a.y || y + 1 >= a.y + a.height { return false; }
        let row = self.list.offset() + (y - a.y - 1) as usize;
        let Some(orgamnesia_core::tree::Row::Page { name, file, .. }) = self.rows().into_iter().nth(row) else { return true };
        let items = vec![(" Kanban view".into(), Target::View(file.path.clone(), true)), (" Text view".into(), Target::View(file.path, false))];
        self.mode = Mode::Popup(Popup::pick(name, items));
        true
    }

    /// A click on the button of the page's top border (see `switch_label`): from its text to its board, and back.
    pub(super) fn click_switch(&mut self, x: u16, y: u16) -> bool {
        let a = self.page_area;
        let Some(label) = self.editor.as_ref().and_then(Editor::switch_label) else { return false };
        let right = (a.x + a.width).saturating_sub(1);
        if !matches!(self.mode, Mode::Normal) || y != a.y || x >= right || x + (columns(label) as u16) < right { return false; }
        self.toggle_board();
        true
    }

    /// An editing action on a board: moving among the cards, moving one, undo.
    /// `None` when there is no board, or it is not one of the text's.
    pub(super) fn board_action(&mut self, id: &str) -> Option<bool> {
        self.editor.as_ref()?.board.as_ref()?;
        EditorAction::from_id(id)?;
        match id {
            "next_line" => self.board_step(0, 1),
            "previous_line" => self.board_step(0, -1),
            "forward_char" => self.board_step(1, 0),
            "backward_char" => self.board_step(-1, 0),
            "todo_next" => self.board_move(1, 0),
            "todo_prev" => self.board_move(-1, 0),
            "move_line_down" => self.board_move(0, 1),
            "move_line_up" => self.board_move(0, -1),
            "new_heading" => self.ask_card(),
            // Done in the text
            "find" | "find_previous" | "replace" => { self.toggle_board(); return None; }
            "undo" | "redo" | "keyboard_quit" => return None,
            _ => {
                let keys = self.shortcut("kanban").map(|k| format!(" ({k})")).unwrap_or_default();
                self.status = format!("shown as a board: back to the text to edit it{keys}");
            }
        }
        Some(false)
    }

    /// A key on the board; false when there is none, or it is for the editor (Esc).
    pub(super) fn board_key(&mut self, key: KeyEvent) -> bool {
        if self.editor.as_ref().is_none_or(|e| e.board.is_none()) || key.code == KeyCode::Esc { return false; }
        if key.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) { return true; }
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        let by = |d: isize, across: bool| if across { (d, 0) } else { (0, d) };
        let arrow = match key.code {
            KeyCode::Left => Some(by(-1, true)),
            KeyCode::Right => Some(by(1, true)),
            KeyCode::Up => Some(by(-1, false)),
            KeyCode::Down => Some(by(1, false)),
            _ => None,
        };
        match (key.code, arrow) {
            (_, Some((c, r))) if shift => self.board_move(c, r),
            (_, Some((c, r))) => self.board_step(c, r),
            (KeyCode::Home, _) => self.board_step(0, isize::MIN),
            (KeyCode::End, _) => self.board_step(0, isize::MAX),
            (KeyCode::Enter, _) => self.toggle_board(),
            (KeyCode::Char('n'), _) => self.ask_card(),
            (KeyCode::Char('N'), _) => self.ask("New column: ", "", Then::NewColumn),
            (KeyCode::Char('r'), _) => if let Some(card) = self.chosen_card() {
                self.ask("Card: ", &card.title, Then::RenameCard(card.line));
            },
            (KeyCode::Char(d @ '1'..='9'), _) => {
                let line = self.chosen_card().and_then(|c| c.boxes().nth(d as usize - '1' as usize));
                if let Some(line) = line { self.change_board(|v, text| v.tick(text, line)); }
            }
            (KeyCode::Char('c'), _) => self.other_columns(),
            (KeyCode::Char('k'), _) => self.keep_board(),
            (KeyCode::Char('u'), _) => if let Some(e) = &mut self.editor { e.action("undo", 1, None); },
            _ => {}
        }
        true
    }

    fn chosen_card(&self) -> Option<Card> {
        let board = self.board()?;
        board.card(board.within(self.editor.as_ref()?.board.as_ref()?.at)).cloned()
    }

    fn board_step(&mut self, across: isize, down: isize) {
        let Some(board) = self.board() else { return };
        if let Some(b) = self.editor.as_mut().and_then(|e| e.board.as_mut()) { b.at = board.step(b.at, across, down); }
    }

    /// The card chosen to the next column (`across`), or among those of its own (`down`).
    fn board_move(&mut self, across: isize, down: isize) {
        let (Some(board), Some(card)) = (self.board(), self.chosen_card()) else { return };
        let Some((c, r)) = board.find(card.line) else { return };
        let Some(column) = c.checked_add_signed(across).filter(|c| *c < board.columns.len()) else { return };
        let Some(row) = r.checked_add_signed(down) else { return };
        if down != 0 && row >= board.columns[c].cards.len() { return; }
        self.move_card(card.line, column, (down != 0).then_some(row));
    }

    fn move_card(&mut self, line: usize, column: usize, index: Option<usize>) {
        let now = super::editor::now();
        if !self.change_board(|v, text| v.move_card(text, line, column, index, &now)) {
            self.status = "not moved: only the cards under the same headline change places".into();
        }
    }

    /// The page changed by `f`, its card chosen. False when nothing changes.
    pub(super) fn change_board(&mut self, f: impl FnOnce(View, &str) -> Option<Moved>) -> bool {
        let todo = self.prefs.board_todo();
        let Some(e) = &mut self.editor else { return false };
        let by = e.board.as_ref().and_then(|b| b.by);
        let text = e.text();
        let view = View::of(&text, e.format(), Some(&todo), by);
        let Some(m) = f(view, &text) else { return false };
        e.set_text(&m.text);
        if let (Some(at), Some(b)) = (view.board(&m.text).find(m.line), &mut e.board) {
            // The columns stay what they are, whatever the page now holds
            (b.at, b.by) = (at, Some(view.by));
        }
        true
    }

    /// A column called `title` added to the board, and chosen.
    pub(super) fn add_column(&mut self, title: &str) {
        let todo = self.prefs.board_todo();
        let Some(e) = &mut self.editor else { return };
        let text = e.text();
        let view = View::of(&text, e.format(), Some(&todo), e.board.as_ref().and_then(|b| b.by));
        let Some((new, column)) = view.add_column(&text, title) else { return };
        let there = new == text && e.board_of(Some(&todo)).is_some_and(|b| b.columns[column].shown);
        if there { self.status = "not added: this column is already there".into(); return; }
        if new != text { e.set_text(&new); }
        let name = view.board(&new).columns[column].title.clone();
        if let Some(b) = &mut e.board {
            (b.at, b.by) = ((column, 0), Some(view.by));
            if view.by == Columns::States { b.kept.push(name); }
        }
    }

    fn ask_card(&mut self) {
        let Some(board) = self.board() else { return };
        let Some(at) = self.editor.as_ref().and_then(|e| e.board.as_ref()).map(|b| board.within(b.at).0) else { return };
        let Some(column) = board.columns.get(at) else {
            self.status = "no column yet: N makes one".into();
            return;
        };
        self.ask(&format!("New card in {}: ", column.title), "", Then::NewCard(at));
    }

    /// The columns by TODO states, or by headlines; written in the mark of the page, when it has one.
    fn other_columns(&mut self) {
        let Some(by) = self.board().map(|b| b.by.other()) else { return };
        let Some(e) = &mut self.editor else { return };
        let text = e.text();
        if kanban::mark(&text, e.format()).is_some() { e.set_text(&kanban::set_mark(&text, e.format(), Some(by))); }
        if let Some(b) = &mut e.board { (b.by, b.at) = (Some(by), (0, 0)); }
    }

    /// The page marked to open as a board, or no more.
    fn keep_board(&mut self) {
        let Some(by) = self.board().map(|b| b.by) else { return };
        let Some(e) = &mut self.editor else { return };
        let text = e.text();
        let marked = kanban::mark(&text, e.format()).is_some();
        e.set_text(&kanban::set_mark(&text, e.format(), (!marked).then_some(by)));
        if let Some(b) = &mut e.board { b.by = Some(by); }
        self.status = if marked { "this page opens as text again" } else { "this page now opens as a board" }.into();
    }

    /// The mouse pressed on the board: the card there chosen, and taken.
    pub(super) fn board_press(&mut self, x: u16, y: u16) {
        let Some(b) = self.editor.as_mut().and_then(|e| e.board.as_mut()) else { return };
        let card = b.card_areas.iter().find(|(a, _)| a.contains(Position::new(x, y))).map(|(_, at)| *at);
        match (card, b.place(x, y)) {
            (Some(at), _) => (b.at, b.dragged) = (at, Some((at, None))),
            (None, Some((column, _))) => b.at = (column, usize::MAX),
            _ => {}
        }
        // On a checkbox: ticked, the card not taken
        let ticked = b.box_areas.iter().find(|(a, _)| a.contains(Position::new(x, y))).map(|(_, line)| *line);
        if ticked.is_some() { b.dragged = None; }
        self.board_step(0, 0);
        if let Some(line) = ticked { self.change_board(|v, text| v.tick(text, line)); }
    }

    pub(super) fn board_drag(&mut self, x: u16, y: u16) {
        let Some(b) = self.editor.as_mut().and_then(|e| e.board.as_mut()) else { return };
        let place = b.place(x, y);
        if let Some((_, over)) = &mut b.dragged { (*over, b.mouse) = (place, (x, y)); }
    }

    /// The card taken let go: at the place it is over.
    pub(super) fn board_drop(&mut self) {
        let Some((from, Some((column, row)))) = self.editor.as_mut().and_then(|e| e.board.as_mut()).and_then(|b| b.dragged.take()) else { return };
        // Its place is counted among the others
        let row = if column == from.0 && row > from.1 { row - 1 } else { row };
        if (column, row) == from { return; }
        let Some(line) = self.board().and_then(|b| b.card(from).map(|c| c.line)) else { return };
        self.move_card(line, column, Some(row));
    }
}

/// `text` cut in lines of `width` columns, between words when it can be; three at most.
fn wrapped(text: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let last = lines.len() - 1;
        if !lines[last].is_empty() && columns(&lines[last]) + 1 + columns(word) > width { lines.push(String::new()); }
        else if !lines[last].is_empty() { lines[last].push(' '); }
        for c in word.chars() {
            let last = lines.len() - 1;
            if columns(&lines[last]) + columns(&c.to_string()) > width { lines.push(String::new()); }
            let last = lines.len() - 1;
            lines[last].push(c);
        }
    }
    if lines.len() > 3 {
        lines.truncate(3);
        while columns(&lines[2]) + 1 > width { lines[2].pop(); }
        lines[2].push('…');
    }
    lines
}

/// The checkbox `tick` and its text, `depth` others above it, `width` columns wide.
fn box_lines(tick: Tick, label: &str, depth: usize, width: usize) -> Vec<Line<'static>> {
    let space = (depth * 2).min(width / 2);
    let done = tick == Tick::Done;
    let text = if done { Style::new().add_modifier(Modifier::DIM | Modifier::CROSSED_OUT) } else { Style::new() };
    let mark = Style::new().fg(match tick { Tick::Open => Color::Reset, Tick::Partly => Color::Yellow, Tick::Done => Color::Green });
    wrapped(label, width.saturating_sub(space + 4).max(1)).into_iter().enumerate().map(|(n, l)| Line::from(vec![
        Span::raw(" ".repeat(space)),
        Span::styled(if n == 0 { tick.mark() } else { "   " }, mark),
        Span::raw(" "),
        Span::styled(l, text),
    ])).collect()
}

/// What a card shows, `width` columns wide; its checkboxes: the row and the column
/// they are drawn at, their line in the page.
fn card_lines(card: &Card, width: usize, by: Columns) -> (Vec<Line<'static>>, Vec<(u16, u16, usize)>) {
    let title = if card.done { Style::new().add_modifier(Modifier::DIM) } else { Style::new() };
    let mut boxes = vec![];
    let mut lines: Vec<Line> = match card.tick {
        Some(tick) => { boxes.push((0, 0, card.line)); box_lines(tick, &card.label(), 0, width) }
        None => wrapped(&card.label(), width).into_iter().map(|l| Line::from(l).style(title)).collect(),
    };
    for t in &card.tasks {
        boxes.push((lines.len() as u16, (t.depth * 2).min(width / 2) as u16, t.line));
        lines.extend(box_lines(t.tick, &t.label, t.depth, width));
    }
    let mut details = vec![];
    let mut add = |text: String, color: Color| details.push((text, color));
    // Its state, when its column does not say it
    if let Some(k) = card.keyword.as_ref().filter(|_| by == Columns::Headings) { add(k.clone(), if card.done { Color::Green } else { Color::Red }); }
    if let Some(p) = card.priority { add(format!("[#{p}]"), Color::Red); }
    if let Some(d) = &card.scheduled { add(format!("⏲ {}", d.date_field()), Color::Cyan); }
    if let Some(d) = &card.deadline { add(format!("! {}", d.date_field()), Color::Yellow); }
    if let (done, all @ 1..) = card.checks() { add(format!("☑ {done}/{all}"), Color::Green); }
    if !card.tags.is_empty() { add(format!(":{}:", card.tags.join(":")), Color::Magenta); }
    if let Some((_, p)) = &card.parent { add(format!("‹ {p}"), Color::DarkGray); }
    let mut line: Vec<Span> = vec![];
    let mut used = 0;
    for (text, color) in details {
        let text = wrapped(&text, width).swap_remove(0);
        if used > 0 && used + 1 + columns(&text) > width { lines.push(Line::from(std::mem::take(&mut line))); used = 0; }
        if used > 0 { line.push(Span::raw(" ")); used += 1; }
        used += columns(&text);
        line.push(Span::styled(text, Style::new().fg(color)));
    }
    if !line.is_empty() { lines.push(Line::from(line)); }
    (lines, boxes)
}

/// The board of the editor `e` drawn in `area`.
pub(super) fn draw(f: &mut ratatui::Frame, e: &mut Editor, area: Rect, todo: Option<&TodoKeywords>, active: bool) {
    let Some(board) = e.board_of(todo) else { return };
    let name = view::title_of(&e.path, &e.text());
    let dirty = if e.dirty { " ●" } else { "" };
    let border = if active { Style::new() } else { Style::new().fg(Color::DarkGray) };
    let block = Block::bordered().title(format!(" {name}{dirty} — kanban ")).title_bottom(Line::from(KEYS).style(Style::new().fg(Color::DarkGray))).border_style(border)
        .title(Line::from(e.switch_label().unwrap_or_default()).right_aligned());
    let inner = block.inner(area);
    f.render_widget(block, area);
    let Some(b) = &mut e.board else { return };
    b.at = board.within(b.at);
    b.tops.resize(board.columns.len(), 0);
    b.column_areas.clear();
    b.card_areas.clear();
    b.box_areas.clear();
    if board.columns.is_empty() {
        f.render_widget(Paragraph::new("No column yet: each headline of the page makes one (N: a new one)."), inner);
        return;
    }
    // As many columns as fit, the one chosen among them
    let over = b.dragged.and_then(|(_, over)| over);
    // The states no card has only while one is dragged, to take it there
    let all: Vec<usize> = (0..board.columns.len()).filter(|c| over.is_some() || board.columns[*c].shown).collect();
    let shown = ((inner.width / NARROW).max(1) as usize).min(all.len());
    let first = all.iter().position(|c| *c == b.at.0).unwrap_or(0).saturating_sub(shown - 1);
    let areas = Layout::horizontal(vec![Constraint::Fill(1); shown]).split(inner);
    for (i, area) in (first..first + shown).zip(areas.iter()) {
        let c = all[i];
        let column = &board.columns[c];
        let color = match (board.by, column.done) { (Columns::Headings, _) => Color::Cyan, (_, true) => Color::Green, _ => Color::Red };
        let more = match (i == first && first > 0, i + 1 == first + shown && i + 1 < all.len()) {
            (true, true) => " ‹›", (true, _) => " ‹", (_, true) => " ›", _ => "",
        };
        let style = if over.is_some_and(|o| o.0 == c) { Style::new().fg(Color::Yellow) } else { Style::new().fg(Color::DarkGray) };
        let title = Line::from(format!(" {} ({}){more} ", column.title, column.cards.len())).style(Style::new().fg(color).add_modifier(Modifier::BOLD));
        let block = Block::bordered().title(title).border_style(style);
        let inside = block.inner(*area);
        f.render_widget(block, *area);
        b.column_areas.push((*area, c));
        let cards: Vec<(Vec<Line>, Vec<_>)> = column.cards.iter().map(|k| card_lines(k, inside.width.max(1) as usize, board.by)).collect();
        // The card chosen in view, a line between two cards
        b.tops[c] = b.tops[c].min(cards.len().saturating_sub(1));
        if b.at.0 == c && !cards.is_empty() {
            b.tops[c] = b.tops[c].min(b.at.1);
            let height = |from: usize| cards[from..=b.at.1].iter().map(|(l, _)| l.len() + 1).sum::<usize>() - 1;
            while b.tops[c] < b.at.1 && height(b.tops[c]) > inside.height as usize { b.tops[c] += 1; }
        }
        let mut y = inside.y;
        for (r, (lines, boxes)) in cards.into_iter().enumerate().skip(b.tops[c]) {
            let left = (inside.y + inside.height).saturating_sub(y);
            if left == 0 { break; }
            let area = Rect { y, height: (lines.len() as u16).min(left), ..inside };
            let chosen = active && b.at == (c, r);
            f.render_widget(Paragraph::new(lines).style(if chosen { Style::new().add_modifier(Modifier::REVERSED) } else { Style::new() }), area);
            b.card_areas.push((area, (c, r)));
            b.box_areas.extend(boxes.into_iter().filter(|(row, ..)| *row < area.height)
                .map(|(row, x, line)| (Rect { x: area.x + x, y: area.y + row, width: 3, height: 1 }, line)));
            y += area.height + 1;
        }
    }
    // The card dragged follows the mouse, held by its middle
    let Some((card, width)) = b.dragged.filter(|(_, over)| over.is_some()).and_then(|(from, _)| Some((board.card(from)?, areas[0].width))) else { return };
    let (lines, _) = card_lines(card, width.saturating_sub(2).max(1) as usize, board.by);
    let height = (lines.len() as u16 + 2).min(inner.height);
    let (x, y) = b.mouse;
    let area = Rect {
        x: x.saturating_sub(width / 2).clamp(inner.x, inner.x + inner.width - width),
        y: y.saturating_sub(height / 2).clamp(inner.y, inner.y + inner.height - height),
        width, height,
    };
    f.render_widget(Clear, area);
    f.render_widget(Paragraph::new(lines).block(Block::bordered().border_style(Style::new().fg(Color::Yellow))), area);
}
