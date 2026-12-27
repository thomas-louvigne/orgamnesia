//! Org-mode TODO keywords on headlines (`* TODO Titre`): the keywords in effect
//! and stepping a headline from one state to the next, as Emacs' `S-<right>` /
//! `S-<left>` do.
//!
//! Keywords are written as in Emacs: `TODO DOING | DONE`, the ones after the `|`
//! being the done states. Without `|`, the last keyword is the only done one.

/// One sequence of keywords: `TODO DOING | DONE`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sequence {
    pub todo: Vec<String>,
    pub done: Vec<String>,
}

impl Sequence {
    /// `TODO DOING | DONE`. Emacs' fast-access keys and logging marks (`TODO(t)`,
    /// `DONE(d!)`) are dropped. `None` when there is no keyword.
    pub fn parse(s: &str) -> Option<Self> {
        let words = |part: &str| -> Vec<String> {
            part.split_whitespace()
                .map(|w| w.split('(').next().unwrap_or(w).to_string())
                .filter(|w| !w.is_empty())
                .collect()
        };
        let (mut todo, mut done) = match s.split_once('|') {
            Some((a, b)) => (words(a), words(b)),
            None => (words(s), vec![]),
        };
        if done.is_empty() && todo.len() > 1 {
            done.push(todo.pop()?);
        }
        (!todo.is_empty() || !done.is_empty()).then_some(Self { todo, done })
    }

    fn states(&self) -> impl Iterator<Item = &String> {
        self.todo.iter().chain(&self.done)
    }
}

/// The keywords written in `line` when it is a `#+TODO:` one.
fn page_sequence(line: &str) -> Option<&str> {
    let l = line.trim_start();
    ["#+todo:", "#+seq_todo:", "#+typ_todo:"].iter().find_map(|k| {
        l.get(..k.len()).filter(|p| p.eq_ignore_ascii_case(k)).map(|_| &l[k.len()..])
    })
}

/// The `#+TODO:` line `line` with the state `name` more: the last of those in
/// progress, or the done one of a sequence of a single state. The rest is kept as
/// written (`TODO(t)`). `None` when `line` is not one, or has no keyword.
pub fn with_state(line: &str, name: &str) -> Option<String> {
    let value = page_sequence(line)?;
    Sequence::parse(value)?;
    let key = &line[..line.len() - value.len()];
    let (todo, done) = value.split_once('|').unwrap_or((value, ""));
    let mut todo: Vec<&str> = todo.split_whitespace().collect();
    let mut done: Vec<&str> = done.split_whitespace().collect();
    // Without done states, the last one is
    if done.is_empty() { done.push(if todo.len() > 1 { todo.pop()? } else { name }); }
    if done != [name] { todo.push(name); }
    Some(format!("{key} {} | {}", todo.join(" "), done.join(" ")))
}

/// The keywords in effect: those of the settings, or those of the page's
/// `#+TODO:` lines (one sequence each).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TodoKeywords {
    pub sequences: Vec<Sequence>,
}

/// The keyword of a headline: its char range in the line, and whether it is a done state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Keyword {
    pub start: usize,
    pub end: usize,
    pub done: bool,
}

impl TodoKeywords {
    /// The keywords as written in the settings: one sequence.
    pub fn parse(s: &str) -> Self {
        Self { sequences: Sequence::parse(s).into_iter().collect() }
    }

    /// The keywords of the page `text`: its `#+TODO:` lines (also `#+SEQ_TODO:` and
    /// `#+TYP_TODO:`, as in Emacs), else `default`.
    pub fn for_page(text: &str, default: &TodoKeywords) -> Self {
        let sequences: Vec<Sequence> = text.lines()
            .filter_map(page_sequence)
            .filter_map(Sequence::parse)
            .collect();
        if sequences.is_empty() { default.clone() } else { Self { sequences } }
    }

