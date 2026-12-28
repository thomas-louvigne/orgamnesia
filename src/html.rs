//! Text put in HTML.

/// `s` with the characters HTML reads as markup written as entities, so that it
/// shows as is, in the text and in attributes quoted with `'` or `"`.
pub fn escape(s: &str) -> String { html_escape::encode_quoted_attribute(s).into_owned() }
