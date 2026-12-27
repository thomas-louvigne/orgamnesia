//! The top of a page: org-mode's `#+KEY: value` lines and the front matter of
//! a Markdown page, one written as the other.

use crate::frontmatter;

/// The org-mode keywords left as they are, among the text: the app reads the
/// TODO ones in both formats, the others say nothing to Markdown.
const KEPT: [&str; 22] = [
    "todo", "seq_todo", "typ_todo", "tags", "startup", "options", "property", "setupfile", "include", "macro", "bind",
    "link", "columns", "constants", "archive", "priorities", "caption", "name", "results", "call", "tblfm", "plot",
];

/// `#+KEY: value`: its key in lower case, and its value.
fn keyword(line: &str) -> Option<(String, &str)> {
    let (key, value) = line.trim_start().strip_prefix("#+")?.split_once(':')?;
    let named = !key.is_empty() && key.chars().all(|c| c.is_alphanumeric() || "_-".contains(c));
    named.then(|| (key.to_lowercase(), value.trim()))
}

/// `value` as YAML writes it: quoted when it would be read as something else.
fn quoted(value: &str) -> String {
    let plain = !value.contains(": ") && !value.contains(" #") && !value.ends_with(':')
        && !value.starts_with(|c| "\"'[]{}#&*!|>%@`,?-".contains(c));
    if plain { value.to_string() }
    else if !value.contains('"') { format!("\"{value}\"") }
    else if !value.contains('\'') { format!("'{value}'") }
    else { format!("\"{}\"", value.replace('"', "\\\"")) }
}

/// The front matter of the org page `text`, from the keywords at its top, and the
/// rest of its text.
pub(super) fn to_markdown(text: &str) -> (String, String) {
    let lines: Vec<&str> = text.split('\n').collect();
    let drawer = crate::org::drawer_lines(text).min(lines.len());
    // The page's own drawer stays before its text
    let mut rest: Vec<&str> = lines[..drawer].to_vec();
    let mut fields: Vec<(String, String)> = Vec::new();
    let mut lists: [Vec<String>; 2] = Default::default();
    // The text starts at the first line that is no keyword, its blank lines before included
    let mut at = drawer;
    for (n, line) in lines.iter().enumerate().skip(drawer) {
        if line.trim().is_empty() { continue; }
        let Some((key, value)) = keyword(line) else { break };
        // `#+BEGIN: links`, `#+ATTR_ORG:`: the start of the text
        if key.starts_with("begin") || key.starts_with("attr_") || key == "caption" { break; }
        at = n + 1;
        let (list, words): (usize, Vec<&str>) = match key.as_str() {
            "filetags" => (0, value.split([':', ' ']).collect()),
            "alias" => (1, value.split(',').collect()),
            _ if KEPT.contains(&key.as_str()) || ["latex", "html", "export"].iter().any(|k| key.starts_with(k)) || fields.iter().any(|(k, _)| *k == key) => {
                rest.push(line);
                continue;
            }
            _ => { fields.push((key, quoted(value))); continue; }
        };
        let name = ["tags", "aliases"][list];
        if !fields.iter().any(|(k, _)| k == name) { fields.push((name.into(), String::new())); }
        lists[list].extend(words.into_iter().map(str::trim).filter(|w| !w.is_empty()).map(quoted));
    }
    rest.extend(&lines[at..]);
    let rest = rest.join("\n");
    if fields.is_empty() { return (String::new(), rest); }
    let mut front = String::from("---\n");
    for (key, value) in fields {
        let value = match key.as_str() {
            "tags" if !lists[0].is_empty() => format!("[{}]", lists[0].join(", ")),
            "aliases" if !lists[1].is_empty() => format!("[{}]", lists[1].join(", ")),
            _ => value,
        };
        front.push_str(format!("{key}: {value}").trim_end());
        front.push('\n');
    }
    (front + "---\n", rest)
}

/// The keywords of the Markdown page `text`, from its front matter, and the rest of its text.
pub(super) fn to_org(text: &str) -> (String, String) {
    let Some((fields, end)) = frontmatter::lines(text) else { return (String::new(), text.to_string()) };
    let body: Vec<&str> = text.split('\n').skip(end).collect();
    // The page's own drawer is before all in org-mode
    let drawer = if body.is_empty() { 0 } else { crate::org::drawer_lines(&body.join("\n")).min(body.len()) };
    let mut out: Vec<String> = body[..drawer].iter().map(|l| l.to_string()).collect();
    let mut n = 0;
    while n < fields.len() {
        let line = fields[n];
        let below = fields[n + 1..].iter().take_while(|l| l.starts_with([' ', '\t', '-'])).count();
        let under = &fields[n + 1..n + 1 + below];
        n += 1 + below;
        if line.trim().is_empty() { continue; }
        let key = line.split_once(':').map(|(k, _)| k.trim().to_lowercase())
            .filter(|k| !k.is_empty() && k.chars().all(|c| c.is_alphanumeric() || "_-".contains(c)));
        let value = key.as_deref().and_then(|k| frontmatter::get(text, k)).unwrap_or_default().replace("\\\"", "\"");
        match key.as_deref() {
            Some("tags" | "tag") => {
                let tags = frontmatter::tags(text);
                if !tags.is_empty() { out.push(format!("#+FILETAGS: :{}:", tags.join(":"))); }
            }
            Some("aliases" | "alias") => {
                let names = frontmatter::aliases(text);
                if !names.is_empty() { out.push(format!("#+ALIAS: {}", names.join(", "))); }
            }
            Some(k) if under.is_empty() => out.push(format!("#+{}: {value}", k.to_uppercase()).trim_end().to_string()),
            // A plain list
            Some(k) if value.is_empty() && under.iter().all(|l| l.trim_start().starts_with("- ") && !l.contains(": ")) => {
                let all: Vec<&str> = under.iter().map(|l| l.trim_start()[2..].trim()).collect();
                out.push(format!("#+{}: {}", k.to_uppercase(), all.join(", ")));
            }
            // Anything else (a comment, fields in a field): kept, as a comment
            _ => out.extend(std::iter::once(&line).chain(under).map(|l| format!("# {}", l.strip_prefix("# ").unwrap_or(l)))),
        }
    }
    let head = if out.is_empty() { String::new() } else { out.join("\n") + "\n" };
    (head, body[drawer..].join("\n"))
}
