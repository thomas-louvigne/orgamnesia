//! The colours of a theme file (CSS custom properties `--name: value;`), read
//! and changed for the theme editor of the settings.

/// The colours the theme sets, in the order of the file, each once (its first
/// declaration): name without `--`, value as written.
pub fn colors(css: &str) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    for (name, value, _) in declarations(css) {
        if !found.iter().any(|(n, _)| *n == name) { found.push((name, value)); }
    }
    found
}

/// `css` with the colour `name` set to `value`: its first declaration changed in
/// place (comments and the rest kept), else one added in a `:root` block at the end.
pub fn set_color(css: &str, name: &str, value: &str) -> String {
    match declarations(css).into_iter().find(|(n, _, _)| n == name) {
        Some((_, _, (a, b))) => format!("{}{}{}", &css[..a], value.trim(), &css[b..]),
        None => format!("{}{}:root {{ --{name}: {}; }}\n", css, if css.is_empty() || css.ends_with('\n') { "" } else { "\n" }, value.trim()),
    }
}

/// `#rgb` or `#rrggbb` as `#rrggbb` (lower case), what a colour picker takes; else `None`.
pub fn hex6(value: &str) -> Option<String> {
    let hex = value.trim().strip_prefix('#')?;
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) { return None; }
    match hex.len() {
        6 => Some(format!("#{}", hex.to_ascii_lowercase())),
        3 => Some(hex.chars().fold("#".to_string(), |s, c| format!("{s}{c}{c}")).to_ascii_lowercase()),
        _ => None,
    }
}

/// Each `--name: value;` outside comments: name, value, and the byte range of the value.
fn declarations(css: &str) -> Vec<(String, String, (usize, usize))> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(rel) = css[i..].find(['/', '-']) {
        let at = i + rel;
        let rest = &css[at..];
        if rest.starts_with("/*") {
            i = rest.find("*/").map_or(css.len(), |e| at + e + 2);
            continue;
        }
        // `--name` at the start of a declaration (after `{`, `;` or blank)
        let starts = rest.starts_with("--") && css[..at].trim_end().ends_with(['{', ';', '/'])
            || rest.starts_with("--") && css[..at].trim_end().is_empty();
        if !starts { i = at + 1; continue; }
        let name_end = rest.find(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_')).unwrap_or(rest.len());
        let after = &rest[name_end..];
        let Some(colon) = after.find(|c: char| !c.is_whitespace()).filter(|&p| after[p..].starts_with(':')) else {
            i = at + name_end.max(1);
            continue;
        };
        let value_from = at + name_end + colon + 1;
        let value_to = css[value_from..].find([';', '}']).map_or(css.len(), |e| value_from + e);
        let raw = &css[value_from..value_to];
        let (a, b) = (value_from + (raw.len() - raw.trim_start().len()), value_to - (raw.len() - raw.trim_end().len()));
        out.push((rest[2..name_end].to_string(), css[a..b].to_string(), (a, b)));
        i = value_to;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const CSS: &str = "/* A theme --not: this; */\n:root {\n    color-scheme: dark;\n    /* page */\n    --bg:       #252331;\n    --fg-dim: #8f89a8 ;\n    --shadow: rgba(0,0,0,.4);\n}\n.x { --bg: #000; }\n";

    #[test]
    fn colors_in_order_first_declaration_comments_skipped() {
        assert_eq!(colors(CSS), vec![
            ("bg".into(), "#252331".into()),
            ("fg-dim".into(), "#8f89a8".into()),
            ("shadow".into(), "rgba(0,0,0,.4)".into()),
        ]);
    }

    #[test]
    fn set_changes_in_place_or_adds() {
        let out = set_color(CSS, "fg-dim", "#ffffff");
        assert!(out.contains("--fg-dim: #ffffff ;") && out.contains("/* page */") && out.contains(".x { --bg: #000; }"));
        assert_eq!(colors(&set_color(CSS, "bg", "#123456"))[0].1, "#123456");
        let added = set_color(CSS, "accent", "#7650c4");
        assert!(added.ends_with(":root { --accent: #7650c4; }\n"));
        assert_eq!(colors(&added).last().unwrap(), &("accent".to_string(), "#7650c4".to_string()));
        assert_eq!(set_color("", "bg", "#fff"), ":root { --bg: #fff; }\n");
    }

    #[test]
    fn hex_for_the_picker() {
        assert_eq!(hex6("#ABC").as_deref(), Some("#aabbcc"));
        assert_eq!(hex6(" #7650C4 ").as_deref(), Some("#7650c4"));
        assert_eq!(hex6("rgba(0,0,0,.4)"), None);
        assert_eq!(hex6("#12345"), None);
    }
}
