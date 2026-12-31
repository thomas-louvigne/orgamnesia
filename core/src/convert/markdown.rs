//! The lines of an org-mode page written in Markdown.

use super::{drawer, indent, inline, item, kept, table, Links};
use crate::{highlight::is_rule_line, links::LinkSyntax, templates, Format};

/// The kind of the block `t` opens (`#+BEGIN_SRC rust` → `src`) and what follows it.
fn block(t: &str) -> Option<(String, &str)> {
    let rest = t.get(..8).filter(|h| h.eq_ignore_ascii_case("#+begin_")).map(|_| &t[8..])?;
    let (kind, args) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    (!kind.is_empty()).then(|| (kind.to_lowercase(), args.trim()))
}

/// A line of a block without the comma org-mode puts before `*` and `#+`.
fn unescaped(line: &str) -> String {
    let (space, t) = indent(line);
    let bare = t.trim_start_matches(',');
    if bare.len() < t.len() && (bare.starts_with('*') || bare.starts_with("#+")) { format!("{space}{}", &t[1..]) } else { line.to_string() }
}

/// `lines` as a block of code, `info` after its fence.
fn fenced(space: &str, info: &str, lines: impl Iterator<Item = String>) -> Vec<String> {
    let lines: Vec<String> = lines.collect();
    let fence = if lines.iter().any(|l| l.trim_start().starts_with("```")) { "~~~" } else { "```" };
    let mut out = vec![format!("{space}{fence}{info}")];
    out.extend(lines);
    out.push(format!("{space}{fence}"));
    out
}

fn comment(space: &str, text: &str) -> String {
    format!("{space}<!-- {} -->", text.trim().replace("-->", "-- >"))
}

/// The headline `line` of `level` stars. Its `:tags:` stay: links to it and boards
/// read them in Markdown too.
fn headline(line: &str, level: usize, links: Links) -> String {
    format!("{} {}", "#".repeat(level), inline::to_markdown(" ", line[level..].trim(), links)).trim_end().to_string()
}

/// The width an `#+ATTR_ORG: :width 300` line gives the image under it.
fn width(t: &str) -> Option<&str> {
    let (key, rest) = t.split_once(':')?;
    if !["#+attr_org", "#+attr_html"].iter().any(|k| key.eq_ignore_ascii_case(k)) { return None; }
    let px = rest.trim().strip_prefix(":width")?.trim();
    let px = px.strip_suffix("px").unwrap_or(px);
    (!px.is_empty() && px.chars().all(|c| c.is_ascii_digit())).then_some(px)
}

/// The image starting `lines`, with the lines giving its text and width: its
/// Markdown, and how many lines it took.
fn image(lines: &[&str]) -> Option<(String, usize)> {
    let (mut alt, mut size) = (None, None);
    let mut n = 0;
    loop {
        let (space, t) = indent(lines.get(n)?);
        let t = t.trim_end();
        if let Some(px) = width(t) { size = Some(px); }
        else if let Some(text) = t.get(..10).filter(|k| k.eq_ignore_ascii_case("#+caption:")).map(|_| t[10..].trim()) { alt = Some(text); }
        else {
            let target = t.strip_prefix("[[")?.strip_suffix("]]").filter(|t| !t.contains([']', '|']))?;
            if !crate::images::is_image(target) { return None; }
            let alt = format!("{}{}", alt.unwrap_or(""), size.map(|s| format!("|{s}")).unwrap_or_default());
            let target = target.strip_prefix("file:").unwrap_or(target);
            return Some((format!("{space}![{alt}]({})", inline::encoded(target)), n + 1));
        }
        n += 1;
    }
}

