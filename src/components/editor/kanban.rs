//! A page shown as a kanban board in the place of its text (see
//! `orgamnesia_core::kanban`): the cards moved with the mouse or Shift+arrows,
//! added, renamed. Each change is one of the page's text, undone as the others.

use leptos::prelude::*;
use orgamnesia_core::kanban::{self, Board, Card, Columns, Moved, Tick, View};
use orgamnesia_core::Format;
use wasm_bindgen::JsCast;

use super::{dom::after_tick, pane::{autosave, Pane}};
use crate::{actions, edit, i18n::t, state::{AppCtx, Goto, Tab}};

/// Pixels the mouse goes, pressed, before it drags the card.
const DRAG_FROM: i32 = 5;

/// A column, a row.
type Place = (usize, usize);

/// The card under the mouse as it is pressed, drawn again to follow it.
#[derive(Clone, Default)]
struct Held {
    html: String,
    width: f64,
    /// Where the mouse holds it, from its corner.
    grip: (f64, f64),
}

impl Held {
    fn of(card: &web_sys::Element, x: i32, y: i32) -> Self {
        let r = card.get_bounding_client_rect();
        Self { html: card.outer_html(), width: r.width(), grip: (x as f64 - r.left(), y as f64 - r.top()) }
    }
}

/// The board of a page, `Copy` for its event handlers.
#[derive(Clone, Copy)]
struct Kanban {
    ctx: AppCtx,
    pane: Pane,
    format: Format,
    /// What the columns are, when chosen here (else as the page says).
    by: RwSignal<Option<Columns>>,
    board: Memo<Board>,
    /// The states added here, shown without any card yet.
    kept: RwSignal<Vec<String>>,
    /// The card chosen.
    at: RwSignal<Place>,
    /// The card the mouse drags, and the place it is over.
    dragged: RwSignal<Option<(Place, Option<Place>)>>,
    root: NodeRef<leptos::html::Div>,
}

