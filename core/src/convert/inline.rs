//! The text of a paragraph, a title or a cell in the other format: emphasis,
//! code, links, images, footnotes.

use super::{description, Links};
use crate::{
    footnotes, highlight::{emphasis_closes, emphasis_opens}, images,
    links::{self, link_starting, percent_decode, percent_encode, Found, Kind, LinkSyntax}, Format,
};

fn text(chars: &[char]) -> String {
    chars.iter().collect()
}

fn starts(chars: &[char], at: usize, s: &str) -> bool {
    s.chars().enumerate().all(|(n, c)| chars.get(at + n) == Some(&c))
}

/// Where `s` is next in `chars`, from `at`.
fn next(chars: &[char], at: usize, s: &str) -> Option<usize> {
    (at..chars.len()).find(|&j| starts(chars, j, s))
}

fn is_address(target: &str) -> bool {
    target.contains("://") || target.starts_with("mailto:")
}

/// `target` as a Markdown link writes it: an address keeps its own `%20`.
pub(super) fn encoded(target: &str) -> String {
    if is_address(target) { target.replace(' ', "%20").replace('(', "%28").replace(')', "%29") } else { percent_encode(target) }
}

/// What is copied as it is at `at`, up to where: `{{date}}`, a date or a tag
/// between `<` and `>`, an address.
fn verbatim(chars: &[char], at: usize) -> Option<usize> {
    let line_end = || (at..chars.len()).find(|&j| chars[j] == '\n').unwrap_or(chars.len());
    if starts(chars, at, "{{") { return next(chars, at + 2, "}}").filter(|&e| e < line_end()).map(|e| e + 2); }
    if chars[at] == '<' && chars.get(at + 1).is_some_and(|c| c.is_alphanumeric() || "/!<".contains(*c)) {
        return next(chars, at + 1, ">").filter(|&e| e < line_end()).map(|e| e + 1);
    }
    let address = (starts(chars, at, "https://") || starts(chars, at, "http://")) && (at == 0 || !chars[at - 1].is_alphanumeric());
    address.then(|| (at..chars.len()).find(|&j| chars[j].is_whitespace() || matches!(chars[j], '<' | '>' | '|')).unwrap_or(chars.len()))
}

/// Where the org-mode emphasis opening at `at` closes: as Emacs reads it, and also
/// next to the punctuation it leaves out (`«*mot*»`, `=.git=…`), as the app draws it.
fn org_emphasis(chars: &[char], at: usize, syntax: LinkSyntax) -> Option<usize> {
    let mark = chars[at];
    let code = matches!(mark, '=' | '~');
    let opens = emphasis_opens(chars, at) || "«“‘[|".contains(chars[at - 1]);
    let closes = |i: usize| emphasis_closes(chars, i) || chars.get(i + 1).is_some_and(|c| !c.is_alphanumeric() && *c != mark);
    if !"*/_+=~".contains(mark) || !opens || chars.get(at + 1).is_none_or(|c| c.is_whitespace()) { return None; }
    let mut lines = 0;
    let mut i = at + 1;
    while i < chars.len() {
        if chars[i] == '\n' { lines += 1; if lines > 1 { return None; } }
        if !code && chars[i] == '[' && let Some(f) = link_starting(chars, i, syntax) { i = f.end; continue; }
        if chars[i] == mark && i > at + 1 && !chars[i - 1].is_whitespace() && closes(i) { return Some(i); }
        i += 1;
    }
    None
}

