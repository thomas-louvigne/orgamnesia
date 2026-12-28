//! The people a task is given to. `@name` in its title (Markdown, and org-mode
//! by default), or the `:ASSIGNEE:` property of its drawer (org-mode, a choice
//! of the settings). In the property, names are separated by spaces, as org-mode
//! writes a property of several values; a space in a name is `%20` there.

use crate::agenda;

/// Can be in a name after its `@`.
fn name_char(c: char) -> bool { c.is_alphanumeric() || matches!(c, '-' | '_' | '.') }

/// The `@name`s of `text`: their char range (the `@` included) and the name.
/// Not an e-mail (`a@b`), nor `@{date}` (Obsidian's dates).
pub fn at_names(text: &str) -> Vec<(usize, usize, String)> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = vec![];
    let mut n = 0;
    while n < chars.len() {
        let after_space = n == 0 || chars[n - 1].is_whitespace() || chars[n - 1] == '(';
        if chars[n] == '@' && after_space {
            let mut end = n + 1;
            while end < chars.len() && name_char(chars[end]) { end += 1; }
            // A dot ends a sentence, not a name
            while end > n + 1 && chars[end - 1] == '.' { end -= 1; }
            if end > n + 1 {
                out.push((n, end, chars[n + 1..end].iter().collect()));
                n = end;
                continue;
            }
        }
        n += 1;
    }
    out
}

