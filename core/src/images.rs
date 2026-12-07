//! Images in the page: a line holding only a link to an image file
//! (`[[../assets/photo.png]]`, maybe after headline stars or a list bullet) is
//! drawn as the image while the caret is elsewhere (see `tables::View`). A link
//! to a video (`[[https://www.youtube.com/watch?v=…]]`, Vimeo, Dailymotion, Twitch,
//! PeerTube) is drawn the same way, as its thumbnail.
//!
//! Its size is read as Emacs and Logseq write it: `#+ATTR_ORG: :width 300` on
//! the line above (org-mode), or `{:height 200, :width 300}` after the link
//! (Logseq, which adds one at each resize: the last one counts). The first wins.
//! In a Markdown page, an image is written `![texte](../assets/photo.png)`, or
//! as Obsidian does: `![[photo.png]]`, its size after a `|` (`![[photo.png|300]]`,
//! `![texte|300x200](photo.png)`).

use crate::assets::{has_extension, EXTENSIONS, VIDEOS};
use crate::links::link_at;
use crate::org::line_bounds;

mod size;
pub use size::*;

/// A line of the page that is an image.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageLine {
    /// Chars before the link: indentation, headline stars or list bullet.
    pub prefix: usize,
    /// Chars up to the end of the link (`]]`).
    pub link_end: usize,
    /// Where the link points, without `file:`.
    pub target: String,
    /// Size given after the link (Logseq), in px.
    pub width: Option<f64>,
    pub height: Option<f64>,
    /// Not a link but Logseq's `{{video url}}` macro: read, but to be replaced
    /// by a plain link, which other tools read.
    pub logseq_macro: bool,
}

/// A width given by `#+ATTR_ORG:`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Width {
    Px(f64),
    /// A part of the width of the text (`50%`, `0.5`).
    Part(f64),
}

/// Whether a link target is an image file (by its extension).
pub fn is_image(target: &str) -> bool {
    has_extension(target, EXTENSIONS)
}

/// Whether a link target is a video file played in the page (`.webm`, `.mp4`, `.ogv`).
pub fn is_video_file(target: &str) -> bool {
    !target.contains("://") && has_extension(target, VIDEOS)
}

/// The id of a YouTube video a link points to (`youtube.com/watch?v=ID`,
/// `youtu.be/ID`, `/shorts/ID`, `/embed/ID`, `/live/ID`).
pub fn youtube_id(target: &str) -> Option<String> {
    let rest = target.split_once("://").map_or(target, |(_, r)| r);
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let host = host.strip_prefix("www.").or_else(|| host.strip_prefix("m.")).or_else(|| host.strip_prefix("music.")).unwrap_or(host);
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let id = match host {
        "youtu.be" => path.split('/').next(),
        "youtube.com" | "youtube-nocookie.com" => match path.split_once('/') {
            Some(("shorts" | "embed" | "live" | "v", id)) => id.split('/').next(),
            _ if path == "watch" => query.split('&').find_map(|kv| kv.strip_prefix("v=")),
            _ => None,
        },
        _ => None,
    }?;
    let id = id.split('#').next().unwrap_or(id);
    (id.len() == 11 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')).then(|| id.to_string())
}

/// The thumbnail of the YouTube video `id` (320 x 180, without black bars).
pub fn youtube_thumbnail(id: &str) -> String {
    format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg")
}

/// A video site whose links are drawn as a thumbnail, and played in the app when
/// the settings allow it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    YouTube,
    Vimeo,
    Dailymotion,
    Twitch,
    PeerTube,
}

impl Platform {
    pub fn name(self) -> &'static str {
        match self {
            Platform::YouTube => "YouTube",
            Platform::Vimeo => "Vimeo",
            Platform::Dailymotion => "Dailymotion",
            Platform::Twitch => "Twitch",
            Platform::PeerTube => "PeerTube",
        }
    }
}

/// A video a link points to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Video {
    pub platform: Platform,
    /// The video on its site: YouTube's 11 chars, Vimeo's number, Twitch's
    /// `v123` (a past broadcast) or `clip:Slug`.
    pub id: String,
    /// Vimeo: the hash of an unlisted video. PeerTube: the instance.
    extra: Option<String>,
}

