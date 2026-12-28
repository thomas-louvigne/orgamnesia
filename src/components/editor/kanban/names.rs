//! The names of people completed as they are typed on a card: in its field
//! "People", and after an `@` in a title. A list under the field, chosen with the
//! arrows and Enter or Tab, or a click.

use leptos::prelude::*;
use orgamnesia_core::people;
use web_sys::HtmlInputElement;

use crate::text_field::{to_chars, to_units};

const MAX_NAMES: usize = 8;

/// The names suggested and the one selected.
type Shown = Option<(Vec<String>, usize)>;

/// The completion of one field, `Copy` for its event handlers.
#[derive(Clone, Copy)]
pub(super) struct Names {
    /// The names known, to suggest.
    known: Memo<Vec<String>>,
    /// The text of the field "People", where a name needs no `@`; `None`: a title.
    field: Option<RwSignal<String>>,
    input: NodeRef<leptos::html::Input>,
    shown: RwSignal<Shown>,
}

impl Names {
    pub(super) fn new(known: Memo<Vec<String>>, field: Option<RwSignal<String>>, input: NodeRef<leptos::html::Input>) -> Self {
        Self { known, field, input, shown: RwSignal::new(None) }
    }

    /// The list closed (`try`: the field may be gone already, when it loses the focus).
    pub(super) fn close(self) { let _ = self.shown.try_set(None); }

    fn typed(el: &HtmlInputElement) -> (Vec<char>, usize) {
        let chars: Vec<char> = el.value().chars().collect();
        let caret = to_chars(&chars, el.selection_start().ok().flatten().unwrap_or(0));
        (chars, caret)
    }

    /// The text changed: the names what is typed at the caret may be.
    pub(super) fn on_input(self) {
        let Some(el) = self.input.get_untracked() else { return };
        let (chars, caret) = Self::typed(&el);
        let found = self.known.with_untracked(|known| people::complete(&chars, caret, known, self.field.is_some(), MAX_NAMES));
        self.shown.set(found.map(|names| (names, 0)));
    }

    fn accept(self, name: &str) {
        let Some(el) = self.input.get_untracked() else { return };
        let (chars, caret) = Self::typed(&el);
        let (text, caret) = people::accepted(&chars, caret, name, self.field.is_some());
        el.set_value(&text);
        let at = to_units(&text.chars().collect::<Vec<_>>(), caret);
        let _ = el.set_selection_range(at, at);
        if let Some(field) = self.field { field.set(text); }
        self.close();
    }

    /// With the list open, the keys choosing in it or closing it; true when the key was one of them.
    pub(super) fn on_keydown(self, e: &web_sys::KeyboardEvent) -> bool {
        let Some((names, at)) = self.shown.get_untracked() else { return false };
        if e.ctrl_key() || e.alt_key() || e.meta_key() || e.shift_key() { return false; }
        let n = names.len();
        match e.key().as_str() {
            "ArrowDown" => self.shown.set(Some((names, (at + 1) % n))),
            "ArrowUp" => self.shown.set(Some((names, (at + n - 1) % n))),
            "Enter" | "Tab" => self.accept(&names[at]),
            "Escape" => self.close(),
            // The caret goes elsewhere
            "ArrowLeft" | "ArrowRight" | "Home" | "End" => { self.close(); return false; }
            _ => return false,
        }
        e.prevent_default();
        e.stop_propagation();
        true
    }

    /// The list, when open: to put after the field, in a `.kanban-names`.
    pub(super) fn popup(self) -> impl IntoView {
        move || self.shown.get().map(|(names, at)| view! {
            <ul class="page-completion" role="listbox">
                {names.into_iter().enumerate().map(|(i, name)| {
                    let label = name.clone();
                    view! {
                        <li role="option" aria-selected=(i == at).to_string()
                            class=if i == at { "page-completion-item selected" } else { "page-completion-item" }
                            // The focus stays in the field, and the card is not dragged
                            on:mousedown=move |e: web_sys::MouseEvent| { e.prevent_default(); e.stop_propagation(); self.accept(&name); }>
                            <span class="page-completion-sigil">"@"</span>{label}
                        </li>
                    }
                }).collect_view()}
            </ul>
        })
    }
}
