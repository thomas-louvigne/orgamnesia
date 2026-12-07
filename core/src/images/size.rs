//! The size of an image: read from `#+ATTR_ORG:` (or after the link, see
//! `parse`), the size it is drawn at, and written back when it is resized.

use super::{parse, obsidian_size, ImageLine, Width};
use crate::org::{line_bounds, line_start};

/// Whether a line is an `#+ATTR_ORG:` keyword.
fn is_attr_org(line: &str) -> bool {
    line.trim_start().get(..11).is_some_and(|k| k.eq_ignore_ascii_case("#+attr_org:"))
}

/// The width an `#+ATTR_ORG:` line gives: `:width 300`, `300px`, `50%` or `0.5`.
pub fn attr_width(line: &str) -> Option<Width> {
    if !is_attr_org(line) { return None; }
    let mut words = line.split_whitespace().skip_while(|w| *w != ":width");
    let value = words.nth(1)?;
    if let Some(p) = value.strip_suffix('%') {
        return p.parse::<f64>().ok().filter(|p| *p > 0.0).map(|p| Width::Part(p / 100.0));
    }
    let n = value.strip_suffix("px").unwrap_or(value).parse::<f64>().ok().filter(|n| *n > 0.0)?;
    Some(if value.contains('.') && n <= 1.0 { Width::Part(n) } else { Width::Px(n) })
}

/// Size the image is drawn at, in px: its natural size `natural`, or the width asked
/// (`#+ATTR_ORG:` first, then Logseq's), never wider than `max`, its proportions kept.
pub fn display_size(natural: (f64, f64), attr: Option<Width>, image: &ImageLine, max: f64) -> (f64, f64) {
    let ratio = if natural.0 > 0.0 { natural.1 / natural.0 } else { 1.0 };
    let width = match attr {
        Some(Width::Px(w)) => w,
        Some(Width::Part(p)) => max * p,
        None => image.width.or(image.height.map(|h| h / ratio)).unwrap_or(natural.0),
    };
    let width = width.min(max).max(1.0);
    (width, width * ratio)
}

/// How the size of a resized image is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizeStyle {
    /// `#+ATTR_ORG: :width 300` on the line above.
    Org,
    /// `{:height 200, :width 300}` after the link.
    Logseq,
    /// `![[photo.png|300]]`, `![texte|300](photo.png)`.
    Obsidian,
}

impl SizeStyle {
    /// The style for a page of `format`, the setting `image_size_format` being
    /// `setting`: Markdown has no `#+ATTR_ORG:`, org-mode no Obsidian size.
    pub fn of(format: crate::Format, setting: &str) -> Self {
        match (format, setting) {
            (crate::Format::Org, "logseq") => Self::Logseq,
            (crate::Format::Org, _) => Self::Org,
            (_, "obsidian") => Self::Obsidian,
            _ => Self::Logseq,
        }
    }

    /// The link to the image `link` (its path from the page) just added to a page of
    /// `format`: `![[photo.png]]`, its name alone, in the Obsidian style (found by its
    /// name in the project); else as the format writes an image.
    pub fn image_link(self, format: crate::Format, link: &str) -> String {
        if self == Self::Obsidian { return format!("![[{}]]", crate::pages::file_name(link)); }
        crate::links::write(format, link, "", true)
    }
}

/// `link` (`![[photo.png]]`, `![texte](photo.png)`) with the Obsidian width `w`,
/// in place of its own; `None` for another link.
fn obsidian_link(link: &str, w: f64) -> Option<String> {
    let strip = |s: &str| -> String {
        s.rsplit_once('|').filter(|(_, size)| obsidian_size(size).0.is_some()).map_or(s, |(a, _)| a).to_string()
    };
    if let Some(inner) = link.strip_prefix("![[").and_then(|l| l.strip_suffix("]]")) {
        return Some(format!("![[{}|{w}]]", inner.split_once('|').map_or(inner, |(t, _)| t)));
    }
    let rest = link.strip_prefix("![")?;
    let close = rest.find("](")?;
    Some(format!("![{}|{w}{}", strip(&rest[..close]), &rest[close..]))
}

/// The edit giving the image of the line at page position `at` the size `width` x
/// `height`: the page range to replace and its new text. `Org`: the size goes to
/// the `#+ATTR_ORG:` line above (added when missing) and Logseq's sizes are removed;
/// else it goes after the link (Logseq), or in it (Obsidian, a Markdown image; Logseq
/// for another), and `:width` leaves `#+ATTR_ORG:`.
pub fn resize(content: &str, at: usize, width: f64, height: f64, style: SizeStyle) -> Option<(usize, usize, String)> {
    let chars: Vec<char> = content.chars().collect();
    let at = at.min(chars.len());
    let (start, end) = line_bounds(&chars, at);
    let image = parse(&chars[start..end])?;
    let link: String = chars[start..start + image.link_end].iter().collect();
    let (w, h) = (width.round(), height.round());
    // The `#+ATTR_ORG:` line above, if any: where it starts and its text
    let above = (start > 0).then(|| {
        let a = line_start(&chars, start - 1);
        (a, chars[a..start - 1].iter().collect::<String>())
    }).filter(|(_, l)| is_attr_org(l));
    Some(if style == SizeStyle::Org {
        let attr = match &above {
            Some((_, l)) => set_width(l, Some(w)),
            None => {
                let indent: String = chars[start..].iter().take_while(|&&c| c == ' ' || c == '\t').collect();
                format!("{indent}#+ATTR_ORG: :width {w}")
            }
        };
        (above.as_ref().map_or(start, |(a, _)| *a), end, format!("{attr}\n{link}"))
    } else {
        let obsidian = (style == SizeStyle::Obsidian).then(|| obsidian_link(&link[image.prefix..], w)).flatten();
        let line = match obsidian {
            Some(l) => format!("{}{l}", &link[..image.prefix]),
            None => format!("{link}{{:height {h}, :width {w}}}"),
        };
        match above {
            Some((a, l)) => {
                let attr = set_width(&l, None);
                let empty = attr.trim().eq_ignore_ascii_case("#+attr_org:");
                (a, end, if empty { line } else { format!("{attr}\n{line}") })
            }
            None => (start, end, line),
        }
    })
}

/// An `#+ATTR_ORG:` line with its `:width` set to `width`, or removed with `None`.
fn set_width(line: &str, width: Option<f64>) -> String {
    let indent = &line[..line.len() - line.trim_start().len()];
    let mut words: Vec<String> = line.split_whitespace().map(String::from).collect();
    if let Some(i) = words.iter().position(|w| w == ":width") {
        let has_value = words.get(i + 1).is_some_and(|v| !v.starts_with(':'));
        words.drain(i..if has_value { i + 2 } else { i + 1 });
    }
    if let Some(w) = width {
        words.push(":width".into());
        words.push(w.to_string());
    }
    format!("{indent}{}", words.join(" "))
}