impl Video {
    /// The image drawn for the video: its thumbnail, or a card with the site's name
    /// for the sites that don't give one by its address.
    pub fn thumbnail(&self) -> String {
        match self.platform {
            Platform::YouTube => youtube_thumbnail(&self.id),
            Platform::Dailymotion => format!("https://www.dailymotion.com/thumbnail/video/{}", self.id),
            p => card(p.name()),
        }
    }

    /// The address of the site's player for the video, to show in a frame; `parent`
    /// is the host of the app's page (Twitch asks it).
    pub fn embed_url(&self, parent: &str) -> String {
        let id = &self.id;
        match self.platform {
            Platform::YouTube => format!("https://www.youtube-nocookie.com/embed/{id}?autoplay=1&rel=0"),
            Platform::Vimeo => match &self.extra {
                Some(h) => format!("https://player.vimeo.com/video/{id}?h={h}&autoplay=1"),
                None => format!("https://player.vimeo.com/video/{id}?autoplay=1"),
            },
            Platform::Dailymotion => format!("https://www.dailymotion.com/embed/video/{id}?autoplay=1"),
            Platform::Twitch => match id.strip_prefix("clip:") {
                Some(clip) => format!("https://clips.twitch.tv/embed?clip={clip}&parent={parent}&autoplay=true"),
                None => format!("https://player.twitch.tv/?video={id}&parent={parent}&autoplay=true"),
            },
            Platform::PeerTube => format!("https://{}/videos/embed/{id}?autoplay=1", self.extra.as_deref().unwrap_or_default()),
        }
    }
}

/// A 320 x 180 card with `name` at the bottom, as an image (`data:` URL).
fn card(name: &str) -> String {
    let svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='320' height='180'>\
         <rect width='320' height='180' fill='#24242b'/>\
         <text x='160' y='156' fill='#d8d8de' font-family='sans-serif' font-size='17' text-anchor='middle'>{name}</text></svg>"
    );
    // Encoded: the URL goes in an attribute written with `'`
    let mut url = String::from("data:image/svg+xml,");
    for c in svg.chars() {
        match c {
            '#' => url.push_str("%23"),
            '<' => url.push_str("%3C"),
            '>' => url.push_str("%3E"),
            '\'' => url.push_str("%27"),
            '"' => url.push_str("%22"),
            ' ' => url.push_str("%20"),
            c => url.push(c),
        }
    }
    url
}

/// Whether the image `target` is an Excalidraw drawing (`.excalidraw.svg`, `.excalidraw.png`).
pub fn is_excalidraw(target: &str) -> bool {
    let t = target.to_ascii_lowercase();
    t.ends_with(".excalidraw.svg") || t.ends_with(".excalidraw.png")
}