    /// Whether `word` is a keyword, and a done one.
    fn kind(&self, word: &str) -> Option<bool> {
        self.sequences.iter().find_map(|s| {
            if s.todo.iter().any(|k| k == word) { Some(false) }
            else if s.done.iter().any(|k| k == word) { Some(true) }
            else { None }
        })
    }

    /// The keyword of the headline `line` of a page of `format` (`** TODO Titre`,
    /// `## TODO Titre` in Markdown), if it has one.
    pub fn keyword(&self, line: &[char], format: crate::Format) -> Option<Keyword> {
        let start = title_start(line, format)?;
        let end = line[start..].iter().position(|&c| c == ' ').map_or(line.len(), |p| start + p);
        let word: String = line[start..end].iter().collect();
        self.kind(&word).map(|done| Keyword { start, end, done })
    }

    /// The state after `current` (`None`: no keyword). The cycle goes through
    /// no keyword between the last state and the first, as in Emacs, and stays
    /// in the sequence of `current`.
    pub fn step(&self, current: Option<&str>, forward: bool) -> Option<String> {
        let seq = current
            .and_then(|c| self.sequences.iter().find(|s| s.states().any(|k| k == c)))
            .or_else(|| self.sequences.first())?;
        let states: Vec<&String> = seq.states().collect();
        let at = current.and_then(|c| states.iter().position(|k| *k == c));
        let next = match (at, forward) {
            (None, true) => Some(0),
            (None, false) => Some(states.len() - 1),
            (Some(i), true) => (i + 1 < states.len()).then_some(i + 1),
            (Some(i), false) => i.checked_sub(1),
        };
        next.map(|i| states[i].clone())
    }

    /// The edit that moves the headline `line` of a page of `format` to its next
    /// (or previous) state: the range of the line to replace and its new text.
    /// In Markdown, a checkbox (`- [ ] tâche`) is ticked or unticked instead.
    /// `None` when the line is neither, or there is no keyword at all.
    pub fn cycle(&self, line: &[char], forward: bool, format: crate::Format) -> Option<(usize, usize, String)> {
        if format == crate::Format::Markdown && let Some((at, done)) = checkbox(line) {
            return Some((at, at + 1, if done { " " } else { "x" }.to_string()));
        }
        let start = title_start(line, format)?;
        let kw = self.keyword(line, format);
        let current: Option<String> = kw.map(|k| line[k.start..k.end].iter().collect());
        let next = self.step(current.as_deref(), forward);
        Some(match (kw, next) {
            (Some(k), Some(n)) => (k.start, k.end, n),
            // The keyword goes, with the space after it
            (Some(k), None) => (k.start, (k.end + 1).min(line.len()), String::new()),
            (None, Some(n)) if start >= line.len() => {
                // `*` alone gets its space; `* ` keeps it (`#` too)
                let space = if line.get(start - 1) == Some(&' ') { "" } else { " " };
                (start, start, format!("{space}{n}"))
            }
            (None, Some(n)) => (start, start, format!("{n} ")),
            (None, None) => return None,
        })
    }
}

/// A headline carrying a TODO keyword, found by `headlines`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TodoHeadline {
    /// Line of the headline in the page (0-based).
    pub line: usize,
    pub level: usize,
    pub keyword: String,
    pub done: bool,
    /// The title after the keyword, without its `:tags:`.
    pub title: String,
}

/// The checkbox of the list item `line` (`- [ ] tâche`, `1. [x] fait`): the
/// position of the char in its box, and whether it is ticked (`x`, `X`).
pub fn checkbox(line: &[char]) -> Option<(usize, bool)> {
    let mut i = line.iter().take_while(|c| c.is_whitespace()).count();
    match line.get(i) {
        Some('-' | '+' | '*') => i += 1,
        Some(c) if c.is_ascii_digit() => {
            i += line[i..].iter().take_while(|c| c.is_ascii_digit()).count();
            if !matches!(line.get(i), Some('.' | ')')) { return None; }
            i += 1;
        }
        _ => return None,
    }
    if line.get(i) != Some(&' ') { return None; }
    i += line[i..].iter().take_while(|&&c| c == ' ').count();
    match (line.get(i), line.get(i + 1), line.get(i + 2)) {
        (Some('['), Some(c @ (' ' | 'x' | 'X')), Some(']')) if matches!(line.get(i + 3), Some(' ') | None) => Some((i + 1, *c != ' ')),
        _ => None,
    }
}