/// `s`, org-mode text following `before` on its line, in Markdown.
pub(super) fn to_markdown(before: &str, s: &str, l: Links) -> String {
    let chars: Vec<char> = before.chars().chain(s.chars()).collect();
    let again = |s: &str| to_markdown(" ", s, l);
    let mut out = String::new();
    let mut i = before.chars().count();
    while i < chars.len() {
        let c = chars[i];
        if let Some(end) = verbatim(&chars, i) {
            out.push_str(&text(&chars[i..end]));
            i = end;
        } else if c == '[' && let Some(n) = footnotes::at(&chars, i, Format::Org) {
            let whole = text(&chars[i..n.end]);
            out.push_str(&match whole.strip_prefix("[fn::") {
                Some(note) => format!("^[{}]", again(note[..note.len() - 1].trim())),
                None if whole.ends_with(&format!(":{}]", n.label)) => format!("[^{}]{}", n.label, if n.definition { ":" } else { "" }),
                // `[fn:nom: texte]`: Markdown has none
                None => whole,
            });
            i = n.end;
        } else if c == '[' && let Some(f) = link_starting(&chars, i, l.from) {
            let shown = description(&chars, &f, l.from);
            let alone = chars.get(f.end).is_none_or(|c| c.is_whitespace());
            out.push_str(&markdown_link(&f, shown.map(|d| again(&d)), l.to, alone));
            i = f.end;
        } else if starts(&chars, i, "\\\\") && chars.get(i + 2).is_none_or(|c| *c == '\n') {
            out.push('\\');
            i += 2;
        } else if let Some(end) = org_emphasis(&chars, i, l.from) {
            let inner = text(&chars[i + 1..end]);
            out.push_str(&match c {
                '*' => format!("**{}**", again(&inner)),
                '/' => format!("*{}*", again(&inner)),
                '_' => format!("<u>{}</u>", again(&inner)),
                '+' => format!("~~{}~~", again(&inner)),
                _ if inner.contains('`') => format!("`` {inner} ``"),
                _ => format!("`{inner}`"),
            });
            i = end + 1;
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// The link `f` of an org page in Markdown. `alone`: a space or nothing follows it.
fn markdown_link(f: &Found, shown: Option<String>, to: LinkSyntax, alone: bool) -> String {
    let target = f.target.trim();
    let page_file = links::page_file(target).is_some();
    let path = target.strip_prefix("file:").unwrap_or(target);
    let file = !page_file && (path.len() < target.len() || images::is_image(path) || ["./", "../", "/", "~/"].iter().any(|p| path.starts_with(p)));
    let written = |shown: &Option<String>, target: &str| match shown {
        // Over two lines, only org-mode's form is read
        Some(d) if to.pipe && !d.contains('\n') => format!("[[{target}|{d}]]"),
        Some(d) => format!("[[{target}][{d}]]"),
        None => format!("[[{target}]]"),
    };
    if is_address(target) || file {
        if file && shown.is_none() && images::is_image(path) { return format!("![]({})", encoded(path)); }
        return match shown {
            None if !file && alone => target.to_string(),
            None if !file => format!("<{target}>"),
            shown if !to.markdown => written(&shown, target),
            shown => format!("[{}]({})", shown.unwrap_or_else(|| crate::pages::file_name(path).to_string()), encoded(path)),
        };
    }
    // `Page::*Titre`: `Page#Titre`, as Obsidian writes it
    match target.split_once("::*") {
        Some((page, title)) if to.hash && !page_file && !page.trim().is_empty() && !target.starts_with("id:") && !title.contains(['#', '|']) =>
            written(&shown, &format!("{page}#{title}")),
        _ => written(&shown, target),
    }
}

/// Where the Markdown emphasis `mark` opening at `at` closes (the place of its closing mark).
fn markdown_emphasis(chars: &[char], at: usize, mark: &str, syntax: LinkSyntax) -> Option<usize> {
    let n = mark.len();
    let (c, open) = (chars[at], at + n);
    if !starts(chars, at, mark) || chars.get(open).is_none_or(|c| c.is_whitespace()) { return None; }
    // `_` inside a word is no emphasis
    if c == '_' && at > 0 && chars[at - 1].is_alphanumeric() { return None; }
    let mut i = open;
    while i < chars.len() {
        if chars[i] == '[' && let Some(f) = link_starting(chars, i, syntax) { i = f.end; continue; }
        if chars[i] == '`' && let Some((_, end)) = code(chars, i) { i = end; continue; }
        if i > open && starts(chars, i, mark) && !chars[i - 1].is_whitespace() && chars.get(i + n) != Some(&c)
            && !(c == '_' && chars.get(i + n).is_some_and(|c| c.is_alphanumeric()))
        {
            return Some(i);
        }
        // `**gras**` inside `*italique*`: passed whole
        if n == 1 && chars[i] == c && chars.get(i + 1) == Some(&c) {
            i = markdown_emphasis(chars, i, &format!("{c}{c}"), syntax).map_or(i + 2, |e| e + 2);
            continue;
        }
        i += 1;
    }
    None
}

/// The code between backquotes at `at`, and where it ends.
fn code(chars: &[char], at: usize) -> Option<(String, usize)> {
    let run = |i: usize| chars[i..].iter().take_while(|&&c| c == '`').count();
    let n = run(at);
    let mut i = at + n;
    while i < chars.len() {
        let m = run(i);
        if m == n {
            let inner = text(&chars[at + n..i]);
            let bare = inner.strip_prefix(' ').and_then(|t| t.strip_suffix(' ')).filter(|t| !t.trim().is_empty());
            return Some((bare.map(String::from).unwrap_or(inner), i + n)).filter(|(t, _)| !t.is_empty());
        }
        i += m.max(1);
    }
    None
}

/// An org-mode link to `target`, showing `shown`.
fn org_link(target: &str, shown: Option<String>) -> String {
    match shown.filter(|d| d != target) {
        Some(d) => format!("[[{target}][{d}]]"),
        None => format!("[[{target}]]"),
    }
}

/// The image at `at` (`![texte|300](cible)`, `![[cible|300]]`): its target, its text,
/// its width, and where it ends.
fn image(chars: &[char], at: usize) -> Option<(String, String, Option<String>, usize)> {
    let size = |s: &str| images::obsidian_size(s).0.map(|w| w.to_string());
    if starts(chars, at, "![[") {
        let end = next(chars, at + 3, "]]")?;
        let inner = text(&chars[at + 3..end]);
        let (target, width) = inner.split_once('|').unwrap_or((&inner, ""));
        return Some((target.trim().to_string(), String::new(), size(width), end + 2));
    }
    if !starts(chars, at, "![") { return None; }
    let (target, end) = links::markdown_target(chars, at + 1)?;
    let alt = text(&chars[at + 2..next(chars, at + 2, "]")?]);
    Some(match alt.rsplit_once('|').and_then(|(alt, s)| size(s).map(|s| (alt.to_string(), s))) {
        Some((alt, width)) => (target, alt, Some(width), end),
        None => (target, alt, None, end),
    })
}

/// The line `t`, an image and nothing else: its text and width on lines of their
/// own above it, as org-mode has them.
pub(super) fn image_alone(t: &str) -> Option<Vec<String>> {
    let chars: Vec<char> = t.chars().collect();
    let (target, alt, width, _) = image(&chars, 0).filter(|(target, .., end)| *end == chars.len() && images::is_image(target))?;
    let mut out = Vec::new();
    if !alt.trim().is_empty() { out.push(format!("#+CAPTION: {}", alt.trim())); }
    if let Some(w) = width { out.push(format!("#+ATTR_ORG: :width {w}")); }
    out.push(org_link(&target, None));
    Some(out)
}

/// The Markdown link at `at`, as org-mode writes it, and where it ends.
fn link(chars: &[char], at: usize, l: Links) -> Option<(String, usize)> {
    let again = |s: &str| to_org(" ", s, l);
    // `[![texte](image)](adresse)`: an image leading somewhere
    if l.from.markdown && starts(chars, at, "[![") && let Some((image, _, _, end)) = image(chars, at + 1) && starts(chars, end, "](") {
        let close = next(chars, end, ")")?;
        return Some((org_link(&text(&chars[end + 2..close]), Some(image)), close + 1));
    }
    if let Some(f) = link_starting(chars, at, l.from) {
        let shown = description(chars, &f, l.from).map(|d| again(&d));
        let target = match f.kind {
            Kind::Markdown if f.page.is_none() && !is_address(&f.target) => match f.target.strip_prefix('#') {
                // `#mon-titre`: a title of the page
                Some(title) => format!("*{}", percent_decode(title).replace('-', " ")),
                None => percent_decode(&f.target),
            },
            _ => f.target,
        };
        return Some((org_link(&target, shown), f.end));
    }
    // `[texte](cible "titre")`
    let close = (at + 1..chars.len()).find(|&j| matches!(chars[j], ']' | '['))?;
    if !l.from.markdown || !starts(chars, close, "](") || chars.get(close + 2).is_none_or(|c| c.is_whitespace()) { return None; }
    let (target, end) = links::markdown_target(chars, at).filter(|(t, _)| !t.is_empty())?;
    Some((org_link(&target, Some(again(&text(&chars[at + 1..close])))), end))
}

/// `s`, Markdown text following `before` on its line, in org-mode.
pub(super) fn to_org(before: &str, s: &str, l: Links) -> String {
    let chars: Vec<char> = before.chars().chain(s.chars()).collect();
    let again = |s: &str| to_org(" ", s, l);
    let mut out = String::new();
    let mut i = before.chars().count();
    'text: while i < chars.len() {
        let c = chars[i];
        if c == '`' && let Some((code, end)) = code(&chars, i) {
            out.push_str(&if code.contains('=') { format!("~{code}~") } else { format!("={code}=") });
            i = end;
            continue;
        }
        if starts(&chars, i, "<u>") && let Some(end) = next(&chars, i, "</u>") {
            out.push_str(&format!("_{}_", again(&text(&chars[i + 3..end]))));
            i = end + 4;
            continue;
        }
        if let Some(end) = verbatim(&chars, i) {
            let copied = text(&chars[i..end]);
            // `<https://…>`
            match copied.strip_prefix('<').and_then(|t| t.strip_suffix('>')).filter(|t| is_address(t)) {
                Some(address) => out.push_str(&org_link(address, None)),
                None => out.push_str(&copied),
            }
            i = end;
            continue;
        }
        if c == '!' && let Some((target, _, _, end)) = image(&chars, i) {
            out.push_str(&org_link(&target, None));
            i = end;
            continue;
        }
        if starts(&chars, i, "^[") && let Some(end) = next(&chars, i, "]").filter(|&e| !chars[i + 2..e].contains(&'[')) {
            out.push_str(&format!("[fn:: {}]", again(text(&chars[i + 2..end]).trim())));
            i = end + 1;
            continue;
        }
        if c == '[' {
            if let Some(n) = footnotes::at(&chars, i, Format::Markdown) {
                out.push_str(&format!("[fn:{}]", n.label));
                i = n.end;
                continue;
            }
            if let Some((link, end)) = link(&chars, i, l) {
                out.push_str(&link);
                i = end;
                continue;
            }
        }
        // A line break: `\` or two spaces at the end of a line of the paragraph
        if c == '\\' && chars.get(i + 1).is_none_or(|c| *c == '\n') {
            out.push_str("\\\\");
            i += 1;
            continue;
        }
        if starts(&chars, i, "  ") && (i == 0 || chars[i - 1] != '\n') && let Some(end) = (i..chars.len()).find(|&j| chars[j] != ' ') && chars[end] == '\n' {
            out.push_str(" \\\\");
            i = end;
            continue;
        }
        // `\*`: the character itself
        if c == '\\' && chars.get(i + 1).is_some_and(|c| "*_`~#".contains(*c)) {
            out.push(chars[i + 1]);
            i += 2;
            continue;
        }
        for (mark, org) in [("**", '*'), ("__", '*'), ("~~", '+'), ("*", '/'), ("_", '/')] {
            if starts(&chars, i, mark) && let Some(end) = markdown_emphasis(&chars, i, mark, l.from) {
                out.push_str(&format!("{org}{}{org}", again(&text(&chars[i + mark.len()..end]))));
                i = end + mark.len();
                continue 'text;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}
