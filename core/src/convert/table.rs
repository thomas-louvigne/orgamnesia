//! Tables: the same rows in both formats, but the rule under the header
//! (`|---+---|`, `|---|:-:|`), the alignments (org-mode's `<c>` cells) and the
//! way a cell holds a `|`.

use crate::table::is_rule;

/// `|` in a cell of org-mode.
const ORG_BAR: &str = "\\vert{}";

/// The cells of the row `line`, trimmed. Markdown (`md`): `\|` parts no cells,
/// nor does the bar of a link (`[[Page|texte]]`).
fn cells(line: &str, md: bool) -> Vec<String> {
    let t = line.trim();
    let t = t.strip_prefix('|').unwrap_or(t);
    let mut out = vec![String::new()];
    let mut chars = t.chars().peekable();
    let mut link = false;
    while let Some(c) = chars.next() {
        let last = out.last_mut().expect("a cell is open");
        match c {
            '\\' if md && chars.peek() == Some(&'|') => { last.push('|'); chars.next(); }
            '|' if !link => out.push(String::new()),
            _ => {
                last.push(c);
                if md && last.ends_with("[[") { link = true; } else if last.ends_with("]]") { link = false; }
            }
        }
    }
    // The bar closing the row opens no cell
    if out.len() > 1 && out.last().is_some_and(|c| c.trim().is_empty()) { out.pop(); }
    out.iter().map(|c| c.trim().to_string()).collect()
}

/// The alignment an org-mode cell gives its column (`<c>`, `<r10>`): `l`, `c`, `r`,
/// or a space for a width only.
fn cookie(cell: &str) -> Option<char> {
    let inside = cell.strip_prefix('<')?.strip_suffix('>')?;
    let letter = inside.chars().next().filter(|c| "lcr".contains(*c));
    let width = &inside[letter.map_or(0, char::len_utf8)..];
    (!inside.is_empty() && width.chars().all(|c| c.is_ascii_digit())).then_some(letter.unwrap_or(' '))
}

/// The table `lines` in the other format (`to_md`: Markdown); `inline` converts the
/// text of a cell.
pub(super) fn convert(lines: &[&str], to_md: bool, inline: impl Fn(&str) -> String) -> Vec<String> {
    let space = super::indent(lines[0]).0;
    // The rows (`None`: a rule), and the alignment of the columns
    let mut rows: Vec<Option<Vec<String>>> = Vec::new();
    let mut aligns: Vec<char> = Vec::new();
    for line in lines {
        let of_rule = is_rule(line);
        let row = cells(line, !to_md);
        if to_md && !of_rule && row.iter().any(|c| cookie(c).is_some()) && row.iter().all(|c| c.is_empty() || cookie(c).is_some()) {
            aligns = row.iter().map(|c| cookie(c).unwrap_or(' ')).collect();
        } else if of_rule {
            // Org-mode's rule around the header: Markdown has only the one under it
            if to_md && rows.is_empty() { continue; }
            if !to_md && aligns.is_empty() {
                aligns = row.iter().map(|c| match (c.starts_with(':'), c.ends_with(':')) {
                    (true, true) => 'c', (false, true) => 'r', (true, false) => 'l', _ => ' ',
                }).collect();
            }
            rows.push(None);
        } else {
            rows.push(Some(row.iter().map(|c| if to_md {
                inline(&c.replace(ORG_BAR, "|")).replace('|', "\\|")
            } else {
                inline(c).replace('|', ORG_BAR)
            }).collect()));
        }
    }
    // Markdown has no table without a rule under its first row
    if to_md && !rows.is_empty() && !rows.contains(&None) { rows.insert(1, None); }
    if !to_md && aligns.iter().any(|a| *a != ' ') {
        let row = aligns.iter().map(|a| if *a == ' ' { String::new() } else { format!("<{a}>") }).collect();
        let at = rows.iter().position(Option::is_none).map_or(0, |n| n + 1);
        rows.insert(at, Some(row));
    }
    let columns = rows.iter().flatten().map(Vec::len).max().unwrap_or(0);
    let width = |c: usize| rows.iter().flatten().filter_map(|r| r.get(c)).map(|t| t.chars().count()).max().unwrap_or(0).max(3);
    rows.iter().map(|row| match row {
        Some(row) => {
            let row: Vec<String> = (0..columns).map(|c| {
                let text = row.get(c).map_or("", String::as_str);
                format!(" {text}{} ", " ".repeat(width(c) - text.chars().count()))
            }).collect();
            format!("{space}|{}|", row.join("|"))
        }
        None => {
            let rule: Vec<String> = (0..columns).map(|c| {
                let align = if to_md { aligns.get(c).copied().unwrap_or(' ') } else { ' ' };
                let (a, b) = match align { 'c' => (":", ":"), 'r' => ("-", ":"), 'l' => (":", "-"), _ => ("-", "-") };
                format!("{a}{}{b}", "-".repeat(width(c)))
            }).collect();
            format!("{space}|{}|", rule.join(if to_md { "|" } else { "+" }))
        }
    }).collect()
}
