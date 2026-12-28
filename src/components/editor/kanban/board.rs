//! The board of a page in the window, and what is done on it: a card chosen,
//! moved, added, renamed, given sub-tasks and an end date, as changes of the
//! page's text (see `orgamnesia_core::kanban`).

use leptos::prelude::*;
use orgamnesia_core::kanban::{self, Board, Card, Moved, View};
use orgamnesia_core::Format;
use wasm_bindgen::JsCast;

use super::super::{dom::after_tick, pane::Pane};
use crate::{actions, edit, i18n::t, state::{AppCtx, Goto}};

/// Pixels the mouse goes, pressed, before it drags the card.
pub(super) const DRAG_FROM: i32 = 5;

/// A column, a row.
pub(super) type Place = (usize, usize);

/// The card under the mouse as it is pressed, drawn again to follow it.
#[derive(Clone, Default)]
pub(super) struct Held {
    pub(super) html: String,
    pub(super) width: f64,
    /// Where the mouse holds it, from its corner.
    pub(super) grip: (f64, f64),
}

impl Held {
    pub(super) fn of(card: &web_sys::Element, x: i32, y: i32) -> Self {
        let r = card.get_bounding_client_rect();
        Self { html: card.outer_html(), width: r.width(), grip: (x as f64 - r.left(), y as f64 - r.top()) }
    }
}

/// The board of a page, `Copy` for its event handlers.
#[derive(Clone, Copy)]
pub(super) struct Kanban {
    pub(super) ctx: AppCtx,
    pub(super) pane: Pane,
    pub(super) format: Format,
    pub(super) board: Memo<Board>,
    /// The states added here, shown without any card yet.
    pub(super) kept: RwSignal<Vec<String>>,
    /// The card chosen.
    pub(super) at: RwSignal<Place>,
    /// The card the mouse drags, and the place it is over.
    pub(super) dragged: RwSignal<Option<(Place, Option<Place>)>>,
    pub(super) root: NodeRef<leptos::html::Div>,
    /// What is typed in its place on the board.
    pub(super) editing: RwSignal<Option<Editing>>,
    /// An answer being written to the page: the field it came from, gone, has nothing more to say.
    pub(super) busy: StoredValue<bool>,
    /// Only the cards of a person (`Some(None)`: of nobody); `None`: all.
    pub(super) who: RwSignal<Option<Option<String>>>,
}

/// What is typed in its place on the board.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Editing {
    /// The card at this line: its title, its description, its end date, its people.
    Card(usize),
    /// The sub-task at this line.
    Task(usize),
    /// A sub-task for the card at this line; a card for this column.
    NewTask(usize),
    NewCard(usize),
}

/// The place under the mouse: its column, and the row there among its cards.
pub(super) fn place_at(x: i32, y: i32) -> Option<Place> {
    let column = document().element_from_point(x as f32, y as f32)?.closest(".kanban-column").ok()??;
    let c = column.get_attribute("data-column")?.parse().ok()?;
    let cards = column.query_selector_all(".kanban-card").ok()?;
    let above = (0..cards.length()).filter_map(|i| cards.item(i)?.dyn_into::<web_sys::Element>().ok()).filter(|el| {
        let r = el.get_bounding_client_rect();
        r.top() + r.height() / 2.0 < y as f64
    }).count();
    Some((c, above))
}

impl Kanban {
    /// `f` given how the page is read as a board.
    pub(super) fn view<T>(self, f: impl FnOnce(View) -> T) -> T {
        let (todo, by_property) = self.ctx.pref_untracked(|p| (p.board_todo(), p.assignee_property));
        f(View::of(self.format, Some(&todo)).by_property(by_property))
    }

    /// The board of `text` as shown: only the cards of the person chosen.
    pub(super) fn shown(self, v: View, text: &str) -> Board {
        let mut b = v.board(text);
        if let Some(who) = self.who.get_untracked() { b.only(who.as_deref()); }
        b
    }

    pub(super) fn focus(self) {
        after_tick(move || if let Some(el) = self.root.try_get_untracked().flatten() { let _ = el.focus(); });
    }

    /// The page changed by `f`, its card chosen. False when nothing changes.
    pub(super) fn change(self, f: impl FnOnce(View, &str) -> Option<Moved>) -> bool {
        let text = self.pane.content.get_untracked();
        let done = self.view(|v| {
            let m = f(v, &text)?;
            let place = self.shown(v, &m.text).find(m.line);
            Some((m, place))
        });
        let Some((m, place)) = done else { return false };
        self.set_text(m.text, m.line);
        if let Some(place) = place { self.at.set(place); }
        self.focus();
        true
    }

    pub(super) fn set_text(self, text: String, line: usize) {
        let caret = edit::nth_line_start(&text.chars().collect::<Vec<_>>(), line);
        self.pane.set_page(text, caret);
    }

    pub(super) fn chosen(self) -> Option<Card> {
        self.board.with_untracked(|b| b.card(b.within(self.at.get_untracked())).cloned())
    }

