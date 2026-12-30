//! The two formats a page can be written in, told by its extension: org-mode
//! (`.org`) and Markdown (`.md`).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    #[default]
    Org,
    Markdown,
}

impl Format {
    pub const ALL: [Format; 2] = [Format::Org, Format::Markdown];

    /// The extension of its files, without the dot.
    pub fn ext(self) -> &'static str {
        match self {
            Format::Org => "org",
            Format::Markdown => "md",
        }
    }

    /// The format of the extension `ext` (without the dot, any case).
    pub fn from_ext(ext: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.ext().eq_ignore_ascii_case(ext))
    }

    /// The format of the file `path`, from its extension.
    pub fn of_path(path: &str) -> Option<Self> {
        let file = crate::pages::file_name(path);
        let (_, ext) = file.rsplit_once('.')?;
        Self::from_ext(ext)
    }

    /// The format of the page `path`: from its extension, org-mode when it has
    /// none of a page.
    pub fn of_page(path: &str) -> Self {
        Self::of_path(path).unwrap_or_default()
    }

    /// As the settings write it: `org` or `markdown`.
    pub fn id(self) -> &'static str {
        match self {
            Format::Org => "org",
            Format::Markdown => "markdown",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.id() == id)
    }

    /// The character a headline starts with, once per level: `*` (org-mode) or `#`.
    pub fn heading_mark(self) -> char {
        match self {
            Format::Org => '*',
            Format::Markdown => '#',
        }
    }

    /// The level of the headline starting `line` (`** Titre`, `## Titre`), if it is
    /// one: its marks followed by a space, the end of the line or of the text.
    /// An org-mode line starting with `# ` is a comment, not a headline.
    pub fn heading_level(self, line: &[char]) -> Option<usize> {
        let mark = self.heading_mark();
        let n = line.iter().take_while(|&&c| c == mark).count();
        (n > 0 && matches!(line.get(n), Some(' ' | '\n') | None)).then_some(n)
    }

    /// `heading_level` of a line given as a string.
    pub fn heading_level_of(self, line: &str) -> Option<usize> {
        let mark = self.heading_mark();
        let n = line.chars().take_while(|&c| c == mark).count();
        (n > 0 && matches!(line.chars().nth(n), Some(' ' | '\n') | None)).then_some(n)
    }

    /// How much larger the headline `line` is drawn with `title_sizes`: by its level,
    /// less when it would not fit in `columns` (it must not wrap). `None` at the usual size.
    pub fn title_scale(self, line: &str, columns: usize) -> Option<f64> {
        let level = match self.heading_level_of(line)? { 1 => 1.5, 2 => 1.3, 3 => 1.15, _ => return None };
        // Ideograms and emoji take two columns
        let width: usize = line.chars().map(|c| if c as u32 >= 0x1100 { 2 } else { 1 }).sum();
        let scale = f64::min(level, columns as f64 / width as f64);
        (scale > 1.0).then_some(scale)
    }

    /// The lines of `text` (from 0) that are code, not prose: in Markdown, its
    /// front matter and fenced code blocks, where `# x` is no headline; none in org-mode.
    pub fn code_lines(self, text: &str) -> std::collections::HashSet<usize> {
        if self == Format::Org { return Default::default(); }
        crate::highlight::code_lines(&text.split('\n').collect::<Vec<_>>(), text).into_keys().collect()
    }

    /// The title written in the page `text`: its `#+TITLE:` (org-mode), or the
    /// `title:` of its front matter (Markdown).
    pub fn title(self, text: &str) -> Option<String> {
        match self {
            Format::Org => crate::org::title(text),
            Format::Markdown => crate::frontmatter::title(text),
        }
    }

    /// `text` with its title set to `title` (see `title`).
    pub fn set_title(self, text: &str, title: &str) -> String {
        match self {
            Format::Org => crate::org::set_title(text, title),
            Format::Markdown => crate::frontmatter::set_title(text, title),
        }
    }

    /// `text` with the page tag `tag` added: in its `#+FILETAGS:` (org-mode) or
    /// the `tags:` of its front matter (Markdown). `None` when the page has it.
    pub fn add_page_tag(self, text: &str, tag: &str) -> Option<String> {
        match self {
            Format::Org => crate::org::add_filetag(text, tag),
            Format::Markdown => crate::frontmatter::add_tag(text, tag),
        }
    }

    /// The page tags of its front matter (Markdown); none in org-mode, whose
    /// `#+FILETAGS:` are read with the lines of the page.
    pub fn front_tags(self, text: &str) -> Vec<String> {
        match self {
            Format::Org => Vec::new(),
            Format::Markdown => crate::frontmatter::tags(text),
        }
    }

    /// The first line of a new page called `name`: its title as a headline.
    pub fn title_line(self, name: &str) -> String {
        format!("{} {name}\n", self.heading_mark())
    }
}

/// A list of links to the pages `names`, one per line: what a new page named like
/// a tag is offered (the pages pointing to it), in either format.
pub fn links_list(names: &[String]) -> String {
    names.iter().map(|n| match crate::links::file_link_text(n) {
        Some(text) => format!("- [[{n}][{text}]]\n"),
        None => format!("- [[{n}]]\n"),
    }).collect()
}

/// `name` without a page extension (`Note.md` → (`Note`, Markdown)), when it has one.
pub fn split_ext(name: &str) -> Option<(&str, Format)> {
    let (stem, ext) = name.rsplit_once('.')?;
    let format = Format::from_ext(ext)?;
    (!stem.trim().is_empty()).then_some((stem, format))
}