/// The video a link points to, on YouTube, Vimeo, Dailymotion, Twitch (a past
/// broadcast or a clip) or a PeerTube instance.
pub fn video(target: &str) -> Option<Video> {
    if let Some(id) = youtube_id(target) {
        return Some(Video { platform: Platform::YouTube, id, extra: None });
    }
    let rest = target.split_once("://").map_or(target, |(_, r)| r);
    let rest = rest.split('#').next().unwrap_or(rest);
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let host = host.to_ascii_lowercase();
    let short = host.strip_prefix("www.").unwrap_or(&host);
    let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    let word = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    let make = |platform, id: &str, extra: Option<String>| Some(Video { platform, id: id.to_string(), extra });
    match short {
        // vimeo.com/123, vimeo.com/123/hash, vimeo.com/channels/x/123, player.vimeo.com/video/123?h=hash
        "vimeo.com" | "player.vimeo.com" => {
            let i = segments.iter().position(|s| digits(s))?;
            let hash = segments.get(i + 1).filter(|h| h.chars().all(|c| c.is_ascii_hexdigit()) && !h.is_empty()).map(|h| h.to_string())
                .or_else(|| query.split('&').find_map(|kv| kv.strip_prefix("h=")).filter(|h| word(h)).map(String::from));
            make(Platform::Vimeo, segments[i], hash)
        }
        // dailymotion.com/video/x8abc, dailymotion.com/embed/video/x8abc, dai.ly/x8abc
        "dailymotion.com" | "dai.ly" => {
            let id = match segments.as_slice() {
                [id] if short == "dai.ly" => *id,
                ["video", id, ..] | ["embed", "video", id, ..] => *id,
                _ => return None,
            };
            // Old addresses: `x8abc_the-title`
            let id = id.split('_').next().unwrap_or(id);
            word(id).then_some(())?;
            make(Platform::Dailymotion, id, None)
        }
        // twitch.tv/videos/123, twitch.tv/channel/clip/Slug, clips.twitch.tv/Slug
        "twitch.tv" | "m.twitch.tv" => match segments.as_slice() {
            ["videos", id] if digits(id) => make(Platform::Twitch, &format!("v{id}"), None),
            [_, "clip", slug] if word(slug) => make(Platform::Twitch, &format!("clip:{slug}"), None),
            _ => None,
        },
        "clips.twitch.tv" => match segments.as_slice() {
            [slug] if word(slug) && *slug != "embed" => make(Platform::Twitch, &format!("clip:{slug}"), None),
            _ => None,
        },
        // PeerTube, any instance: /w/<short uuid>, /videos/watch/<uuid>, /videos/embed/<id>
        _ => {
            let id = match segments.as_slice() {
                ["w", id] if id.len() == 22 || id.len() == 36 => *id,
                ["videos", "watch" | "embed", id] if id.len() == 22 || id.len() == 36 => *id,
                _ => return None,
            };
            (word(id) && host.contains('.')).then(|| Video { platform: Platform::PeerTube, id: id.to_string(), extra: Some(host.clone()) })
        }
    }
}

/// The image of a line, when the line holds only that: a link with no description to an
/// image or a YouTube video, maybe after headline stars or a list bullet, maybe
/// followed by Logseq sizes.
pub fn parse(line: &[char]) -> Option<ImageLine> {
    let mut i = 0;
    let mark = crate::motion::heading_mark();
    let stars = line.iter().take_while(|&&c| c == mark).count();
    if stars > 0 && line.get(stars) == Some(&' ') {
        i = stars + 1;
    } else {
        i += line.iter().take_while(|c| c.is_whitespace()).count();
        let bullet = matches!(line.get(i), Some('-' | '+')) || (mark == '#' && line.get(i) == Some(&'*'));
        if bullet && line.get(i + 1) == Some(&' ') { i += 2; }
    }
    let prefix = i;
    let (mut width, mut height) = (None, None);
    let (target, link_end, logseq_macro) = if line.get(i..i + 2) == Some(&['{', '{'][..]) {
        let (target, end) = video_macro(&line[i..])?;
        (target, i + end, true)
    } else if line.get(i..i + 3) == Some(&['!', '[', '['][..]) {
        // Obsidian: `![[cible]]`, `![[cible|300]]`
        let close = (i + 3..line.len().saturating_sub(1)).find(|&j| line[j] == ']' && line[j + 1] == ']')?;
        let inner: String = line[i + 3..close].iter().collect();
        let (target, size) = inner.split_once('|').unwrap_or((&inner, ""));
        let target = target.trim().to_string();
        if target.is_empty() || !(is_image(&target) || is_video_file(&target)) { return None; }
        (width, height) = obsidian_size(size);
        (target, close + 2, false)
    } else if line.get(i..i + 2) == Some(&['!', '['][..]) {
        // Markdown: `![texte](cible)`, `![texte](<cible>)`; `![texte|300](cible)` (Obsidian)
        let (target, end) = markdown_image(&line[i..])?;
        let alt: String = line[i + 2..].iter().take_while(|&&c| c != ']').collect();
        (width, height) = alt.rsplit_once('|').map_or((None, None), |(_, s)| obsidian_size(s));
        (target, i + end, false)
    } else {
        let link = link_at(line, i).filter(|l| l.description.is_none())?;
        let inner = link.target(line);
        let target = inner.strip_prefix("file:").unwrap_or(&inner).to_string();
        if target.is_empty() || !(is_image(&target) || is_video_file(&target) || video(&target).is_some()) { return None; }
        (target, link.end, false)
    };
    let mut j = link_end;
    loop {
        while line.get(j).is_some_and(|c| c.is_whitespace()) { j += 1; }
        match line.get(j) {
            None => break,
            Some('{') => {
                let end = (j..line.len()).find(|&k| line[k] == '}')?;
                let map: String = line[j + 1..end].iter().collect();
                for entry in map.split(',') {
                    let mut kv = entry.split_whitespace();
                    let value = |v: Option<&str>| v.and_then(|v| v.parse::<f64>().ok()).filter(|v| *v > 0.0);
                    match kv.next() {
                        Some(":width") => width = value(kv.next()).or(width),
                        Some(":height") => height = value(kv.next()).or(height),
                        _ => {}
                    }
                }
                j = end + 1;
            }
            Some(_) => return None,
        }
    }
    Some(ImageLine { prefix, link_end, target, width, height, logseq_macro })
}