/// `text` without the char ranges `cut`, its spaces tidied.
pub(crate) fn without(text: &str, cut: &[(usize, usize)]) -> String {
    let kept: String = text.chars().enumerate().filter(|(i, _)| !cut.iter().any(|(a, b)| (a..b).contains(&i))).map(|(_, c)| c).collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `text` without its `@name`s.
pub fn without_names(text: &str) -> String {
    without(text, &at_names(text).iter().map(|(a, b, _)| (*a, *b)).collect::<Vec<_>>())
}

/// The people tasks of the page `text` are given to, each once: the names of its
/// headlines, of its list items, and of its `:ASSIGNEE:` properties.
pub fn of_page(text: &str, format: crate::Format) -> Vec<String> {
    let mut code = format.code_lines(text);
    if format == crate::Format::Org { code.extend(crate::org::block_lines(text)); }
    let mut out: Vec<String> = vec![];
    for (_, line) in text.lines().enumerate().filter(|(n, l)| (l.contains('@') || l.contains(':')) && !code.contains(n)) {
        let item = line.trim_start().starts_with(|c: char| matches!(c, '-' | '+' | '*') || c.is_ascii_digit());
        let names: Vec<String> = if let Some(value) = assignee(line) {
            value.split_whitespace().map(|w| w.replace("%20", " ")).collect()
        } else if item || format.heading_level_of(line).is_some() {
            at_names(line).into_iter().map(|n| n.2).collect()
        } else { vec![] };
        for name in names { if !out.contains(&name) { out.push(name); } }
    }
    out
}

/// The name being typed at `caret` after an `@`: where it starts, and that part.
pub fn at_prefix(text: &[char], caret: usize) -> Option<(usize, String)> {
    let start = text[..caret].iter().rposition(|c| !name_char(*c))?;
    let before = start.checked_sub(1).map(|b| text[b]);
    (text[start] == '@' && before.is_none_or(|c| c.is_whitespace() || c == '(')).then(|| (start + 1, text[start + 1..caret].iter().collect()))
}

/// The names among `known` and in the page `text` completing `prefix` typed after an `@` there.
pub fn complete_in_text(known: &[String], text: &str, format: crate::Format, prefix: &str, limit: usize) -> Vec<String> {
    // After an `@`, a name is a single word
    let mut names: Vec<String> = known.iter().cloned().chain(of_page(text, format)).map(|n| n.replace(' ', "-")).collect();
    names.sort();
    names.dedup();
    crate::complete::complete_page(&names, prefix, None, limit)
}

/// The names typed in a field: `alice, @bob` gives `alice`, `bob`; each once.
/// A space in a name is `%20`, as in the property.
pub fn typed(field: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for word in field.split(|c: char| c.is_whitespace() || c == ',') {
        let name: String = word.trim_start_matches('@').replace("%20", " ").chars().filter(|c| name_char(*c) || *c == ' ').collect();
        let name = name.trim_end_matches('.').trim().to_string();
        if !name.is_empty() && !out.contains(&name) { out.push(name); }
    }
    out
}

/// `names` as written after a title: ` @alice @bob` (empty without any).
pub fn written(names: &[String]) -> String {
    names.iter().map(|n| format!(" @{}", n.replace(' ', "-"))).collect()
}

/// `name` as written in the field `typed` reads.
pub fn in_field(name: &str) -> String { format!("@{}", name.replace(' ', "%20")) }

/// The word at `caret`, in a field of names (`bare`) or a title.
fn word_at(text: &[char], caret: usize, bare: bool) -> (usize, usize) {
    let ends = |c: &char| c.is_whitespace() || *c == if bare { ',' } else { '(' };
    let start = text[..caret].iter().rposition(ends).map_or(0, |p| p + 1);
    let end = text[caret..].iter().position(ends).map_or(text.len(), |p| caret + p);
    (start, end)
}

/// The names among `known` the one typed before `caret` may be: after an `@`, or
/// without it too in a field of names (`bare`). Not those already in `text`;
/// `None` when there is nothing to suggest, as once a known name is whole.
pub fn complete(text: &[char], caret: usize, known: &[String], bare: bool, limit: usize) -> Option<Vec<String>> {
    let (start, end) = word_at(text, caret, bare);
    let word: String = text[start..caret].iter().collect();
    let name = match word.strip_prefix('@') {
        Some(name) => name,
        None if bare && !word.is_empty() => &word,
        None => return None,
    }.replace("%20", " ");
    let key = crate::names::fold(&name);
    if known.iter().any(|k| crate::names::fold(k) == key) { return None; }
    let others: String = text[..start].iter().chain(&text[end..]).collect();
    let given = if bare { typed(&others) } else { at_names(&others).into_iter().map(|n| n.2).collect() };
    let left: Vec<String> = known.iter().filter(|k| !given.contains(k)).cloned().collect();
    Some(crate::complete::complete_page(&left, &name, None, limit)).filter(|names| !names.is_empty())
}

/// `text` with `name` in the place of the word at `caret`, and the caret after it.
pub fn accepted(text: &[char], caret: usize, name: &str, bare: bool) -> (String, usize) {
    let (start, end) = word_at(text, caret, bare);
    let name = if bare { in_field(name) } else { format!("@{}", name.replace(' ', "-")) };
    let rest: String = text[end..].iter().collect();
    let before: String = text[..start].iter().collect();
    // A space for what comes next, unless there is one
    (format!("{before}{name} {}", rest.strip_prefix(' ').unwrap_or(&rest)), start + name.chars().count() + 1)
}

/// The property drawer of the headline at line `n` (after its planning line):
/// the line of its `:PROPERTIES:` and of its `:END:`.
pub(crate) fn drawer(lines: &[&str], n: usize) -> Option<(usize, usize)> {
    let mut at = n + 1;
    if lines.get(at).is_some_and(|l| agenda::planning(&l.chars().collect::<Vec<_>>()).is_some()) { at += 1; }
    if !lines.get(at)?.trim().eq_ignore_ascii_case(":properties:") { return None; }
    let end = (at + 1..lines.len()).find(|&m| lines[m].trim().eq_ignore_ascii_case(":end:") || crate::Format::Org.heading_level_of(lines[m]).is_some())?;
    lines[end].trim().eq_ignore_ascii_case(":end:").then_some((at, end))
}

/// The line of `:ASSIGNEE:` (or `:ASSIGNEE+:`, which adds to it) in a drawer, and its value.
fn assignee(line: &str) -> Option<&str> {
    let t = line.trim_start();
    let (key, value) = t.strip_prefix(':')?.split_once(':')?;
    matches!(key.to_ascii_uppercase().as_str(), "ASSIGNEE" | "ASSIGNEE+").then_some(value)
}

/// The names of the `:ASSIGNEE:` property of the headline at line `n`.
pub fn property(lines: &[&str], n: usize) -> Vec<String> {
    let Some((a, b)) = drawer(lines, n) else { return vec![] };
    let mut out: Vec<String> = vec![];
    for line in &lines[a + 1..b] {
        let Some(value) = assignee(line) else { continue };
        if !line.to_ascii_uppercase().contains(":ASSIGNEE+:") { out.clear(); }
        for name in value.split_whitespace().map(|w| w.replace("%20", " ")) {
            if !out.contains(&name) { out.push(name); }
        }
    }
    out
}

/// The people of the headline at line `n` titled `title`: its `@name`s, then
/// those of its `:ASSIGNEE:`.
pub fn of_headline(lines: &[&str], n: usize, title: &str) -> Vec<String> {
    let mut out: Vec<String> = at_names(title).into_iter().map(|(_, _, name)| name).collect();
    for name in property(lines, n) { if !out.contains(&name) { out.push(name); } }
    out
}

/// `lines` with the `:ASSIGNEE:` of the headline at line `n` set to `names`
/// (none: taken away, with a drawer left empty).
pub fn set_property(lines: &mut Vec<String>, n: usize, names: &[String]) {
    let value = names.iter().map(|n| n.replace(' ', "%20")).collect::<Vec<_>>().join(" ");
    let view: Vec<&str> = lines.iter().map(String::as_str).collect();
    let Some((a, b)) = drawer(&view, n) else {
        if names.is_empty() { return; }
        let mut at = n + 1;
        if view.get(at).is_some_and(|l| agenda::planning(&l.chars().collect::<Vec<_>>()).is_some()) { at += 1; }
        let at = at.min(lines.len());
        lines.splice(at..at, [":PROPERTIES:".to_string(), format!(":ASSIGNEE: {value}"), ":END:".to_string()]);
        return;
    };
    let own: Vec<usize> = (a + 1..b).filter(|&m| assignee(view[m]).is_some()).collect();
    for &m in own.iter().rev() { lines.remove(m); }
    if !names.is_empty() {
        lines.insert(a + 1, format!(":ASSIGNEE: {value}"));
    } else if b - a - 1 == own.len() {
        // Nothing else in it: the drawer goes too
        lines.drain(a..a + 2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_read_from_a_title() {
        let names = |t: &str| at_names(t).into_iter().map(|n| n.2).collect::<Vec<_>>();
        assert_eq!(names("Écrire @alice et @jean-dupont."), ["alice", "jean-dupont"]);
        assert!(names("a@b.fr @{2026-12-30} @ seul @@{10:00}").is_empty());
        assert_eq!(without_names("Écrire @alice la doc @bob"), "Écrire la doc");
        assert_eq!(typed("@alice, bob  @alice"), ["alice", "bob"]);
        assert_eq!(written(&["alice".into(), "Jean Dupont".into()]), " @alice @Jean-Dupont");
    }

    #[test]
    fn the_names_of_a_page_complete_what_is_typed_in_it() {
        let org = crate::Format::Org;
        let page = "* TODO A\n** b @alice\n:PROPERTIES:\n:ASSIGNEE: Jean%20Dupont\n:END:\n- [ ] c @bob\nun texte @non\n#+begin_src css\n* @media\n#+end_src\n** d @al";
        assert_eq!(of_page(page, org), ["alice", "Jean Dupont", "bob", "al"]);
        let c = |s: &str| s.chars().collect::<Vec<_>>();
        assert_eq!(at_prefix(&c(page), page.chars().count()), Some((page.chars().count() - 2, "al".into())));
        assert_eq!((at_prefix(&c("@"), 1), at_prefix(&c("a@b"), 3), at_prefix(&c("ab"), 2), at_prefix(&c(""), 0)), (Some((1, String::new())), None, None, None));
        // What is typed itself is not a name to suggest
        assert_eq!(complete_in_text(&[], page, org, "al", 8), ["alice"]);
        assert_eq!(complete_in_text(&["Zoé".into()], page, org, "zo", 8), ["Zoé"]);
        assert_eq!(complete_in_text(&[], page, org, "je", 8), ["Jean-Dupont"]);
    }

    #[test]
    fn names_are_completed() {
        let known: Vec<String> = ["alice", "Élodie", "Jean Dupont"].map(String::from).into();
        let find = |text: &str, bare| complete(&text.chars().collect::<Vec<_>>(), text.chars().count(), &known, bare, 8).unwrap_or_default();
        assert_eq!(find("@bob el", true), ["Élodie"]);
        assert_eq!(find("alice, @", true), ["Élodie", "Jean Dupont"]);
        // In a title, after an `@` only
        assert_eq!(find("Écrire @al", false), ["alice"]);
        assert!(find("Écrire al", false).is_empty() && find("a@al", false).is_empty() && find("x @{20", false).is_empty());
        // Nothing typed, or a name already whole
        assert!(find("", true).is_empty() && find("@Alice", true).is_empty());

        let put = |text: &str, caret, name, bare| accepted(&text.chars().collect::<Vec<_>>(), caret, name, bare);
        assert_eq!(put("@bob el", 7, "Élodie", true), ("@bob @Élodie ".into(), 13));
        assert_eq!(put("voir @alx vite", 8, "alice", false), ("voir @alice vite".into(), 12));
        // A name with a space stays one
        let (field, _) = put("je", 2, "Jean Dupont", true);
        assert_eq!((field.as_str(), typed(&field)), ("@Jean%20Dupont ", vec!["Jean Dupont".to_string()]));
        assert_eq!(put("@je", 3, "Jean Dupont", false).0, "@Jean-Dupont ");
    }

    #[test]
    fn the_assignee_property_is_read_and_written() {
        let text = "* TODO a\nDEADLINE: <2027-01-15 Fri>\n:PROPERTIES:\n:ID: 1\n:ASSIGNEE: alice Jean%20Dupont\n:ASSIGNEE+: bob\n:END:\n* b";
        let lines: Vec<&str> = text.split('\n').collect();
        assert_eq!(property(&lines, 0), ["alice", "Jean Dupont", "bob"]);
        assert_eq!(of_headline(&lines, 0, "a @carl"), ["carl", "alice", "Jean Dupont", "bob"]);
        let mut owned: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
        set_property(&mut owned, 0, &["zoé".into()]);
        assert_eq!(owned.join("\n"), "* TODO a\nDEADLINE: <2027-01-15 Fri>\n:PROPERTIES:\n:ASSIGNEE: zoé\n:ID: 1\n:END:\n* b");
        set_property(&mut owned, 0, &[]);
        assert_eq!(owned.join("\n"), "* TODO a\nDEADLINE: <2027-01-15 Fri>\n:PROPERTIES:\n:ID: 1\n:END:\n* b");
        // A drawer made, then gone once empty
        let mut owned = vec!["* TODO a".to_string(), "texte".to_string()];
        set_property(&mut owned, 0, &["alice".into()]);
        assert_eq!(owned.join("\n"), "* TODO a\n:PROPERTIES:\n:ASSIGNEE: alice\n:END:\ntexte");
        set_property(&mut owned, 0, &[]);
        assert_eq!(owned.join("\n"), "* TODO a\ntexte");
    }
}
