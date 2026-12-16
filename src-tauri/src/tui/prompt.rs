//! The line typed at the bottom (a page's name, a tag, a link…): held by an
//! editor of one line, so the editing shortcuts of the profile work there
//! (`ctrl+a`, `ctrl+e`, the mark, the kills and the yank, the words…).

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::*;

/// The editing actions that make sense on one line.
const LINE_ACTIONS: &[&str] = &[
    "beginning_of_line", "end_of_line", "forward_char", "backward_char", "forward_word", "backward_word",
    "beginning_of_buffer", "end_of_buffer", "back_to_indentation", "set_mark", "select_all",
    "kill_line", "kill_word_forward", "kill_word_backward", "kill_region", "copy_region", "yank", "yank_pop",
    "delete_char_forward", "transpose_chars", "transpose_words", "upcase_word", "downcase_word", "capitalize_word",
    "upcase_region", "downcase_region", "delete_horizontal_space", "just_one_space", "undo", "redo",
];

/// An editor of the one line `text`, the cursor at its end.
pub(super) fn field(text: &str) -> Editor {
    let mut e = Editor::new(String::new(), text, false);
    e.cursor = text.chars().count();
    e
}

impl commands::Prompt {
    /// The value typed.
    pub fn input(&self) -> String { self.field.text() }

    /// The value replaced by `text`, the cursor at its end.
    pub fn set_input(&mut self, text: &str) { *self.field = field(text); }
}

/// A key on the line `e`: its editing shortcut (one key, not a chord), moving,
/// deleting, typing. False when it does nothing there.
pub(super) fn line_key(kb: &Keybindings, e: &mut Editor, key: KeyEvent) -> bool {
    let plain = !key.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
    let action = keys::token(&key).and_then(|t| LINE_ACTIONS.iter().copied()
        .find(|id| kb.editor.get(*id).is_some_and(|b| b.contains(&t))));
    match key.code {
        _ if action.is_some() => { e.action(action.unwrap_or_default(), 1, None); }
        KeyCode::Backspace => e.backspace(),
        KeyCode::Delete => e.delete(),
        KeyCode::Left => { e.action("backward_char", 1, None); }
        KeyCode::Right => { e.action("forward_char", 1, None); }
        KeyCode::Home => { e.action("beginning_of_line", 1, None); }
        KeyCode::End => { e.action("end_of_line", 1, None); }
        // What is typed takes the place of the region
        KeyCode::Char(c) if plain || key.modifiers == KeyModifiers::SHIFT => {
            if e.region().is_some_and(|(a, b)| a < b) { e.backspace(); }
            e.insert(&c.to_string());
        }
        _ => return false,
    }
    true
}

impl App {
    /// A key in the line typed at the bottom.
    pub(super) fn prompt_key(&mut self, key: KeyEvent) {
        let cancel = key.code == KeyCode::Esc || keys::bound(&self.kb, &key, "keyboard_quit");
        let Mode::Prompt(p) = &mut self.mode else { return };
        match key.code {
            _ if cancel => { self.mode = Mode::Normal; self.status.clear(); return; }
            KeyCode::Enter => return self.submit(),
            KeyCode::Tab => { if let Some(names) = p.completes() { self.complete_prompt(names) } return; }
            _ => if !line_key(&self.kb, &mut p.field, key) { return; },
        }
        p.choices.clear();
    }
}
