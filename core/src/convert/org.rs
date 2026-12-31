//! The lines of a Markdown page written in org-mode.

use super::{drawer, indent, inline, item, kept, table, Links};
use crate::{highlight::is_rule_line, templates, Format};

/// The fence `t` opens (```` ``` ```` or `~~~`), and what follows it.
fn fence(t: &str) -> Option<(&str, &str)> {
    let mark = t.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let rest = t.trim_start_matches(mark);
    let n = t.len() - rest.len();
    // ```` ```code``` ```` on a line is no block
    (n >= 3 && !(mark == '`' && rest.contains('`'))).then(|| (&t[..n], rest.trim()))
}

/// A line of a block, with the comma org-mode wants before `*` and `#+`.
fn escaped(line: &str) -> String {
    let (space, t) = indent(line);
    let bare = t.trim_start_matches(',');
    if bare.starts_with('*') || bare.starts_with("#+") { format!("{space},{t}") } else { line.to_string() }
}

fn headline(line: &str, level: usize, links: Links) -> String {
    let title = line[level..].trim();
    // `## Titre ##`: the closing marks go
    let bare = title.trim_end_matches('#');
    let title = if bare.is_empty() || bare.ends_with(' ') { bare.trim_end() } else { title };
    format!("{} {}", "*".repeat(level), inline::to_org(" ", title, links)).trim_end().to_string()
}

/// The text of `lines`, no front matter at its top.
pub(super) fn body(lines: &[&str], links: Links) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    // The lines of the paragraph read, and what its first line starts with (`- `)
    let mut para: (String, Vec<&str>) = Default::default();
    let flush = |out: &mut Vec<String>, para: &mut (String, Vec<&str>)| {
        let (start, text) = std::mem::take(para);
        if !text.is_empty() { out.push(format!("{start}{}", inline::to_org(&start, &text.join("\n"), links))); }
    };
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let (space, t) = indent(line);
        let t = t.trim_end();
        let block = |begin: String, inside: Vec<String>, kind: &str| -> Vec<String> {
            [format!("{space}#+BEGIN_{begin}")].into_iter().chain(inside).chain([format!("{space}#+END_{kind}")]).collect()
        };
        let (n, new): (usize, Vec<String>) = if t.is_empty() || kept(line) {
            (1, vec![line.to_string()])
        } else if let Some((mark, info)) = fence(t) {
            let closes = |l: &&str| { let l = l.trim(); l.len() >= mark.len() && l.chars().all(|c| mark.starts_with(c)) };
            // Never closed: it runs to the end of the page
            let end = lines[i + 1..].iter().position(closes).map_or(lines.len(), |n| i + 1 + n);
            let inside = lines[i + 1..end].iter().map(|l| escaped(l)).collect();
            let new = if info.is_empty() { block("EXAMPLE".into(), inside, "EXAMPLE") } else { block(format!("SRC {info}"), inside, "SRC") };
            (end + 1 - i, new)
        } else if let Some(level) = Format::Markdown.heading_level_of(line) {
            (1, vec![headline(line, level, links)])
        } else if let n @ 1.. = drawer(&lines[i..]) {
            (n, lines[i..i + n].iter().map(|l| l.to_string()).collect())
        } else if let Some(query) = templates::block_start(t, Format::Markdown)
            && let Some(n) = lines[i + 1..].iter().position(|l| l.trim() == "<!-- /links -->")
        {
            let begin = query.map_or("#+BEGIN: links".to_string(), |q| format!("#+BEGIN: links :tags \"{q}\""));
            (n + 2, [begin].into_iter().chain(body(&lines[i + 1..i + 1 + n], links)).chain(["#+END:".to_string()]).collect())
        } else if let Some(text) = t.strip_prefix("<!--").and_then(|t| t.strip_suffix("-->")).filter(|t| !t.contains("-->")) {
            (1, vec![format!("{space}# {}", text.trim()).trim_end().to_string()])
        } else if let Some(first) = t.strip_prefix("<!--").filter(|t| !t.contains("-->"))
            && let Some(end) = lines[i + 1..].iter().position(|l| l.contains("-->")).map(|n| i + 1 + n)
            && let Some(last) = lines[end].trim_end().strip_suffix("-->").filter(|l| !l.contains("-->"))
        {
            let inside = std::iter::once(first.trim_start()).filter(|l| !l.is_empty()).chain(lines[i + 1..end].iter().copied())
                .chain(Some(last.trim_end()).filter(|l| !l.is_empty())).map(escaped).collect();
            (end + 1 - i, block("COMMENT".into(), inside, "COMMENT"))
        } else if t.starts_with('>') {
            let n = lines[i..].iter().take_while(|l| l.trim_start().starts_with('>')).count();
            let inside: Vec<&str> = lines[i..i + n].iter().map(|l| { let l = &l.trim_start()[1..]; l.strip_prefix(' ').unwrap_or(l) }).collect();
            (n, block("QUOTE".into(), body(&inside, links), "QUOTE"))
        } else if t.to_lowercase().starts_with("#+begin_export")
            && let Some(n) = lines[i..].iter().position(|l| l.trim().eq_ignore_ascii_case("#+end_export"))
        {
            (n + 1, lines[i..=i + n].iter().map(|l| l.to_string()).collect())
        } else if t.starts_with("#+") || crate::links::include::is_obsidian(t) {
            (1, vec![line.to_string()])
        } else if let Some(image) = inline::image_alone(t) {
            (1, image.into_iter().map(|l| format!("{space}{l}")).collect())
        } else if t.starts_with('|') {
            let n = lines[i..].iter().take_while(|l| l.trim_start().starts_with('|')).count();
            (n, table::convert(&lines[i..i + n], false, |c| inline::to_org(" ", c, links)))
        } else if is_rule_line(t) {
            (1, vec![format!("{space}-----")])
        } else if let Some((bullet, at)) = item(line) {
            flush(&mut out, &mut para);
            let (start, text) = line.split_at(at);
            // `* ` starts a headline in org-mode
            let start = if bullet == "*" { start.replacen('*', "-", 1) } else { start.to_string() };
            para = match text.strip_prefix("[x] ") {
                Some(text) => (format!("{start}[X] "), vec![text]),
                None => (start, vec![text]),
            };
            i += 1;
            continue;
        } else {
            para.1.push(line);
            i += 1;
            continue;
        };
        flush(&mut out, &mut para);
        out.extend(new);
        i += n;
    }
    flush(&mut out, &mut para);
    out
}