/// The headlines of the page `text`, of `format`, that carry one of its keywords
/// (its `#+TODO:` lines, else `default`); in Markdown, also its checkboxes
/// (`- [ ] tâche`, keyword `[ ]`, and `- [x] fait`, keyword `[x]`), level 0.
pub fn headlines(text: &str, default: &TodoKeywords, format: crate::Format) -> Vec<TodoHeadline> {
    let keywords = TodoKeywords::for_page(text, default);
    let code = format.code_lines(text);
    text.lines().enumerate().filter(|(line, _)| !code.contains(line)).filter_map(|(line, l)| {
        let chars: Vec<char> = l.chars().collect();
        if format == crate::Format::Markdown && let Some((at, done)) = checkbox(&chars) {
            return Some(TodoHeadline {
                line,
                level: 0,
                keyword: if done { "[x]" } else { "[ ]" }.to_string(),
                done,
                title: chars[(at + 2).min(chars.len())..].iter().collect::<String>().trim().to_string(),
            });
        }
        let k = keywords.keyword(&chars, format)?;
        let mut title: String = chars[k.end..].iter().collect::<String>().trim().to_string();
        // `Titre :a:b:`: the tags go
        if let Some((before, last)) = title.rsplit_once(' ').or(Some(("", title.as_str())))
            && last.len() > 1 && last.starts_with(':') && last.ends_with(':') && !last.contains(char::is_whitespace)
        {
            title = before.trim_end().to_string();
        }
        Some(TodoHeadline {
            line,
            level: format.heading_level(&chars).unwrap_or(0),
            keyword: chars[k.start..k.end].iter().collect(),
            done: k.done,
            title,
        })
    }).collect()
}

