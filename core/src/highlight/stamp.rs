//! A timestamp drawn: `<2026-11-24 Tue 14:05 +1w>`.

use super::{merge, span, span_text, text, Node};

/// A timestamp in pieces: its date, day name and time each in their class, the
/// brackets as markup, the rest (repeater, warning) dimmed.
pub(super) fn stamp(chars: &[char]) -> Node {
    let inner: String = chars[1..chars.len() - 1].iter().collect();
    let mut children = vec![span_text("mk", chars[0].to_string())];
    let mut word = String::new();
    let mut first = true;
    let mut push = |w: &mut String, children: &mut Vec<Node>| {
        if w.is_empty() { return; }
        let class = if std::mem::take(&mut first) { "ts-date" }
            else if w.starts_with(|c: char| c.is_ascii_digit()) && w.contains(':') { "ts-time" }
            else if w.chars().all(|c| c.is_alphabetic() || c == '.') { "ts-day" }
            else { "ts-rest" };
        children.push(span_text(class, std::mem::take(w)));
    };
    for c in inner.chars() {
        if c.is_whitespace() { push(&mut word, &mut children); children.push(text(c.to_string())); } else { word.push(c); }
    }
    push(&mut word, &mut children);
    children.push(span_text("mk", chars[chars.len() - 1].to_string()));
    span(if chars[0] == '<' { "ts" } else { "ts ts-off" }, merge(children))
}