/// The text of `lines`, no keywords at its top.
pub(super) fn body(lines: &[&str], links: Links) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    // The lines of the paragraph read, converted whole: an emphasis may run over
    // several; what its first line starts with (`- `)
    let mut para: (String, Vec<&str>) = Default::default();
    let flush = |out: &mut Vec<String>, para: &mut (String, Vec<&str>)| {
        let (start, text) = std::mem::take(para);
        if !text.is_empty() { out.push(format!("{start}{}", inline::to_markdown(&start, &text.join("\n"), links))); }
    };
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let (space, t) = indent(line);
        let t = t.trim_end();
        let until = |end: &str| lines[i + 1..].iter().position(|l| l.trim().eq_ignore_ascii_case(end)).map(|n| i + 1 + n);
        // How many lines are read here, what they become
        let (n, new): (usize, Vec<String>) = if t.is_empty() || kept(line) {
            (1, vec![line.to_string()])
        } else if let Some(level) = Format::Org.heading_level_of(line) {
            (1, vec![headline(line, level, links)])
        } else if let n @ 1.. = drawer(&lines[i..]) {
            (n, lines[i..i + n].iter().map(|l| l.to_string()).collect())
        } else if let Some((kind, args)) = block(t) && let Some(end) = until(&format!("#+end_{kind}")) {
            let inside = &lines[i + 1..end];
            (inside.len() + 2, match kind.as_str() {
                "src" => fenced(space, args, inside.iter().map(|l| unescaped(l))),
                "example" => fenced(space, "", inside.iter().map(|l| unescaped(l))),
                "comment" => [format!("{space}<!--")].into_iter()
                    .chain(inside.iter().map(|l| unescaped(l).replace("-->", "-- >"))).chain([format!("{space}-->")]).collect(),
                "quote" => body(inside, links).iter().flat_map(|l| l.split('\n'))
                    .map(|l| format!("{space}> {}", l.strip_prefix(space).unwrap_or(l)).trim_end().to_string()).collect(),
                "export" => lines[i..=end].iter().map(|l| l.to_string()).collect(),
                // `#+BEGIN_CENTER` and the like: Markdown has none
                _ => [line.to_string()].into_iter().chain(body(inside, links)).chain([lines[end].to_string()]).collect(),
            })
        } else if let Some(query) = templates::block_start(t, Format::Org) && let Some(end) = until("#+end:") {
            let begin = query.map_or("<!-- links -->".to_string(), |q| format!("<!-- links tags=\"{q}\" -->"));
            (end + 1 - i, [begin].into_iter().chain(body(&lines[i + 1..end], links)).chain(["<!-- /links -->".to_string()]).collect())
        } else if let Some((image, n)) = image(&lines[i..]) {
            (n, vec![image])
        } else if let Some(include) = crate::links::include::to_markdown(line) {
            (1, vec![include])
        } else if t.starts_with("#+") {
            (1, vec![line.to_string()])
        } else if t == "#" || t.starts_with("# ") {
            (1, vec![comment(space, &t[1..])])
        } else if t == ":" || t.starts_with(": ") {
            let fixed = |l: &&&str| { let t = l.trim(); t == ":" || t.starts_with(": ") };
            let n = lines[i..].iter().take_while(fixed).count();
            (n, fenced(space, "", lines[i..i + n].iter().map(|l| l.trim_start().get(2..).unwrap_or("").to_string())))
        } else if t.starts_with('|') {
            let n = lines[i..].iter().take_while(|l| l.trim_start().starts_with('|')).count();
            // The bar of `[[Page|texte]]` would part the cell
            let links = Links { to: LinkSyntax { pipe: false, ..links.to }, ..links };
            (n, table::convert(&lines[i..i + n], true, |c| inline::to_markdown(" ", c, links)))
        } else if t.len() >= 5 && is_rule_line(t) && t.chars().all(|c| c == '-') {
            // Under text, `---` would make it a title; first, a front matter
            let clear = para.1.is_empty() && out.last().is_some_and(|l| l.trim().is_empty());
            (1, vec![format!("{space}{}", if clear { "---" } else { "***" })])
        } else if let Some((bullet, at)) = item(line) && !(bullet == "*" && space.is_empty()) {
            flush(&mut out, &mut para);
            let (start, text) = line.split_at(at);
            let start = if bullet == "*" { start.replacen('*', "-", 1) } else { start.to_string() };
            // `- [X] fait`
            para = match text.strip_prefix("[X] ") {
                Some(text) => (format!("{start}[x] "), vec![text]),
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