/// An Obsidian size, after the `|`: `300` (the width), `300x200`.
pub(crate) fn obsidian_size(s: &str) -> (Option<f64>, Option<f64>) {
    let px = |v: &str| v.trim().parse::<f64>().ok().filter(|v| *v > 0.0);
    match s.split_once('x') {
        Some((w, h)) => match (px(w), px(h)) { (Some(w), Some(h)) => (Some(w), Some(h)), _ => (None, None) },
        None => (px(s), None),
    }
}

/// The Markdown image `![texte](cible)` at the start of `chars`, of an image or
/// a YouTube video: its target (`%20` decoded), and the chars it takes.
fn markdown_image(chars: &[char]) -> Option<(String, usize)> {
    crate::links::markdown_target(chars, 1)
        .filter(|(t, _)| !t.is_empty() && (is_image(t) || is_video_file(t) || video(t).is_some()))
}

/// Logseq's `{{video url}}` (or `{{youtube url}}`) macro at the start of `chars`,
/// for a YouTube video: its url, and the chars it takes.
fn video_macro(chars: &[char]) -> Option<(String, usize)> {
    let close = (2..chars.len().saturating_sub(1)).find(|&j| chars[j] == '}' && chars[j + 1] == '}')?;
    let inner: String = chars[2..close].iter().collect();
    let (name, url) = inner.trim().split_once(char::is_whitespace)?;
    let url = url.trim();
    (matches!(name, "video" | "youtube") && video(url).is_some()).then(|| (url.to_string(), close + 2))
}

/// The edit turning Logseq's `{{video url}}` macro of the line at page position
/// `at` into the link `[[url]]`: the page range to replace and its new text.
pub fn macro_to_link(content: &str, at: usize) -> Option<(usize, usize, String)> {
    let chars: Vec<char> = content.chars().collect();
    let at = at.min(chars.len());
    let (start, end) = line_bounds(&chars, at);
    let image = parse(&chars[start..end]).filter(|i| i.logseq_macro)?;
    Some((start + image.prefix, start + image.link_end, format!("[[{}]]", image.target)))
}

/// Path of the file a link `target` of the page at `page` points to: relative
/// targets are read from the page's folder (`..` and `.` resolved).
pub fn resolve(page: &str, target: &str) -> String {
    if target.starts_with('/') || target.starts_with("~/") || target.contains("://") { return target.to_string(); }
    let mut parts: Vec<&str> = page.split('/').collect();
    parts.pop();
    for part in target.split('/') {
        match part {
            "." | "" => {}
            ".." => { if parts.len() > 1 { parts.pop(); } }
            p => parts.push(p),
        }
    }
    parts.join("/")
}

/// Where the image lines `block` go for the caret at `p`: in place of the
/// caret's line when it is blank, else after it. `(from, to, text)` to splice;
/// a newline ends the text at the end of the page.
pub fn lines_at(chars: &[char], p: usize, block: &str) -> (usize, usize, String) {
    let (ls, le) = line_bounds(chars, p.min(chars.len()));
    let last = if le == chars.len() { "\n" } else { "" };
    if chars[ls..le].iter().all(|c| c.is_whitespace()) { (ls, le, format!("{block}{last}")) } else { (le, le, format!("\n{block}{last}")) }
}

#[cfg(test)]
mod tests;