    pub(super) fn step(self, across: isize, down: isize) {
        self.at.update(|at| *at = self.board.with_untracked(|b| b.step(*at, across, down)));
        after_tick(move || {
            let Some(root) = self.root.try_get_untracked().flatten() else { return };
            if let Ok(Some(card)) = root.query_selector(".kanban-card.active") { card.scroll_into_view_with_bool(false); }
        });
    }

    /// The card chosen to the next column (`across`), or among those of its own (`down`).
    pub(super) fn shift(self, across: isize, down: isize) {
        let Some(card) = self.chosen() else { return };
        let target = self.board.with_untracked(|b| {
            let (c, r) = b.find(card.line)?;
            let column = c.checked_add_signed(across).filter(|c| *c < b.columns.len())?;
            let row = r.checked_add_signed(down).filter(|r| down == 0 || *r < b.columns[c].cards.len())?;
            Some((column, (down != 0).then_some(row)))
        });
        if let Some((column, index)) = target { self.move_card(card.line, column, index); }
    }

    pub(super) fn move_card(self, line: usize, column: usize, index: Option<usize>) {
        let index = index.map(|i| self.index_in_all(line, column, i));
        if !self.change(|v, text| v.move_card(text, line, column, index, &actions::now())) { self.ctx.notify_t("kanban_not_moved", ""); }
    }

    /// The place `index` among the cards shown of `column` (the one at `line` aside),
    /// among all of them: the same when none is hidden.
    fn index_in_all(self, line: usize, column: usize, index: usize) -> usize {
        if self.who.get_untracked().is_none() { return index; }
        let lines = |b: &Board| b.columns.get(column).map(|c| c.cards.iter().map(|k| k.line).filter(|l| *l != line).collect::<Vec<_>>()).unwrap_or_default();
        let all = lines(&self.view(|v| v.board(&self.pane.content.get_untracked())));
        let shown = self.board.with_untracked(lines);
        let at = |l: &usize| all.iter().position(|a| a == l);
        match shown.get(index) {
            Some(l) => at(l).unwrap_or(all.len()),
            None => shown.last().and_then(at).map_or(all.len(), |p| p + 1),
        }
    }

    /// The card dragged let go.
    pub(super) fn drop(self) {
        let Some((from, over)) = self.dragged.get_untracked() else { return };
        self.dragged.set(None);
        let Some((column, row)) = over else { return };
        // Its place is counted among the others
        let row = if column == from.0 && row > from.1 { row - 1 } else { row };
        if (column, row) == from { return; }
        if let Some(line) = self.board.with_untracked(|b| b.card(from).map(|c| c.line)) { self.move_card(line, column, Some(row)); }
    }

    pub(super) fn add(self, column: usize) {
        if self.board.with_untracked(|b| b.columns.get(column).is_some()) { self.edit(Editing::NewCard(column)); }
    }

    pub(super) fn add_column(self) {
        let ctx = self.ctx;
        ctx.ask_text(t("kanban_new_column", ctx.lang.get_untracked()).to_string(), String::new(), vec![], move |title| {
            let text = self.pane.content.get_untracked();
            let added = self.view(|v| {
                let (new, column) = v.add_column(&text, &title)?;
                let name = v.board(&new).columns.get(column)?.title.clone();
                Some((new, column, name))
            });
            let Some((new, column, name)) = added else { return };
            if new != text {
                self.set_text(new, 0);
            } else if self.board.with_untracked(|b| b.columns.get(column).is_some_and(|c| c.shown)) {
                return ctx.notify_t("kanban_column_exists", "");
            }
            self.kept.update(|k| k.push(name));
            self.at.set((column, 0));
            self.focus();
            after_tick(move || {
                let Some(root) = self.root.try_get_untracked().flatten() else { return };
                if let Ok(Some(el)) = root.query_selector(&format!("[data-column='{column}']")) { el.scroll_into_view_with_bool(false); }
            });
        });
    }

    /// The card chosen edited on the board: its title, its description, its end date.
    pub(super) fn rename(self) {
        if let Some(card) = self.chosen() { self.edit(Editing::Card(card.line)); }
    }

    /// A sub-task added to the card chosen, typed on it.
    pub(super) fn add_task(self) {
        if let Some(card) = self.chosen() { self.edit(Editing::NewTask(card.line)); }
    }

    /// `what` typed in its place on the board, its (first) field focused.
    pub(super) fn edit(self, what: Editing) { self.edit_at(what, ".kanban-input"); }

    /// `what` typed in its place on the board, the field `selector` focused.
    fn edit_at(self, what: Editing, selector: &'static str) {
        self.editing.set(Some(what));
        after_tick(move || {
            let Some(root) = self.root.try_get_untracked().flatten() else { return };
            let field = root.query_selector(selector).ok().flatten().and_then(|el| el.dyn_into::<web_sys::HtmlInputElement>().ok());
            if let Some(field) = field { let _ = field.focus(); field.select(); }
        });
    }

