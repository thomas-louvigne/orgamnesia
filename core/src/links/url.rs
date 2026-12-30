//! An address written as it is in the text: `https://site.org/page`.

/// Where the address starting at `start` ends, if one does: `scheme://…` or
/// `mailto:…`. The punctuation after it, the marks closing an emphasis around it
/// (`*https://site.org*`) and the bracket closing one opened before are not in it.
pub fn url_at(chars: &[char], start: usize) -> Option<usize> {
    if !chars[start].is_ascii_alphabetic() || (start > 0 && chars[start - 1].is_alphanumeric()) { return None; }
    let colon = start + chars[start..].iter().position(|c| !(c.is_ascii_alphanumeric() || "+-.".contains(*c)))?;
    let from = if chars[colon..].starts_with(&[':', '/', '/']) { colon + 3 }
        else if chars[colon] == ':' && chars[start..colon].iter().collect::<String>().eq_ignore_ascii_case("mailto") { colon + 1 }
        else { return None };
    let mut depth = 0;
    let mut end = from;
    while let Some(&c) = chars.get(end) {
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => break,
            ')' => depth -= 1,
            '<' | '>' | '|' | '"' | '`' | '[' | ']' | '«' | '»' => break,
            c if c.is_whitespace() => break,
            _ => {}
        }
        end += 1;
    }
    while end > from && ".,;:!?'’…*_+=~".contains(chars[end - 1]) { end -= 1; }
    (end > from).then_some(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The address found first in `s`.
    fn url(s: &str) -> Option<String> {
        let chars: Vec<char> = s.chars().collect();
        (0..chars.len()).find_map(|i| url_at(&chars, i).map(|e| chars[i..e].iter().collect()))
    }

    #[test]
    fn addresses_in_a_text() {
        for (s, want) in [
            ("voir http://dfsdf.com/stuff/ ici", "http://dfsdf.com/stuff/"),
            ("https://a.org/x_y_z?q=1&b=/c/#d.", "https://a.org/x_y_z?q=1&b=/c/#d"),
            ("(https://a.org/b), puis", "https://a.org/b"),
            ("https://fr.wikipedia.org/wiki/Org_(mode)", "https://fr.wikipedia.org/wiki/Org_(mode)"),
            ("*https://a.org/*", "https://a.org/"),
            ("<mailto:moi@a.org>", "mailto:moi@a.org"),
            ("git+ssh://hote/depot", "git+ssh://hote/depot"),
            ("file:///home/a/b", "file:///home/a/b"),
        ] { assert_eq!(url(s).as_deref(), Some(want), "{s}"); }
        for s in ["http://", "http:// a", "et/ou /italique/", "note: a//b", "12:30", "https:a", "://a"] { assert_eq!(url(s), None, "{s}"); }
    }
}