/// Where the title of the headline `line` starts (after its marks and the space),
/// or the end of the line for a headline with no title.
fn title_start(line: &[char], format: crate::Format) -> Option<usize> {
    let marks = format.heading_level(line)?;
    Some(if line.get(marks) == Some(&' ') { marks + 1 } else { marks })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(s: &str) -> Vec<char> { s.chars().collect() }

    fn kw() -> TodoKeywords { TodoKeywords::parse("TODO DOING HANGUP | DONE") }

    /// The line after one step.
    fn step(line: &str, forward: bool) -> Option<String> {
        let chars = c(line);
        let (a, b, with) = kw().cycle(&chars, forward, crate::Format::Org)?;
        Some(chars[..a].iter().collect::<String>() + &with + &chars[b..].iter().collect::<String>())
    }

    #[test]
    fn markdown_todos() {
        let md = crate::Format::Markdown;
        let text = "## TODO Écrire :x:\n- [ ] acheter du pain\n  2. [X] fini\n- [lien](a.md)\n* TODO pas un titre";
        let found: Vec<(usize, usize, String, bool, String)> = headlines(text, &kw(), md).into_iter()
            .map(|h| (h.line, h.level, h.keyword, h.done, h.title)).collect();
        assert_eq!(found, vec![
            (0, 2, "TODO".into(), false, "Écrire".into()),
            (1, 0, "[ ]".into(), false, "acheter du pain".into()),
            (2, 0, "[x]".into(), true, "fini".into()),
        ]);
        let line = c("# Titre");
        assert_eq!(kw().cycle(&line, true, md), Some((2, 2, "TODO ".into())));
        // A checkbox is ticked and unticked, only in Markdown
        assert_eq!(kw().cycle(&c("- [ ] pain"), true, md), Some((3, 4, "x".into())));
        assert_eq!(kw().cycle(&c("1. [x] fait"), false, md), Some((4, 5, " ".into())));
        assert_eq!(kw().cycle(&c("- [ ] pain"), true, crate::Format::Org), None);
        assert_eq!(checkbox(&c("-[ ] x")), None);
    }

    #[test]
    fn parses_like_emacs() {
        let s = Sequence::parse("TODO(t) DOING | DONE(d!) CANCELED").unwrap();
        assert_eq!(s.todo, vec!["TODO", "DOING"]);
        assert_eq!(s.done, vec!["DONE", "CANCELED"]);
        // Without `|`, the last keyword is the done one
        let s = Sequence::parse("A B C").unwrap();
        assert_eq!((s.todo.len(), s.done), (2, vec!["C".to_string()]));
        assert_eq!(Sequence::parse("  | "), None);
        assert!(TodoKeywords::parse("").sequences.is_empty());
    }

    #[test]
    fn cycles_through_no_keyword() {
        assert_eq!(step("** Titre", true).as_deref(), Some("** TODO Titre"));
        assert_eq!(step("** TODO Titre", true).as_deref(), Some("** DOING Titre"));
        assert_eq!(step("** HANGUP Titre", true).as_deref(), Some("** DONE Titre"));
        assert_eq!(step("** DONE Titre", true).as_deref(), Some("** Titre"));
        assert_eq!(step("** Titre", false).as_deref(), Some("** DONE Titre"));
        assert_eq!(step("** TODO Titre", false).as_deref(), Some("** Titre"));
        assert_eq!(step("* DONE", true).as_deref(), Some("* "));
        assert_eq!(step("* ", true).as_deref(), Some("* TODO"));
        assert_eq!(step("*", true).as_deref(), Some("* TODO"));
        // Not a headline; a word that is not a keyword is the title
        assert_eq!(step("texte", true), None);
        assert_eq!(step("*gras*", true), None);
        assert_eq!(step("* TODOS", true).as_deref(), Some("* TODO TODOS"));
        assert_eq!(TodoKeywords::default().cycle(&c("* A"), true, crate::Format::Org), None);
    }

    #[test]
    fn finds_the_keyword() {
        assert_eq!(kw().keyword(&c("** DONE fini"), crate::Format::Org), Some(Keyword { start: 3, end: 7, done: true }));
        assert_eq!(kw().keyword(&c("* TODO"), crate::Format::Org), Some(Keyword { start: 2, end: 6, done: false }));
        assert_eq!(kw().keyword(&c("* todo"), crate::Format::Org), None);
        assert_eq!(kw().keyword(&c("TODO"), crate::Format::Org), None);
    }

    #[test]
    fn lists_the_headlines_with_a_keyword() {
        let page = "* Projet\n** TODO Écrire :urgent:\ntexte TODO\n*** DONE Relire\n* HANGUP\n";
        let found = headlines(page, &kw(), crate::Format::Org);
        assert_eq!(found, vec![
            TodoHeadline { line: 1, level: 2, keyword: "TODO".into(), done: false, title: "Écrire".into() },
            TodoHeadline { line: 3, level: 3, keyword: "DONE".into(), done: true, title: "Relire".into() },
            TodoHeadline { line: 4, level: 1, keyword: "HANGUP".into(), done: false, title: String::new() },
        ]);
    }

    #[test]
    fn page_keywords_win() {
        let page = "#+title: x\n#+TODO: A B | C\n#+seq_todo: X | Y\n* A t\n";
        let k = TodoKeywords::for_page(page, &kw());
        assert_eq!(k.sequences.len(), 2);
        // Each keyword stays in its sequence; no keyword starts the first one
        assert_eq!(k.step(Some("C"), true), None);
        assert_eq!(k.step(Some("X"), true).as_deref(), Some("Y"));
        assert_eq!(k.step(None, true).as_deref(), Some("A"));
        assert_eq!(TodoKeywords::for_page("* TODO a", &kw()), kw());
    }
}