    /// The card at `line` given its title, description, end date and people, as one change.
    pub(super) fn save_card(self, line: usize, title: String, description: String, due: String, people: String) {
        self.editing.set(None);
        let mut bad = false;
        let people = orgamnesia_core::people::typed(&people);
        let edit = kanban::CardEdit { title: &title, description: &description, due: &due, people: &people };
        self.change(|v, text| v.edit_card(text, line, &edit, actions::today()).unwrap_or_else(|_| { bad = true; None }));
        if bad { self.ctx.notify_t("not_a_date", &due); }
        self.focus();
    }

    /// What was typed for `what` written in the page; `more`: a field again for the next one (a card, a sub-task).
    pub(super) fn commit(self, what: Editing, typed: String, more: bool) {
        self.busy.set_value(true);
        self.editing.set(None);
        let _ = match what {
            // Saved whole (see `save_card`)
            Editing::Card(_) => false,
            Editing::Task(line) => self.change(|v, text| v.rename_task(text, line, &typed)),
            Editing::NewTask(line) => self.change(|v, text| v.add_task(text, line, &typed)),
            Editing::NewCard(column) => self.change(|v, text| v.add_card(text, column, &typed)),
        };
        self.busy.set_value(false);
        let new = matches!(what, Editing::NewTask(_) | Editing::NewCard(_));
        if more && new && !typed.trim().is_empty() { self.edit(what); } else { self.focus(); }
    }

    /// The end date of the card chosen, typed or picked on it.
    pub(super) fn due(self) {
        if let Some(card) = self.chosen() { self.edit_at(Editing::Card(card.line), ".kanban-due"); }
    }

    /// The checkbox of the line `line`, on the card at `at`, ticked or unticked.
    pub(super) fn tick(self, at: Place, line: usize) {
        self.at.set(at);
        self.change(|v, text| v.tick(text, line));
    }

    /// The checkbox `n` of the card chosen (its own first, when it has one).
    pub(super) fn tick_nth(self, n: usize) {
        let Some(card) = self.chosen() else { return };
        let at = self.board.with_untracked(|b| b.within(self.at.get_untracked()));
        if let Some(line) = card.boxes().nth(n) { self.tick(at, line); }
    }

    /// The page marked to open as a board, or no more.
    pub(super) fn keep(self) {
        let text = self.pane.content.get_untracked();
        let marked = kanban::mark(&text, self.format);
        self.set_text(kanban::set_mark(&text, self.format, !marked), 0);
        self.focus();
    }

    pub(super) fn undo(self, redo: bool) {
        self.pane.undo(redo);
        self.at.update(|at| *at = self.board.with_untracked(|b| b.within(*at)));
    }

    /// The text of the page, at the card chosen.
    pub(super) fn open_text(self, shown: RwSignal<bool>) {
        let goto = self.chosen().map_or(Goto::Focus, |c| Goto::Line(c.line));
        // Its editor is built first, then finds where to go
        shown.set(false);
        self.ctx.work.goto.set(Some((self.pane.path.get_value(), goto)));
    }

    /// A key on the board; false when it is not one of its own.
    pub(super) fn key(self, e: &web_sys::KeyboardEvent, shown: RwSignal<bool>) -> bool {
        let bound = |id: &str| self.ctx.keybindings.with_untracked(|kb| kb.editor.get(id).is_some_and(|b| b.iter().any(|b| crate::keybindings::key_matches(e, b))));
        // In the middle of a chord (C-c k), the key is not the board's
        if self.ctx.chord_pending() { return false; }
        if bound("undo") { self.undo(false); return true; }
        if bound("redo") { self.undo(true); return true; }
        if e.ctrl_key() || e.alt_key() || e.meta_key() { return false; }
        let on_button = e.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()).is_some_and(|el| el.closest("button").ok().flatten().is_some());
        // By the place of the key: a digit wants Shift on some keyboards
        let code = e.code();
        let digit = code.strip_prefix("Digit").or_else(|| code.strip_prefix("Numpad")).and_then(|d| d.parse::<usize>().ok());
        if let Some(n) = digit.and_then(|d| d.checked_sub(1)) { self.tick_nth(n); return true; }
        match (e.key().as_str(), e.shift_key()) {
            ("ArrowLeft", false) => self.step(-1, 0),
            ("ArrowRight", false) => self.step(1, 0),
            ("ArrowUp", false) => self.step(0, -1),
            ("ArrowDown", false) => self.step(0, 1),
            ("ArrowLeft", true) => self.shift(-1, 0),
            ("ArrowRight", true) => self.shift(1, 0),
            ("ArrowUp", true) => self.shift(0, -1),
            ("ArrowDown", true) => self.shift(0, 1),
            ("Enter", _) if !on_button => self.open_text(shown),
            ("n", _) => self.add(self.board.with_untracked(|b| b.within(self.at.get_untracked())).0),
            ("N", _) => self.add_column(),
            ("r", _) => self.rename(),
            ("s", _) => self.add_task(),
            ("d", _) => self.due(),
            ("k", _) => self.keep(),
            ("u", _) => self.undo(false),
            _ => return false,
        }
        true
    }
}

