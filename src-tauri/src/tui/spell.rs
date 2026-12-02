//! The spelling in the terminal: the page edited corrected one word after the
//! other (`spell_check`, as `aspell check`), with the window's dictionary
//! (`crate::spell`, the Hunspell ones of the system and the user's words).

use std::collections::HashSet;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::*;
use crate::spell::Speller;

/// The correction going on: the word it is on (its range and text), its
/// suggestions, and the words of the page the dictionary doesn't know.
pub struct Check {
    speller: Speller,
    pub(super) bad: HashSet<String>,
    pub(super) word: (usize, usize, String),
    pub(super) suggestions: Vec<String>,
}

impl App {
    /// `spell_check`: the correction of the page edited, from its first misspelled word.
    pub(super) fn spell_check(&mut self) {
        let Some(e) = &self.editor else { return };
        if !self.prefs.spell { self.status = "the spelling is off (settings › Spelling)".into(); return; }
        let text = e.text();
        let chars: Vec<char> = text.chars().collect();
        let words: HashSet<String> = orgamnesia_core::spell::words(&text).into_iter().map(|(a, b)| chars[a..b].iter().collect()).collect();
        let mut speller = Speller::default();
        match speller.misspelled(&self.prefs, &self.spell_dir(), words.into_iter().collect()) {
            Err(err) => self.status = err.to_string(),
            Ok(bad) if bad.is_empty() => self.status = "no misspelled word in the page".into(),
            Ok(bad) => self.spell_from(Check { speller, bad: bad.into_iter().collect(), word: (0, 0, String::new()), suggestions: vec![] }, 0),
        }
    }

    /// The folder of the user's words (none in the tests: the dictionary's alone).
    fn spell_dir(&self) -> PathBuf {
        self.config_dir.clone().unwrap_or_default()
    }

    /// The correction on the first misspelled word from `from`, selected; over past the last.
    pub(super) fn spell_from(&mut self, mut c: Check, from: usize) {
        let dir = self.spell_dir();
        let Some(e) = &mut self.editor else { self.mode = Mode::Normal; return };
        match orgamnesia_core::spell::next_unknown(&e.text(), from, &c.bad) {
            None => {
                e.mark = None;
                self.mode = Mode::Normal;
                self.status = "spelling checked to the end of the page".into();
            }
            Some((a, b, word)) => {
                (e.mark, e.cursor) = (Some(a), b);
                // A word in a fold shows it
                e.folds.retain(|&(x, y)| !(x < b && a <= y));
                c.suggestions = c.speller.suggest(&self.prefs, &dir, &word).unwrap_or_default();
                c.word = (a, b, word);
                self.mode = Mode::Spell(Box::new(c));
            }
        }
    }

    /// A key during the correction: 1 to 8 a suggestion, `i`/Space skip, `a` add
    /// to the dictionary; another stops.
    pub(super) fn spell_key(&mut self, key: KeyEvent) {
        let Mode::Spell(mut c) = self.normal() else { return };
        let plain = !key.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
        let (a, b, word) = c.word.clone();
        match key.code {
            KeyCode::Char(d @ '1'..='8') if plain => match c.suggestions.get(d as usize - '1' as usize).cloned() {
                Some(with) => {
                    if let Some(e) = &mut self.editor { e.put(a, b, &with); }
                    self.spell_from(*c, a + with.chars().count());
                }
                None => self.mode = Mode::Spell(c),
            },
            KeyCode::Char('i' | ' ') if plain => self.spell_from(*c, b),
            KeyCode::Char('a') if plain && self.config_dir.is_some() => {
                match c.speller.add(&self.prefs, &self.spell_dir(), &word) {
                    Ok(()) => { c.bad.remove(&word); self.spell_from(*c, b); }
                    Err(err) => { self.status = err.to_string(); self.mode = Mode::Spell(c); }
                }
            }
            _ => if let Some(e) = &mut self.editor { e.mark = None; },
        }
    }

    /// The line at the bottom during the correction.
    pub(super) fn spell_line(&self) -> Option<String> {
        let Mode::Spell(c) = &self.mode else { return None };
        let list = if c.suggestions.is_empty() { "no suggestion".to_string() } else {
            c.suggestions.iter().enumerate().map(|(i, s)| format!("{} {s}", i + 1)).collect::<Vec<_>>().join("  ")
        };
        Some(format!("“{}”: {list}   (i/Space: skip, a: add, other key: stop)", c.word.2))
    }
}

#[cfg(test)]
pub(super) fn check_for_test(bad: &[&str], suggestions: &[&str]) -> Check {
    Check { speller: Speller::default(), bad: bad.iter().map(|s| s.to_string()).collect(), word: (0, 0, String::new()), suggestions: suggestions.iter().map(|s| s.to_string()).collect() }
}
