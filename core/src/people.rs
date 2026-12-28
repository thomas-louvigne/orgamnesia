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

/// The names typed in a field: `alice, @bob` gives `alice`, `bob`; each once.
pub fn typed(field: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for word in field.split(|c: char| c.is_whitespace() || c == ',') {
        let name: String = word.trim_start_matches('@').chars().filter(|c| name_char(*c)).collect();
        let name = name.trim_end_matches('.').to_string();
        if !name.is_empty() && !out.contains(&name) { out.push(name); }
    }
    out
}

/// `names` as written after a title: ` @alice @bob` (empty without any).
pub fn written(names: &[String]) -> String {
    names.iter().map(|n| format!(" @{}", n.replace(' ', "-"))).collect()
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