/// Which files are pages, and which one `[[Note]]` leads to when there are both
/// `Note.org` and `Note.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Formats {
    /// The format of new pages, preferred between two pages of the same name.
    pub default: Format,
    /// Only the pages of `default` are read; the others are left aside.
    pub single: bool,
}

impl Formats {
    pub fn accepts(self, format: Format) -> bool {
        !self.single || format == self.default
    }

    /// Those read.
    pub fn all(self) -> Vec<Format> {
        Format::ALL.into_iter().filter(|f| self.accepts(*f)).collect()
    }

    /// Whether the file `path` is a page.
    pub fn accepts_path(self, path: &str) -> bool {
        Format::of_path(path).is_some_and(|f| self.accepts(f))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_list_one_per_line() {
        assert_eq!(links_list(&["A".into(), "Jeux/B".into()]), "- [[A]]\n- [[Jeux/B]]\n");
        assert_eq!(links_list(&[]), "");
    }

    #[test]
    fn ids_and_headlines() {
        for f in Format::ALL { assert_eq!(Format::from_id(f.id()), Some(f)); }
        assert_eq!(Format::from_id("txt"), None);
        assert_eq!(Format::of_page("/p/Note"), Format::Org);
        assert_eq!(Format::of_page("/p/Note.md"), Format::Markdown);
        assert_eq!(Format::Org.heading_level_of("** Titre"), Some(2));
        assert_eq!(Format::Org.heading_level_of("**gras**"), None);
        assert_eq!(Format::Markdown.heading_level_of("#"), Some(1));
        assert_eq!(Format::Org.heading_level_of("# commentaire"), None);
        assert_eq!(Format::Markdown.title_line("Note"), "# Note\n");
    }

    #[test]
    fn titles_and_page_tags_per_format() {
        let md = Format::Markdown.set_title("texte\n", "Titre");
        assert_eq!(Format::Markdown.title(&md).as_deref(), Some("Titre"));
        let org = Format::Org.set_title("texte\n", "Titre");
        assert_eq!(Format::Org.title(&org).as_deref(), Some("Titre"));
        let md = Format::Markdown.add_page_tag(&md, "projet").expect("added");
        assert_eq!(Format::Markdown.front_tags(&md), ["projet"]);
        assert!(Format::Markdown.add_page_tag(&md, "projet").is_none());
        assert!(Format::Org.front_tags("#+FILETAGS: :projet:\n").is_empty());
        assert!(Format::Org.add_page_tag("* T\n", "projet").is_some_and(|t| t.contains("projet")));
    }

    #[test]
    fn formats_of_files() {
        assert_eq!(Format::of_path("/a/b/Note.md"), Some(Format::Markdown));
        assert_eq!(Format::of_path("C:\\x\\Note.ORG"), Some(Format::Org));
        assert_eq!(Format::of_path("/a/b.md/Note"), None);
        assert_eq!(Format::of_path("notes.txt"), None);
        assert_eq!(split_ext("Note.md"), Some(("Note", Format::Markdown)));
        assert_eq!(split_ext("v1.2"), None);
        assert_eq!(split_ext(".md"), None);
        let c = |s: &str| s.chars().collect::<Vec<char>>();
        assert_eq!(Format::Markdown.heading_level(&c("## Titre")), Some(2));
        assert_eq!(Format::Markdown.heading_level(&c("#tag")), None);
        assert_eq!(Format::Org.heading_level(&c("# commentaire")), None);
        assert_eq!(Format::Org.heading_level_of("*** x"), Some(3));
        assert_eq!(Format::Org.heading_level_of("*gras*"), None);
    }

    #[test]
    fn titles_are_larger_by_level() {
        let org = |l: &str| Format::Org.title_scale(l, 80);
        assert_eq!([org("* A"), org("** A"), org("*** A"), org("**** A"), org("texte")], [Some(1.5), Some(1.3), Some(1.15), None, None]);
        assert_eq!(Format::Markdown.title_scale("## A", 80), Some(1.3));
        // Less when it would wrap, the usual size when it already does
        assert_eq!(Format::Org.title_scale("* 34567890", 12), Some(1.2));
        assert_eq!(Format::Org.title_scale("* 34567890", 10), None);
    }

    #[test]
    fn markdown_code_has_no_headlines() {
        let md = "---\n# yaml\n---\n# A\n```bash\n# TODO pas une tâche\necho <2026-12-09 Wed>\n```\n# B\n";
        let f = Format::Markdown;
        let kw = crate::TodoKeywords::parse("TODO | DONE");
        assert_eq!(crate::links::headlines(md, None, f), ["A", "B"]);
        assert!(crate::todo::headlines(md, &kw, f).is_empty());
        assert!(crate::agenda::entries(md, Some(&kw), f).is_empty());
        // The section of `A` goes over the code block, to `B`
        assert_eq!(crate::links::section_end(md, 15, f), md[..md.find("\n# B").unwrap()].chars().count());
        assert!(Format::Org.code_lines(md).is_empty());
    }

    #[test]
    fn one_format_only() {
        let f = Formats { default: Format::Markdown, single: true };
        assert!(f.accepts_path("a.md") && !f.accepts_path("a.org"));
        let f = Formats { single: false, ..f };
        assert!(f.accepts_path("a.md") && f.accepts_path("a.org") && !f.accepts_path("a.txt"));
    }
}
