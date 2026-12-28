//! A page shown as a kanban board in the place of its text (see
//! `orgamnesia_core::kanban`): the cards moved with the mouse or Shift+arrows,
//! added, renamed and their sub-tasks edited in place. Each change is one of the
//! page's text, undone as the others.

use leptos::prelude::*;
use orgamnesia_core::kanban::{self, Card, Tick, View};
use orgamnesia_core::Format;
use wasm_bindgen::JsCast;

use super::pane::{autosave, Pane};
use crate::{components::who::{PersonChip, WhoFilter}, i18n::t, state::{AppCtx, Goto, Tab}};

mod board;
mod names;
use board::{place_at, Editing, Held, Kanban, Place, DRAG_FROM};
use names::Names;

/// The page of `tab` as a board, in the pane `second`.
#[component]
pub(super) fn KanbanPage(tab: Tab, second: bool) -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let lang = move || ctx.lang.get();
    autosave(ctx, tab.clone());
    let pane = Pane::new(ctx, &tab);
    let (format, content, shown) = (Format::of_page(&tab.path), tab.content, tab.kanban);
    let who = RwSignal::new(None::<Option<String>>);
    let whole = Memo::new(move |_| {
        let (todo, by_property) = ctx.pref(|p| (p.board_todo(), p.assignee_property));
        content.with(|text| View::of(format, Some(&todo)).by_property(by_property).board(text))
    });
    let board = Memo::new(move |_| {
        let mut b = whole.get();
        if let Some(w) = who.get() { b.only(w.as_deref()); }
        b
    });
    // The names to suggest: those of the board, and of the project
    let people = Memo::new(move |_| {
        let mut all = whole.with(|b| b.people());
        ctx.project.people.with(|k| all.extend(k.iter().cloned()));
        crate::components::who::names([&all])
    });
    let k = Kanban { ctx, pane, format, board, at: RwSignal::new((0, 0)), dragged: RwSignal::new(None), root: NodeRef::new(),
        editing: RwSignal::new(None), busy: StoredValue::new(false), who };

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

    // The right-click menu: where, its column, and whether on a card (the one chosen)
    let menu = RwSignal::new(None::<(i32, i32, usize, bool)>);
    let menu_view = move || menu.get().map(|(x, y, c, on_card)| {
        let item = move |key: &'static str, letter: &'static str, f: Box<dyn Fn()>| view! {
            <button class="ctx-menu-item" role="menuitem" on:click=move |_| { menu.set(None); f(); }>
                {move || t(key, lang())}<span class="ctx-menu-key">{letter}</span>
            </button>
        };
        view! {
            <div class="ctx-overlay" on:click=move |_| menu.set(None)
                on:contextmenu=move |e: web_sys::MouseEvent| { e.prevent_default(); e.stop_propagation(); menu.set(None); } />
            <div class="ctx-menu" role="menu" style=format!("left:{x}px;top:{y}px")>
                {item("kanban_new", "n", Box::new(move || k.add(c)))}
                {on_card.then(|| view! {
                    {item("kanban_subtask", "s", Box::new(move || k.add_task()))}
                    {item("kanban_due", "d", Box::new(move || k.due()))}
                    {item("kanban_rename", "r", Box::new(move || k.rename()))}
                })}
            </div>
        }
    });
    // A field in the place of what it changes: Enter writes it, Escape leaves it as it was
    let field = move |what: Editing, value: String, hint: &'static str| {
        let input = |e: &web_sys::Event| e.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok());
        // The people of a new card, after an `@`
        let node = NodeRef::<leptos::html::Input>::new();
        let names = Names::new(people, None, node);
        view! {
            <div class="kanban-names">
            <input node_ref=node class="kanban-input" type="text" prop:value=value placeholder=move || t(hint, lang())
                on:mousedown=|e: web_sys::MouseEvent| e.stop_propagation()
                on:dblclick=|e: web_sys::MouseEvent| e.stop_propagation()
                on:input=move |_| if matches!(what, Editing::NewCard(_)) { names.on_input() }
                on:keydown=move |e: web_sys::KeyboardEvent| {
                    e.stop_propagation();
                    if names.on_keydown(&e) { return; }
                    let Some(el) = input(&e) else { return };
                    match e.key().as_str() {
                        "Enter" => { e.prevent_default(); let typed = el.value(); el.set_value(""); k.commit(what, typed, true); }
                        "Escape" => { e.prevent_default(); k.editing.set(None); k.focus(); }
                        _ => {}
                    }
                }
                on:blur=move |e: web_sys::FocusEvent| {
                    // Gone with the board drawn again, or after Enter: nothing more to write
                    let Some(el) = input(&e) else { return };
                    if k.busy.get_value() || !el.is_connected() || k.editing.get_untracked() != Some(what) { return; }
                    let typed = el.value();
                    el.set_value("");
                    k.commit(what, typed, false);
                } />
            {names.popup()}
            </div>
        }
    };
    // A card edited on the board: its title, its description, its end date, its people, saved at once
    let card_edit = move |line: usize, card: &Card| {
        let (title, description) = (card.title.clone(), card.description.clone());
        let due = card.deadline.as_ref().map(|d| d.date_field()).unwrap_or_default();
        let (title_field, text_field, due_field) = (NodeRef::<leptos::html::Input>::new(), NodeRef::<leptos::html::Textarea>::new(), NodeRef::<leptos::html::Input>::new());
        let named = RwSignal::new(card.people.iter().map(|p| orgamnesia_core::people::in_field(p)).collect::<Vec<_>>().join(" "));
        let people_field = NodeRef::<leptos::html::Input>::new();
        let (in_title, in_people) = (Names::new(people, None, title_field), Names::new(people, Some(named), people_field));
        let save = move || {
            let (Some(a), Some(b), Some(d)) = (title_field.get_untracked(), text_field.get_untracked(), due_field.get_untracked()) else { return };
            k.save_card(line, a.value(), b.value(), d.value(), named.get_untracked());
        };
        // A name suggested, added to those typed
        let suggested = move || {
            let typed = orgamnesia_core::people::typed(&named.get());
            people.get().into_iter().filter(|p| !typed.contains(p)).map(|p| view! {
                <button class="kanban-person" tabindex="-1" on:click=move |_| named.update(|n| { if !n.trim().is_empty() { n.push(' '); } n.push_str(&orgamnesia_core::people::in_field(&p)); })>{format!("+ @{p}")}</button>
            }).collect_view()
        };
        let cancel = move || { k.editing.set(None); k.focus(); };
        view! {
            <div class="kanban-card-edit" on:mousedown=|e: web_sys::MouseEvent| e.stop_propagation() on:dblclick=|e: web_sys::MouseEvent| e.stop_propagation()
                on:keydown=move |e: web_sys::KeyboardEvent| {
                    e.stop_propagation();
                    let in_text = e.target().and_then(|t| t.dyn_into::<web_sys::HtmlTextAreaElement>().ok()).is_some();
                    match e.key().as_str() {
                        "Escape" => { e.prevent_default(); cancel(); }
                        // A new line in the description; Ctrl+Enter saves there too
                        "Enter" if !in_text || e.ctrl_key() || e.meta_key() => { e.prevent_default(); save(); }
                        _ => {}
                    }
                }>
                <div class="kanban-names">
                    <input node_ref=title_field class="kanban-input" type="text" prop:value=title aria-label=move || t("kanban_card_title", lang()) placeholder=move || t("kanban_card_title", lang())
                        on:input=move |_| in_title.on_input() on:keydown=move |e| { in_title.on_keydown(&e); } on:blur=move |_| in_title.close() />
                    {in_title.popup()}
                </div>
                <textarea node_ref=text_field class="kanban-input kanban-description" rows="4" prop:value=description
                    aria-label=move || t("kanban_description", lang()) placeholder=move || t("kanban_description", lang())></textarea>
                <div class="kanban-due-row">
                    <input node_ref=due_field class="kanban-input kanban-due" type="text" prop:value=due.clone() aria-label=move || t("kanban_due", lang()) placeholder=move || t("kanban_due", lang()) />
                    <input class="kanban-date" type="date" prop:value=due aria-label=move || t("kanban_due", lang())
                        on:change=move |e| {
                            // A day clicked: in the field, the card still edited (saved with Save)
                            let picked = event_target_value(&e);
                            if picked.is_empty() { return; }
                            if let Some(d) = due_field.get_untracked() { d.set_value(&picked); let _ = d.focus(); }
                        } />
                </div>
                <div class="kanban-names">
                    <input node_ref=people_field class="kanban-input kanban-people" type="text" prop:value=move || named.get()
                        aria-label=move || t("kanban_people", lang()) placeholder=move || t("kanban_people", lang())
                        on:input=move |e| { named.set(event_target_value(&e)); in_people.on_input(); }
                        on:keydown=move |e| { in_people.on_keydown(&e); } on:blur=move |_| in_people.close() />
                    {in_people.popup()}
                </div>
                <div class="kanban-suggested">{suggested}</div>
                <div class="kanban-edit-buttons">
                    <button class="btn-secondary" on:click=move |_| cancel()>{move || t("cancel", lang())}</button>
                    <button class="btn-primary" on:click=move |_| save()>{move || t("save", lang())}</button>
                </div>
            </div>
        }
    };
    let card = move |c: usize, r: usize, card: Card| {
        let line = card.line;
        let whole = card.clone();
        let class = move || format!("kanban-card{}{}{}{}{}",
            if k.editing.get() == Some(Editing::Card(line)) { " editing" } else { "" },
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
        let rich = move |text: &str| kanban::styled(text, format, ctx.pref_untracked(|p| p.tags())).into_iter()
            .map(|(s, classes)| view! { <span class=classes.join(" ")>{s}</span> }).collect_view();
        let title = rich(&card.title);
        // Its own box (Markdown): done once ticked
        let own_tick = card.tick.map(|tick| tick_box(line, tick, card.label()));
        let summary = (!card.summary.is_empty()).then(|| view! { <p class="kanban-summary">{rich(&card.summary)}</p> });
        let tasks = card.tasks.into_iter().map(|t| view! {
            <li class=if t.tick == Tick::Done { "done-task" } else { "" } style:margin-left=format!("{}px", t.depth * 18)>
                {tick_box(t.line, t.tick, t.label.clone())}
                {let (at, text) = (t.line, t.text.clone()); move || if k.editing.get() == Some(Editing::Task(at)) { field(Editing::Task(at), text.clone(), "kanban_subtask").into_any() } else {
                    view! { <span on:dblclick=move |e: web_sys::MouseEvent| { e.stop_propagation(); k.at.set((c, r)); k.edit(Editing::Task(at)); }>{rich(&text)}</span> }.into_any()
                }}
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
                on:dblclick=move |_| { k.at.set((c, r)); k.edit(Editing::Card(line)); }
                on:contextmenu=move |e: web_sys::MouseEvent| {
                    e.prevent_default();
                    e.stop_propagation();
                    k.at.set((c, r));
                    menu.set(Some((e.client_x(), e.client_y(), c, true)));
                }
            >
                <div class="kanban-title">{own_tick}
                    // A keyword of its own, not its column's
                    {card.keyword.map(|s| view! { <span class=if card.done { "kanban-state done" } else { "kanban-state todo" }>{s}</span> })}
                    {title}
                    {(checks.1 > 0).then(|| view! { <span class="kanban-checks">{format!("☑ {}/{}", checks.0, checks.1)}</span> })}
                </div>
                {summary}
                {(checks.1 > 0).then(|| view! { <ul class="kanban-tasks">{tasks}</ul> })}
                {move || (k.editing.get() == Some(Editing::NewTask(line))).then(|| view! { <div class="kanban-new-task">{field(Editing::NewTask(line), String::new(), "kanban_subtask")}</div> })}
                <div class="kanban-details">
                    {card.priority.map(|p| view! { <span class="kanban-priority">{format!("#{p}")}</span> })}
                    {date("agenda_scheduled", "kanban-scheduled", card.scheduled)}
                    {date("agenda_deadline", "kanban-deadline", card.deadline)}
                    {card.tags.iter().map(|tag| view! { <span class="tags">{format!("#{tag}")}</span> }).collect_view()}
                    // A name: only that person's cards
                    {card.people.iter().map(|p| view! { <PersonChip name=p.clone() who /> }).collect_view()}
                </div>
                <button class="kanban-rename" tabindex="-1" aria-label=move || t("kanban_rename", lang()) title=move || format!("{} (r)", t("kanban_rename", lang()))
                    on:mousedown=|e: web_sys::MouseEvent| e.stop_propagation()
                    on:dblclick=|e: web_sys::MouseEvent| e.stop_propagation()
                    on:click=move |_| { k.at.set((c, r)); k.rename(); }>"✎"</button>
                {move || (k.editing.get() == Some(Editing::Card(line))).then(|| card_edit(line, &whole))}
            </div>
        }
    };
    let columns = move || {
        let b = board.get();
        if b.columns.is_empty() { return view! { <p class="setting-hint">{t("kanban_empty", lang())}</p> }.into_any(); }
        b.columns.into_iter().enumerate().map(|(c, column)| {
            let n = column.cards.len();
            let label = [column.state.clone().unwrap_or_default(), column.title.clone()].join(" ").trim().to_string();
            view! {
                <section class=move || format!("kanban-column{}",
                        if k.dragged.get().is_some_and(|(_, over)| over.is_some_and(|o| o.0 == c)) { " over" } else { "" })
                    data-column=c.to_string() role="listbox" aria-label=label
                    on:mousedown=move |_| { k.at.set((c, k.at.get_untracked().1)); k.focus(); }
                    on:contextmenu=move |e: web_sys::MouseEvent| { e.prevent_default(); menu.set(Some((e.client_x(), e.client_y(), c, false))); }>
                    <header>
                        {column.state.map(|s| view! { <span class=if column.done { "kanban-state done" } else { "kanban-state todo" }>{s}</span> })}
                        <span class="kanban-column-title">{column.title}</span>
                        <span class="kanban-count">{n}</span>
                        <button class="kanban-add" aria-label=move || t("kanban_new", lang()) title=move || format!("{} (n)", t("kanban_new", lang()))
                            on:mousedown=|e: web_sys::MouseEvent| e.stop_propagation()
                            on:click=move |_| k.add(c)>"+"</button>
                    </header>
                    {column.cards.into_iter().enumerate().map(|(r, it)| card(c, r, it)).collect_view()}
                    {move || (k.editing.get() == Some(Editing::NewCard(c))).then(|| view! { <div class="kanban-card kanban-new-card">{field(Editing::NewCard(c), String::new(), "kanban_new")}</div> })}
                    <div class=move || if k.dragged.get().is_some_and(|(_, over)| over == Some((c, n))) { "kanban-end drop-before" } else { "kanban-end" } />
                </section>
            }
        }).collect_view().into_any()
    };

    view! {
        <div node_ref=k.root class="kanban" tabindex="0" role="region" aria-label=move || t("kanban_title", lang())
            on:keydown=move |e: web_sys::KeyboardEvent| if k.key(&e, shown) { e.prevent_default(); e.stop_propagation(); }>
            <div class="kanban-bar">
                <span class="graph-beta">{move || t("graph_beta", lang())}</span>
                <WhoFilter who people=Signal::derive(move || people.get()) />
                <span class="setting-hint">{move || t("kanban_keys", lang())}</span>
            </div>
            <div class=move || if k.dragged.get().is_some() { "kanban-columns dragging" } else { "kanban-columns" }>
                {columns}
                // After the last column, where the next one goes
                <button class="kanban-new-column" title="N" on:click=move |_| k.add_column()>{move || format!("+ {}", t("kanban_new_column", lang()))}</button>
            </div>
            {follower}
            {menu_view}
        </div>
    }
}
