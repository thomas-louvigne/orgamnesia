//! A page shown as a kanban board in its window (see `orgamnesia_core::kanban`),
//! to look at only: its columns side by side, the card chosen with the arrows or
//! the mouse, Enter to its text. Its cards are edited in the text.

use orgamnesia_core::{kanban, kanban::{Board, View}, keybindings::EditorAction, TodoKeywords};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Position, Rect};

use super::{editor::columns, frames::{Popup, Target}, App, Editor, Mode};

mod draw;
pub(super) use draw::draw;

/// The board an editor shows in the place of its text.
#[derive(Default)]
pub struct BoardView {
    /// The column and the row of the card chosen.
    pub at: (usize, usize),
    /// The first card drawn in each column.
    tops: Vec<usize>,
    /// Where the columns and the cards are drawn, for the mouse.
    column_areas: Vec<(Rect, usize)>,
    card_areas: Vec<(Rect, (usize, usize))>,
}

impl BoardView {
    /// Where the card `n` of those drawn is.
    #[cfg(test)]
    pub(super) fn card_area(&self, n: usize) -> Rect { self.card_areas[n].0 }
}

impl Editor {
    fn board_of(&self, todo: Option<&TodoKeywords>) -> Option<Board> {
        let text = self.text();
        self.board.as_ref()?;
        Some(View::of(self.format(), todo).board(&text))
    }

    /// The button at the right of its top border, when the page is marked to open as a board.
    pub fn switch_label(&self) -> Option<&'static str> {
        if self.board.is_some() { return Some(" [Text view] "); }
        (self.page && kanban::mark(&self.text(), self.format())).then_some(" [Kanban view] ")
    }

    /// The page as a board when it is marked so.
    pub fn open_board(&mut self) {
        if self.page && kanban::mark(&self.text(), self.format()) { self.board = Some(Box::default()); }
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

    /// A right click on a page of the list: as a board, or as text;
    /// what changed in it since the last commit. False elsewhere.
    pub(super) fn page_menu(&mut self, x: u16, y: u16) -> bool {
        let a = self.list_area;
        if !matches!(self.mode, Mode::Normal) || x <= a.x || x + 1 >= a.x + a.width || y <= a.y || y + 1 >= a.y + a.height { return false; }
        let row = self.list.offset() + (y - a.y - 1) as usize;
        let Some(orgamnesia_core::tree::Row::Page { name, file, .. }) = self.rows().into_iter().nth(row) else { return false };
        let change = self.prefs.git_ext.then(|| crate::git::page_change(&self.project.path, &file.path).ok().flatten()).flatten();
        let mut items = vec![(" Kanban view".into(), Target::View(file.path.clone(), true)), (" Text view".into(), Target::View(file.path, false))];
        if let Some(c) = change { items.push((" Changes since the last commit".into(), Target::Change(c))); }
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

    /// An action of the editor on a board: moving among the cards; editing goes
    /// back to the text, said so. `None` when there is no board, or it is not one of the text's.
    pub(super) fn board_action(&mut self, id: &str) -> Option<bool> {
        self.editor.as_ref()?.board.as_ref()?;
        EditorAction::from_id(id)?;
        match id {
            "next_line" => self.board_step(0, 1),
            "previous_line" => self.board_step(0, -1),
            "forward_char" => self.board_step(1, 0),
            "backward_char" => self.board_step(-1, 0),
            // Done in the text
            "find" | "find_previous" | "replace" => { self.toggle_board(); return None; }
            "undo" | "redo" | "keyboard_quit" => return None,
            _ => self.text_to_edit(),
        }
        Some(false)
    }

    fn text_to_edit(&mut self) {
        let keys = self.shortcut("kanban").map(|k| format!(", or {k}")).unwrap_or_default();
        self.status = format!("a board to look at: Enter edits the card in the text{keys}");
    }

    /// A key on the board; false when there is none, or it is for the editor (Esc).
    pub(super) fn board_key(&mut self, key: KeyEvent) -> bool {
        if self.editor.as_ref().is_none_or(|e| e.board.is_none()) || key.code == KeyCode::Esc { return false; }
        if key.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) { return true; }
        match key.code {
            KeyCode::Left => self.board_step(-1, 0),
            KeyCode::Right => self.board_step(1, 0),
            KeyCode::Up => self.board_step(0, -1),
            KeyCode::Down => self.board_step(0, 1),
            KeyCode::Home => self.board_step(0, isize::MIN),
            KeyCode::End => self.board_step(0, isize::MAX),
            KeyCode::Enter => self.toggle_board(),
            KeyCode::Char(_) => self.text_to_edit(),
            _ => {}
        }
        true
    }

    fn board_step(&mut self, across: isize, down: isize) {
        let Some(board) = self.board() else { return };
        if let Some(b) = self.editor.as_mut().and_then(|e| e.board.as_mut()) { b.at = board.step(b.at, across, down); }
    }

    /// The mouse pressed on the board: the card there chosen (in a column, its last).
    pub(super) fn board_press(&mut self, x: u16, y: u16) {
        let Some(b) = self.editor.as_mut().and_then(|e| e.board.as_mut()) else { return };
        let at = Position::new(x, y);
        let card = b.card_areas.iter().find(|(a, _)| a.contains(at)).map(|(_, p)| *p);
        let column = b.column_areas.iter().find(|(a, _)| a.contains(at)).map(|(_, c)| (*c, usize::MAX));
        if let Some(p) = card.or(column) { b.at = p; }
        self.board_step(0, 0);
    }
}