/// The place under the mouse: its column, and the row there among its cards.
fn place_at(x: i32, y: i32) -> Option<Place> {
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
    /// `f` given how the page `text` is read as a board.
    fn view<T>(self, text: &str, by: Option<Columns>, f: impl FnOnce(View) -> T) -> T {
        let todo = self.ctx.pref_untracked(|p| p.board_todo());
        f(View::of(text, self.format, Some(&todo), by))
    }

    fn focus(self) {
        after_tick(move || if let Some(el) = self.root.try_get_untracked().flatten() { let _ = el.focus(); });
    }

    /// The page changed by `f`, its card chosen. False when nothing changes.
    fn change(self, f: impl FnOnce(View, &str) -> Option<Moved>) -> bool {
        let text = self.pane.content.get_untracked();
        let done = self.view(&text, self.by.get_untracked(), |v| {
            let m = f(v, &text)?;
            let place = v.board(&m.text).find(m.line);
            Some((m, v.by, place))
        });
        let Some((m, by, place)) = done else { return false };
        // The columns stay what they are, whatever the page now holds
        self.by.set(Some(by));
        self.set_text(m.text, m.line);
        if let Some(place) = place { self.at.set(place); }
        self.focus();
        true
    }

    fn set_text(self, text: String, line: usize) {
        let caret = edit::nth_line_start(&text.chars().collect::<Vec<_>>(), line);
        self.pane.set_page(text, caret);
    }

    fn chosen(self) -> Option<Card> {
        self.board.with_untracked(|b| b.card(b.within(self.at.get_untracked())).cloned())
    }

    fn step(self, across: isize, down: isize) {
        self.at.update(|at| *at = self.board.with_untracked(|b| b.step(*at, across, down)));
        after_tick(move || {
            let Some(root) = self.root.try_get_untracked().flatten() else { return };
            if let Ok(Some(card)) = root.query_selector(".kanban-card.active") { card.scroll_into_view_with_bool(false); }
        });
    }

    /// The card chosen to the next column (`across`), or among those of its own (`down`).
    fn shift(self, across: isize, down: isize) {
        let Some(card) = self.chosen() else { return };
        let target = self.board.with_untracked(|b| {
            let (c, r) = b.find(card.line)?;
            let column = c.checked_add_signed(across).filter(|c| *c < b.columns.len())?;
            let row = r.checked_add_signed(down).filter(|r| down == 0 || *r < b.columns[c].cards.len())?;
            Some((column, (down != 0).then_some(row)))
        });
        if let Some((column, index)) = target { self.move_card(card.line, column, index); }
    }

    fn move_card(self, line: usize, column: usize, index: Option<usize>) {
        if !self.change(|v, text| v.move_card(text, line, column, index, &actions::now())) { self.ctx.notify_t("kanban_not_moved", ""); }
    }

    /// The card dragged let go.
    fn drop(self) {
        let Some((from, over)) = self.dragged.get_untracked() else { return };
        self.dragged.set(None);
        let Some((column, row)) = over else { return };
        // Its place is counted among the others
        let row = if column == from.0 && row > from.1 { row - 1 } else { row };
        if (column, row) == from { return; }
        if let Some(line) = self.board.with_untracked(|b| b.card(from).map(|c| c.line)) { self.move_card(line, column, Some(row)); }
    }

    fn add(self, column: usize) {
        let ctx = self.ctx;
        let Some(name) = self.board.with_untracked(|b| b.columns.get(column).map(|c| c.title.clone())) else { return };
        let label = t("kanban_new_in", ctx.lang.get_untracked()).replace("{}", &name);
        ctx.ask_text(label, String::new(), vec![], move |title| { self.change(|v, text| v.add_card(text, column, &title)); });
    }

    fn add_column(self) {
        let ctx = self.ctx;
        ctx.ask_text(t("kanban_new_column", ctx.lang.get_untracked()).to_string(), String::new(), vec![], move |title| {
            let text = self.pane.content.get_untracked();
            let added = self.view(&text, self.by.get_untracked(), |v| {
                let (new, column) = v.add_column(&text, &title)?;
                let name = v.board(&new).columns.get(column)?.title.clone();
                Some((new, column, name, v.by))
            });
            let Some((new, column, name, by)) = added else { return };
            if new != text {
                self.by.set(Some(by));
                self.set_text(new, 0);
            } else if self.board.with_untracked(|b| b.columns.get(column).is_some_and(|c| c.shown)) {
                return ctx.notify_t("kanban_column_exists", "");
            }
            if by == Columns::States { self.kept.update(|k| k.push(name)); }
            self.at.set((column, 0));
            self.focus();
            after_tick(move || {
                let Some(root) = self.root.try_get_untracked().flatten() else { return };
                if let Ok(Some(el)) = root.query_selector(&format!("[data-column='{column}']")) { el.scroll_into_view_with_bool(false); }
            });
        });
    }

    fn rename(self) {
        let Some(card) = self.chosen() else { return };
        let label = t("kanban_rename", self.ctx.lang.get_untracked()).to_string();
        self.ctx.ask_text(label, card.title, vec![], move |title| { self.change(|v, text| v.rename_card(text, card.line, &title)); });
    }

    /// The checkbox of the line `line`, on the card at `at`, ticked or unticked.
    fn tick(self, at: Place, line: usize) {
        self.at.set(at);
        self.change(|v, text| v.tick(text, line));
    }

    /// The checkbox `n` of the card chosen (its own first, when it has one).
    fn tick_nth(self, n: usize) {
        let Some(card) = self.chosen() else { return };
        let at = self.board.with_untracked(|b| b.within(self.at.get_untracked()));
        if let Some(line) = card.boxes().nth(n) { self.tick(at, line); }
    }

    /// The columns by TODO states, or by headlines; written in the mark of the page, when it has one.
    fn other_columns(self) {
        let by = self.board.with_untracked(|b| b.by.other());
        self.by.set(Some(by));
        self.at.set((0, 0));
        let text = self.pane.content.get_untracked();
        if kanban::mark(&text, self.format).is_some() { self.set_text(kanban::set_mark(&text, self.format, Some(by)), 0); }
        self.focus();
    }

    /// The page marked to open as a board, or no more.
    fn keep(self) {
        let text = self.pane.content.get_untracked();
        let by = self.board.with_untracked(|b| b.by);
        self.by.set(Some(by));
        let marked = kanban::mark(&text, self.format).is_some();
        self.set_text(kanban::set_mark(&text, self.format, (!marked).then_some(by)), 0);
        self.focus();
    }

    fn undo(self, redo: bool) {
        self.pane.undo(redo);
        self.at.update(|at| *at = self.board.with_untracked(|b| b.within(*at)));
    }

    /// The text of the page, at the card chosen.
    fn open_text(self, shown: RwSignal<bool>) {
        let goto = self.chosen().map_or(Goto::Focus, |c| Goto::Line(c.line));
        // Its editor is built first, then finds where to go
        shown.set(false);
        self.ctx.work.goto.set(Some((self.pane.path.get_value(), goto)));
    }

    /// A key on the board; false when it is not one of its own.
    fn key(self, e: &web_sys::KeyboardEvent, shown: RwSignal<bool>) -> bool {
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
            ("c", _) => self.other_columns(),
            ("k", _) => self.keep(),
            ("u", _) => self.undo(false),
            _ => return false,
        }
        true
    }
}

