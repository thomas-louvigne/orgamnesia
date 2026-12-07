//! What a page keeps of the template applied to it: its name (`#+TEMPLATE: Tag`,
//! `template: Tag` in a Markdown front matter), and the block of links that
//! `{{links}}` became, delimited so that it can be brought up to date; a block
//! can list instead what a tag search finds (`#+BEGIN: links :tags "a+b"`).

use crate::Format;

const ORG_KEY: &str = "#+template:";
const ORG_BEGIN: &str = "#+BEGIN: links";
const ORG_END: &str = "#+END:";
const MD_BEGIN: &str = "<!-- links -->";
const MD_END: &str = "<!-- /links -->";

/// `text` marked as made from the template `name`: `#+TEMPLATE: name` after the
/// keywords at its top (in place of one there), or `template: name` in its front matter.
pub fn mark(text: &str, name: &str, format: Format) -> String {
    if format == Format::Markdown { return crate::frontmatter::set(text, "template", name); }
    let mut lines: Vec<String> = text.split('\n').map(String::from).collect();
    let line = format!("#+TEMPLATE: {name}");
    match lines.iter().position(|l| is_key(l)) {
        Some(i) => lines[i] = line,
        None => {
            let at = lines.iter().take_while(|l| l.trim_start().starts_with("#+")).count();
            lines.insert(at, line);
        }
    }
    lines.join("\n")
}

fn is_key(line: &str) -> bool {
    line.trim_start().get(..ORG_KEY.len()).is_some_and(|h| h.eq_ignore_ascii_case(ORG_KEY))
}

/// The template the page `text` is marked as made from (see `mark`).
pub fn marked(text: &str, format: Format) -> Option<String> {
    if format == Format::Markdown { return crate::frontmatter::get(text, "template"); }
    text.lines().find(|l| is_key(l))
        .map(|l| l.trim_start()[ORG_KEY.len()..].trim().to_string())
        .filter(|n| !n.is_empty())
}

/// The links to the pages `names`, one per line, in their block.
pub fn links_block(names: &[String], format: Format) -> String {
    let (begin, end) = delimiters(format);
    format!("{begin}\n{}{end}\n", crate::format::links_list(names))
}

fn delimiters(format: Format) -> (&'static str, &'static str) {
    match format { Format::Org => (ORG_BEGIN, ORG_END), Format::Markdown => (MD_BEGIN, MD_END) }
}

/// `text` with `{{links}}` (or `{{liens}}`) replaced by the block of links to `names`.
pub fn with_links(text: &str, names: &[String], format: Format) -> String {
    let block = links_block(names, format);
    let block = block.trim_end_matches('\n');
    text.replace("{{links}}", block).replace("{{liens}}", block)
}

/// Whether the page `text` holds a block of links (that `refresh_links` updates).
pub fn has_links(text: &str, format: Format) -> bool {
    !link_blocks(text, format).is_empty()
}

/// What each block of links of the page lists, in order: `None` for the pages
/// pointing to it (`#+BEGIN: links`), `Some(query)` for the pages and headlines a
/// tag search finds (`#+BEGIN: links :tags "a+b"`, `<!-- links tags="a+b" -->`).
pub fn link_blocks(text: &str, format: Format) -> Vec<Option<String>> {
    blocks(text, format).into_iter().map(|(_, _, query)| query).collect()
}

/// The blocks of links: the lines of their begin and end, and their tag search.
fn blocks(text: &str, format: Format) -> Vec<(usize, usize, Option<String>)> {
    let (_, end) = delimiters(format);
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        if let Some(query) = block_start(lines[i], format)
            && let Some(n) = lines[i + 1..].iter().position(|l| l.trim().eq_ignore_ascii_case(end))
        {
            out.push((i, i + 1 + n, query));
            i += n + 2;
        } else {
            i += 1;
        }
    }
    out
}

/// The line starting a block of links: `Some(None)` without a tag search,
/// `Some(Some(query))` with one.
fn block_start(line: &str, format: Format) -> Option<Option<String>> {
    let line = line.trim();
    let rest = match format {
        Format::Org => {
            let head = line.get(..ORG_BEGIN.len())?;
            if !head.eq_ignore_ascii_case(ORG_BEGIN) { return None; }
            &line[ORG_BEGIN.len()..]
        }
        Format::Markdown => line.strip_prefix("<!--")?.strip_suffix("-->")?.trim().strip_prefix("links")?,
    };
    if !(rest.is_empty() || rest.starts_with(char::is_whitespace)) { return None; }
    let rest = rest.trim();
    if rest.is_empty() { return Some(None); }
    // `:tags "a+b"` (org-mode), `tags="a+b"` (Markdown); quotes optional
    let value = rest.strip_prefix(":tags").or_else(|| rest.strip_prefix("tags").map(|r| r.trim_start().trim_start_matches('=')))?;
    let value = value.trim().trim_matches('"').trim();
    Some((!value.is_empty()).then(|| value.to_string()))
}

