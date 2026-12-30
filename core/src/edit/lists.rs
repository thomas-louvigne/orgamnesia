//! The lines of a selection made a list or headlines, or plain again: buttons of the
//! formatting bar.

use crate::{motion, org::line_bounds, Format};

/// What a line can be made: an item of a list (`- `, `1. `, `- [ ] `) or a headline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineKind { Bullets, Numbers, Checkboxes, Headline }

/// The kind of `line`, and where its text begins; `None` for plain text.
fn kind_of(line: &[char], format: Format) -> Option<(LineKind, usize)> {
    if let Some(level) = format.heading_level(line) { return Some((LineKind::Headline, (level + 1).min(line.len()))); }
    let text = motion::item_contents(line, 0)?;
    let bullet = &line[motion::indent_of(line, 0)..text];
    let kind = match bullet.first() {
        _ if bullet.contains(&'[') => LineKind::Checkboxes,
        Some(c) if c.is_ascii_digit() => LineKind::Numbers,
        _ => LineKind::Bullets,
    };
    Some((kind, text))
}

/// The lines of `start..end` made of this `kind`, or plain lines again when they all are.
/// Blank lines (but a single one), tables, and headlines when a list is asked, are left as
/// they are. A headline takes the level of the one above. Returns the range to replace, its new text and the new
/// selection: the lines, or the caret where it was in its line.
pub fn toggle_lines(chars: &[char], start: usize, end: usize, kind: LineKind, format: Format) -> (usize, usize, String, usize, usize) {
    // A selection ending at the start of a line leaves that line out
    let last = if end > start && chars[end - 1] == '\n' { end - 1 } else { end };
    let (a, b) = (line_bounds(chars, start).0, line_bounds(chars, last).1);
    let lines: Vec<&[char]> = chars[a..b].split(|&c| c == '\n').collect();
    let takes = |l: &[char]| match l.get(motion::indent_of(l, 0)) {
        None => lines.len() == 1,
        // A table, or what the view draws in its place: its tag, its other lines
        Some('|' | '\u{2063}' | '\u{e000}'..='\u{f8ff}') => false,
        Some(_) => kind == LineKind::Headline || format.heading_level(l).is_none(),
    };
    let undo = lines.iter().filter(|l| takes(l)).all(|l| kind_of(l, format).is_some_and(|(k, _)| k == kind));
    // Of the format given, not that of `motion`
    let _format = motion::FormatGuard::set(format);
    let level = super::nearest_heading_level(chars, start);
    let mut number = 0;
    let mut out = String::new();
    let mut caret = start;
    for (i, line) in lines.iter().enumerate() {
        if i > 0 { out.push('\n'); }
        if !takes(line) { out.extend(line.iter()); continue; }
        let indent = motion::indent_of(line, 0);
        let text = kind_of(line, format).map_or(indent, |(_, text)| text);
        // A headline starts its line
        let indent = if kind == LineKind::Headline { 0 } else { indent };
        number += 1;
        let bullet = match kind {
            _ if undo => String::new(),
            LineKind::Bullets => "- ".to_string(),
            LineKind::Numbers => format!("{number}. "),
            LineKind::Checkboxes => "- [ ] ".to_string(),
            LineKind::Headline => format!("{} ", format.heading_mark().to_string().repeat(level)),
        };
        out.extend(line[..indent].iter());
        out.push_str(&bullet);
        out.extend(line[text..].iter());
        // As far in the text of the line as it was
        caret = a + indent + bullet.chars().count() + (start - a).saturating_sub(text);
    }
    let len = out.chars().count();
    if start == end { (a, b, out, caret, caret) } else { (a, b, out, a, a + len) }
}

#[cfg(test)]
mod tests {
    use super::{toggle_lines, LineKind::{self, *}};
    use crate::Format::{self, Markdown, Org};

    /// The text once done, and what is selected.
    fn done(text: &str, start: usize, end: usize, kind: LineKind, format: Format) -> (String, usize, usize) {
        let c: Vec<char> = text.chars().collect();
        let (a, b, with, s, e) = toggle_lines(&c, start, end, kind, format);
        (c[..a].iter().collect::<String>() + &with + &c[b..].iter().collect::<String>(), s, e)
    }

    #[test]
    fn a_line_becomes_an_item_and_back() {
        assert_eq!(done("a\nété\nb", 3, 3, Bullets, Org), ("a\n- été\nb".into(), 5, 5));
        assert_eq!(done("a\n- été\nb", 5, 5, Bullets, Org), ("a\nété\nb".into(), 3, 3));
        // The caret in the bullet taken away
        assert_eq!(done("- a", 1, 1, Bullets, Org), ("a".into(), 0, 0));
        assert_eq!(done("", 0, 0, Checkboxes, Markdown), ("- [ ] ".into(), 6, 6));
        // Never a headline
        assert_eq!(done("* T", 2, 2, Bullets, Org), ("* T".into(), 2, 2));
        assert_eq!(done("| a |", 2, 2, Bullets, Org).0, "| a |");
        assert_eq!(done("# T", 2, 2, Bullets, Markdown), ("# T".into(), 2, 2));
    }

    #[test]
    fn a_line_becomes_a_headline_and_back() {
        assert_eq!(done("** T\n  - un mot", 11, 11, Headline, Org), ("** T\n** un mot".into(), 10, 10));
        assert_eq!(done("** T", 4, 4, Headline, Org), ("T".into(), 1, 1));
        assert_eq!(done("un", 1, 1, Headline, Markdown), ("# un".into(), 3, 3));
        assert_eq!(done("", 0, 0, Headline, Org), ("* ".into(), 2, 2));
    }

    #[test]
    fn several_lines_and_from_one_kind_to_another() {
        assert_eq!(done("* T\nun\n\n  deux\nfin", 0, 14, Numbers, Org), ("* T\n1. un\n\n  2. deux\nfin".into(), 0, 20));
        assert_eq!(done("- a\n- [X] b\nc", 0, 13, Numbers, Org).0, "1. a\n2. b\n3. c");
        assert_eq!(done("1. a\n2. b", 0, 9, Checkboxes, Org).0, "- [ ] a\n- [ ] b");
        assert_eq!(done("- [X] a\n- [ ] b", 0, 15, Checkboxes, Org).0, "a\nb");
        // A drawn table stays whole, the line after the selection too
        assert_eq!(done("a\n\u{e000}\n\u{2063}\nb", 0, 6, Bullets, Org).0, "- a\n\u{e000}\n\u{2063}\nb");
    }
}