/// The page of `tab` as a board, in the pane `second`.
#[component]
pub(super) fn KanbanPage(tab: Tab, second: bool) -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let lang = move || ctx.lang.get();
    autosave(ctx, tab.clone());
    let pane = Pane::new(ctx, &tab);
    let (format, content, shown) = (Format::of_page(&tab.path), tab.content, tab.kanban);
    let by = RwSignal::new(None::<Columns>);
    let kept = RwSignal::new(vec![]);
    let board = Memo::new(move |_| {
        let todo = ctx.pref(|p| p.board_todo());
        let mut b = content.with(|text| View::of(text, format, Some(&todo), by.get()).board(text));
        kept.with(|names| b.keep(names));
        b
    });
    let k = Kanban { ctx, pane, format, by, board, kept, at: RwSignal::new((0, 0)), dragged: RwSignal::new(None), root: NodeRef::new() };
    let marked = Memo::new(move |_| content.with(|text| kanban::mark(text, format).is_some()));

    // Sent somewhere in the page (a line, a match, an editing action): in its text
    let path = tab.path.clone();
    Effect::new(move |_| {
        let Some((to, goto)) = ctx.work.goto.get() else { return };
        if to != path || ctx.work.focus_second.get_untracked() != second || k.root.get().is_none() { return; }
        match goto {
            Goto::Focus => { ctx.work.goto.set(None); k.focus(); }
            Goto::Twin => { ctx.work.goto.set(None); ctx.work.focus_pane(!second); }
            _ => shown.set(false),
        }
    });

    // Where the mouse was pressed on a card, before it drags it
    let pressed = StoredValue::new(None::<(Place, i32, i32)>);
    let held = StoredValue::new(Held::default());
    let mouse = RwSignal::new((0, 0));
    let dragging = Memo::new(move |_| k.dragged.with(|d| d.is_some()));
    let follower = move || dragging.get().then(|| {
        let Held { html, width, grip } = held.get_value();
        let place = move || { let (x, y) = mouse.get(); format!("translate({}px, {}px) rotate(2deg)", x as f64 - grip.0, y as f64 - grip.1) };
        view! { <div class="kanban-follower" aria-hidden="true" style:width=format!("{width}px") style:transform=place inner_html=html /> }
    });
    let moves = window_event_listener(leptos::ev::mousemove, move |e: web_sys::MouseEvent| {
        let Some((from, x, y)) = pressed.get_value() else { return };
        // Let go out of the window
        if e.buttons() & 1 == 0 { pressed.set_value(None); k.dragged.set(None); return; }
        if k.dragged.get_untracked().is_none() && (e.client_x() - x).abs().max((e.client_y() - y).abs()) < DRAG_FROM { return; }
        mouse.set((e.client_x(), e.client_y()));
        let now = Some((from, place_at(e.client_x(), e.client_y())));
        if k.dragged.get_untracked() != now { k.dragged.set(now); }
    });
    let ups = window_event_listener(leptos::ev::mouseup, move |_| { pressed.set_value(None); k.drop(); });
    on_cleanup(move || { moves.remove(); ups.remove(); });

    let card = move |c: usize, r: usize, card: Card| {
        let label = card.label();
        // Its state, when its column does not say it
        let state = card.keyword.clone().filter(|_| board.with_untracked(|b| b.by) == Columns::Headings)
            .map(|s| view! { <span class=if card.done { "kanban-state done" } else { "kanban-state todo" }>{s}</span> });
        let class = move || format!("kanban-card{}{}{}{}",
            if card.done { " is-done" } else { "" },
            if board.with(|b| b.within(k.at.get())) == (c, r) { " active" } else { "" },
            if k.dragged.get().is_some_and(|(from, _)| from == (c, r)) { " dragged" } else { "" },
            if k.dragged.get().is_some_and(|(_, over)| over == Some((c, r))) { " drop-before" } else { "" });
        let date = |key: &'static str, class: &'static str, d: Option<orgamnesia_core::edit::Stamp>| d.map(|d| view! {
            <span class=class title=move || t(key, lang())>{format!("{} {}", d.date_field(), d.time_field()).trim_end().to_string()}</span>
        });
        let checks = card.checks();
        let tick_box = move |line: usize, tick: Tick, label: String| view! {
            <button class=match tick { Tick::Open => "kanban-tick", Tick::Partly => "kanban-tick partly", Tick::Done => "kanban-tick ticked" }
                role="checkbox" tabindex="-1" aria-label=label aria-checked=match tick { Tick::Open => "false", Tick::Partly => "mixed", Tick::Done => "true" }
                on:mousedown=|e: web_sys::MouseEvent| e.stop_propagation()
                on:dblclick=|e: web_sys::MouseEvent| e.stop_propagation()
                on:click=move |_| k.tick((c, r), line)></button>
        };
        let own = card.tick.map(|tick| tick_box(card.line, tick, label.clone()));
        let tasks = card.tasks.into_iter().map(|t| view! {
            <li class=if t.tick == Tick::Done { "done-task" } else { "" } style:margin-left=format!("{}px", t.depth * 18)>
                {tick_box(t.line, t.tick, t.label.clone())}<span>{t.label}</span>
            </li>
        }).collect_view();
        view! {
            <div class=class role="option" aria-selected=move || (board.with(|b| b.within(k.at.get())) == (c, r)).to_string()
                on:mousedown=move |e: web_sys::MouseEvent| {
                    if e.button() != 0 { return; }
                    // No text selected by the drag; the keyboard comes to the board
                    e.prevent_default();
                    if let Some(el) = e.current_target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) {
                        held.set_value(Held::of(&el, e.client_x(), e.client_y()));
                    }
                    k.at.set((c, r));
                    k.focus();
                    pressed.set_value(Some(((c, r), e.client_x(), e.client_y())));
                }
                on:dblclick=move |_| k.open_text(shown)
            >
                <div class="kanban-title">{own}{state}{label}</div>
                {(checks.1 > 0).then(|| view! { <ul class="kanban-tasks">{tasks}</ul> })}
                <div class="kanban-details">
                    {card.priority.map(|p| view! { <span class="kanban-priority">{format!("#{p}")}</span> })}
                    {date("agenda_scheduled", "kanban-scheduled", card.scheduled)}
                    {date("agenda_deadline", "kanban-deadline", card.deadline)}
                    {(checks.1 > 0).then(|| view! { <span class="kanban-checks">{format!("☑ {}/{}", checks.0, checks.1)}</span> })}
                    {card.tags.iter().map(|tag| view! { <span class="tags">{format!("#{tag}")}</span> }).collect_view()}
                    {card.parent.map(|(_, p)| view! { <span class="kanban-parent">{format!("‹ {p}")}</span> })}
                </div>
                <button class="kanban-rename" tabindex="-1" aria-label=move || t("kanban_rename", lang()) title=move || format!("{} (r)", t("kanban_rename", lang()))
                    on:mousedown=|e: web_sys::MouseEvent| e.stop_propagation()
                    on:dblclick=|e: web_sys::MouseEvent| e.stop_propagation()
                    on:click=move |_| { k.at.set((c, r)); k.rename(); }>"✎"</button>
            </div>
        }
    };
    let columns = move || {
        let b = board.get();
        if b.columns.is_empty() { return view! { <p class="setting-hint">{t("kanban_empty", lang())}</p> }.into_any(); }
        let by = b.by;
        b.columns.into_iter().enumerate().map(|(c, column)| {
            let n = column.cards.len();
            let kind = match (by, column.done) { (Columns::Headings, _) => "", (_, true) => "done", _ => "todo" };
            let title = column.title.clone();
            view! {
                <section class=move || format!("kanban-column{}{}",
                        if column.shown { "" } else { " unused" },
                        if k.dragged.get().is_some_and(|(_, over)| over.is_some_and(|o| o.0 == c)) { " over" } else { "" })
                    data-column=c.to_string() role="listbox" aria-label=title
                    on:mousedown=move |_| { k.at.set((c, k.at.get_untracked().1)); k.focus(); }>
                    <header>
                        <span class=format!("kanban-column-title {kind}")>{column.title}</span>
                        <span class="kanban-count">{n}</span>
                        <button class="kanban-add" aria-label=move || t("kanban_new", lang()) title=move || format!("{} (n)", t("kanban_new", lang()))
                            on:mousedown=|e: web_sys::MouseEvent| e.stop_propagation()
                            on:click=move |_| k.add(c)>"+"</button>
                    </header>
                    {column.cards.into_iter().enumerate().map(|(r, it)| card(c, r, it)).collect_view()}
                    <div class=move || if k.dragged.get().is_some_and(|(_, over)| over == Some((c, n))) { "kanban-end drop-before" } else { "kanban-end" } />
                </section>
            }
        }).collect_view().into_any()
    };

    view! {
        <div node_ref=k.root class="kanban" tabindex="0" role="region" aria-label=move || t("kanban_title", lang())
            on:keydown=move |e: web_sys::KeyboardEvent| if k.key(&e, shown) { e.prevent_default(); e.stop_propagation(); }>
            <div class="kanban-bar">
                <button class="btn-secondary" title="c" on:click=move |_| k.other_columns()>
                    {move || t(if board.with(|b| b.by) == Columns::States { "kanban_by_states" } else { "kanban_by_headings" }, lang())}
                </button>
                <button class="btn-secondary kanban-new-column" title="N" on:click=move |_| k.add_column()>{move || format!("+ {}", t("kanban_new_column", lang()))}</button>
                <label title="k"><input type="checkbox" prop:checked=move || marked.get() on:change=move |_| k.keep() />{move || t("kanban_keep", lang())}</label>
                <span class="setting-hint">{move || t("kanban_keys", lang())}</span>
            </div>
            <div class=move || if k.dragged.get().is_some() { "kanban-columns dragging" } else { "kanban-columns" }>
                {columns}
            </div>
            {follower}
        </div>
    }
}
