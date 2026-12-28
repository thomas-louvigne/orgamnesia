//! Page names as links compare them.

use unicode_normalization::UnicodeNormalization;

/// `c` without its accent, in lower case: 'É' → 'e', 'ç' → 'c'. One char for
/// one, so positions in a text stay valid (ligatures like 'œ' are kept).
pub fn fold_char(c: char) -> char {
    let c = c.to_lowercase().next().unwrap_or(c);
    match c {
        _ if c.is_ascii() => c,
        // Letters of their own for Unicode, not accented ones
        'đ' => 'd',
        'ħ' => 'h',
        'ı' => 'i',
        'ŀ' | 'ł' => 'l',
        'ø' => 'o',
        'ŧ' => 't',
        _ => {
            let mut parts = std::iter::once(c).nfd();
            let letter = parts.next().unwrap_or(c);
            // Not the syllables of Korean nor the voiced kana, cut in pieces too
            if parts.all(is_accent) { letter } else { c }
        }
    }
}

/// An accent apart from its letter (decomposed text).
fn is_accent(c: char) -> bool { ('\u{300}'..='\u{36f}').contains(&c) }

/// `s` in lower case and without accents, for comparing names and searching
/// loosely: "Élody" → "elody", "Ça" → "ca", "Œuvre" → "oeuvre", "Señor" → "senor".
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        match c {
            'æ' => out.push_str("ae"),
            'œ' => out.push_str("oe"),
            'ß' => out.push_str("ss"),
            // Accents typed as separate combining marks (decomposed text)
            c if is_accent(c) => {}
            c => out.push(fold_char(c)),
        }
    }
    out
}

/// `s` as page names compare: loosely (`fold`) when links ignore case and
/// accents, else as is.
pub fn page_key(s: &str, loose: bool) -> String {
    if loose { fold(s) } else { s.to_string() }
}

/// Sort key of the pages found for `query` (folded): those starting with it
/// first, the shortest name first, then alphabetically.
pub fn search_order(name: &str, query: &str) -> (bool, usize, String) {
    let key = fold(name);
    (!key.starts_with(query), name.chars().count(), key)
}

/// The page name `name` (`Jeux/Quêtes/Dragon`) in `max` chars at most, its first
/// folders left out for `…/` (`…/Quêtes/Dragon`): the page's own name stays whole.
pub fn short_path(name: &str, max: usize) -> String {
    if name.chars().count() <= max { return name.to_string(); }
    let parts: Vec<&str> = name.split('/').collect();
    let Some((last, folders)) = parts.split_last() else { return name.to_string() };
    let mut from = folders.len();
    let mut len = last.chars().count() + 2;
    while from > 0 && len + folders[from - 1].chars().count() < max {
        from -= 1;
        len += folders[from].chars().count() + 1;
    }
    if from == 0 { return name.to_string(); }
    format!("…/{}", parts[from..].join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_paths_keep_their_last_names() {
        assert_eq!(short_path("Jeux/Dragon", 20), "Jeux/Dragon");
        assert_eq!(short_path("Jeux de rôle/Quêtes/Dragon", 20), "…/Quêtes/Dragon");
        assert_eq!(short_path("Jeux de rôle/Quêtes/Un dragon rouge", 20), "…/Un dragon rouge");
        assert_eq!(short_path("Une page au nom très très long", 10), "Une page au nom très très long");
    }

    #[test]
    fn accents_fold_one_char_for_one() {
        let s = "ÀÇĎÉĜĤÎĴĶŁÑÖŘŠŤÜŴŸŽœ";
        let folded: String = s.chars().map(fold_char).collect();
        assert_eq!(folded, "acdeghijklnorstuwyzœ");
        assert_eq!(folded.chars().count(), s.chars().count());
    }

    #[test]
    fn found_pages_sort_by_start_then_length_then_name() {
        let mut names = ["Ma quête", "Quête très longue", "quêtes", "Quete", "Autre quête", "Quêtez"];
        names.sort_by_key(|n| search_order(n, "quete"));
        assert_eq!(names, ["Quete", "quêtes", "Quêtez", "Quête très longue", "Ma quête", "Autre quête"]);
    }

    #[test]
    fn folds_case_and_accents() {
        assert_eq!(fold("Élody"), "elody");
        assert_eq!(fold("élody"), fold("elody"));
        assert_eq!(fold("Ça va à l'école"), "ca va a l'ecole");
        assert_eq!(fold("Señor Müller"), "senor muller");
        assert_eq!(fold("Œuvre Æther Straße"), "oeuvre aether strasse");
        assert_eq!(fold("e\u{301}lody"), "elody");
        assert_eq!(fold("Page 2 — notes"), "page 2 — notes");
    }

    #[test]
    fn fold_char_keeps_one_char() {
        assert_eq!("Règle".chars().map(fold_char).collect::<String>(), "regle");
        assert_eq!(fold_char('Ç'), 'c');
        assert_eq!(fold_char('œ'), 'œ');
        // Any accented letter, but what is no accent stays
        assert_eq!("Việt Nam ά ĐøŁ".chars().map(fold_char).collect::<String>(), "viet nam α dol");
        assert_eq!("がカ각".chars().map(fold_char).collect::<String>(), "がカ각");
    }

    #[test]
    fn strict_keeps_the_name() {
        assert_eq!(page_key("Élody", false), "Élody");
        assert_eq!(page_key("Élody", true), "elody");
    }
}