/// `text` with each of its blocks of links listing what `list` gives for its tag
/// search (`None`: the pages pointing to the page); `None` when it holds no block,
/// or they are up to date.
pub fn refresh_links(text: &str, format: Format, list: impl Fn(Option<&str>) -> Vec<String>) -> Option<String> {
    let mut lines: Vec<String> = text.split('\n').map(String::from).collect();
    let mut changed = false;
    // From the last block, so the lines of those above stay where they are
    for (a, b, query) in blocks(text, format).into_iter().rev() {
        let new: Vec<String> = crate::format::links_list(&list(query.as_deref())).lines().map(String::from).collect();
        if lines[a + 1..b] != new[..] {
            lines.splice(a + 1..b, new);
            changed = true;
        }
    }
    changed.then(|| lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mark_and_read_the_template() {
        let org = mark("#+TITLE: rust\n#+FILETAGS: :a:\n\n* X", "Tag", Format::Org);
        assert_eq!(org, "#+TITLE: rust\n#+FILETAGS: :a:\n#+TEMPLATE: Tag\n\n* X");
        assert_eq!(marked(&org, Format::Org).as_deref(), Some("Tag"));
        assert_eq!(mark(&org, "Projet", Format::Org), "#+TITLE: rust\n#+FILETAGS: :a:\n#+TEMPLATE: Projet\n\n* X");
        assert_eq!(mark("* X", "Tag", Format::Org), "#+TEMPLATE: Tag\n* X");
        let md = mark("---\ntitle: rust\n---\n# X", "Tag", Format::Markdown);
        assert_eq!(marked(&md, Format::Markdown).as_deref(), Some("Tag"));
        assert_eq!(marked("* X", Format::Org), None);
    }

    #[test]
    fn links_block_brought_up_to_date() {
        let ab = |q: Option<&str>| -> Vec<String> { match q { None => vec!["A".into(), "B".into()], Some(q) => vec![format!("T {q}")] } };
        let page = format!("* Pages liées\n{}* Notes\nà moi\n", links_block(&["A".into()], Format::Org));
        assert!(has_links(&page, Format::Org));
        let new = refresh_links(&page, Format::Org, ab).unwrap();
        assert_eq!(new, "* Pages liées\n#+BEGIN: links\n- [[A]]\n- [[B]]\n#+END:\n* Notes\nà moi\n");
        assert_eq!(refresh_links(&new, Format::Org, ab), None);
        assert_eq!(refresh_links(&new, Format::Org, |_| vec![]).unwrap(), "* Pages liées\n#+BEGIN: links\n#+END:\n* Notes\nà moi\n");
        let md = with_links("# Liées\n{{links}}\n", &["A".into()], Format::Markdown);
        assert_eq!(md, "# Liées\n<!-- links -->\n- [[A]]\n<!-- /links -->\n");
        assert!(refresh_links(&md, Format::Markdown, |_| vec![]).is_some());
        assert_eq!(refresh_links("rien", Format::Org, ab), None);
    }

    #[test]
    fn blocks_with_a_tag_search() {
        let page = "#+BEGIN: links\n#+END:\n* Techno\n#+begin: links :tags \"open-source+logiciel\"\nvieux\n#+END:\n#+BEGIN: linksx\n#+END:\n";
        assert_eq!(link_blocks(page, Format::Org), vec![None, Some("open-source+logiciel".to_string())]);
        let ab = |q: Option<&str>| -> Vec<String> { match q { None => vec!["A".into()], Some(q) => vec![format!("{q}::*T")] } };
        assert_eq!(refresh_links(page, Format::Org, ab).unwrap(),
            "#+BEGIN: links\n- [[A]]\n#+END:\n* Techno\n#+begin: links :tags \"open-source+logiciel\"\n- [[open-source+logiciel::*T]]\n#+END:\n#+BEGIN: linksx\n#+END:\n");
        let md = "<!-- links tags=\"a-b\" -->\n<!-- /links -->\n";
        assert_eq!(link_blocks(md, Format::Markdown), vec![Some("a-b".to_string())]);
        assert_eq!(link_blocks("#+BEGIN: links :tags\n#+END:", Format::Org), vec![None]);
    }
}
