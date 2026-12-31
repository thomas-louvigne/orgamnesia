use super::*;
use crate::{agenda::apply, complete::{accepted_page, Kind as Typed}, pages::Resolver, FileEntry};

fn c(s: &str) -> Vec<char> { s.chars().collect() }

fn project() -> Vec<FileEntry> {
    [("Dragon", "/p/pages/Jeux/Dragon.org"), ("Notes", "/p/pages/Notes.org"), ("Fiche", "/p/pages/Fiche.md")]
        .map(|(name, path)| FileEntry { name: name.into(), path: path.into(), ..Default::default() }).to_vec()
}

fn writer<'r, 'a>(style: LinkStyle, includes: IncludeStyle, from: &'r str, r: &'r Resolver<'a>) -> Writer<'r, 'a> {
    Writer::new(style, from, r, "/p/pages", None).including(includes)
}

#[test]
fn includes_are_links_to_their_page() {
    let text = c("a\n  #+include: \"Jeux/Dragon.org::*Les ailes\" :only-contents t\n![[Dragon#Ailes]] [[Dragon#Ailes]]");
    let found = scan(&text, LinkSyntax::NONE);
    let targets: Vec<&str> = found.iter().map(|f| f.target.as_str()).collect();
    // `#` read in the include alone, without that syntax
    assert_eq!(targets, ["file:Jeux/Dragon.org::*Les ailes", "Dragon::*Ailes", "Dragon#Ailes"]);
    let page = |f: &Found| f.page.map(|(a, b)| text[a..b].iter().collect::<String>()).unwrap();
    assert_eq!((page(&found[0]), page(&found[1])), ("Jeux/Dragon.org".into(), "Dragon".into()));
    assert_eq!(include_at(&text, found[0].start + 3).as_deref(), Some("file:Jeux/Dragon.org::*Les ailes"));
    assert_eq!((include_at(&text, found[1].start).as_deref(), include_at(&text, found[2].start)), (Some("Dragon::*Ailes"), None));
    for other in ["#+INCLUDE: \"a.py\" src python", "x #+INCLUDE: \"A.org\"", "#+INCLUDE: \"A.org", "#+INCLUDE:", "#+INCLUDE: \"/etc/a.org\""] {
        assert!(scan(&c(other), LinkSyntax::ALL).is_empty(), "{other}");
    }
}

#[test]
fn includes_written_as_the_settings_say() {
    let files = project();
    let r = Resolver::new(&files, false, Format::Org);
    let from = "/p/pages/Notes.org";
    let obsidian = "![[Dragon]]\n  ![[Dragon#Les ailes]]\n![[Absente]]\n![[Fiche]]\n![[photo.png]]\nvoir ![[Dragon]]";
    let org = "#+INCLUDE: \"Jeux/Dragon.org\"\n  #+INCLUDE: \"Jeux/Dragon.org::*Les ailes\"\n![[Absente]]\n![[Fiche]]\n![[photo.png]]\nvoir ![[Dragon]]";
    let to = |text: &str, style, includes| restyle(text, &writer(style, includes, from, &r)).map(|e| apply(text, &e));
    assert_eq!(to(obsidian, LinkStyle::Wiki, IncludeStyle::Org).as_deref(), Some(org));
    assert_eq!(to(org, LinkStyle::Wiki, IncludeStyle::Obsidian).as_deref(), Some(obsidian));
    assert!(to(org, LinkStyle::Wiki, IncludeStyle::Org).is_none() && to(obsidian, LinkStyle::Wiki, IncludeStyle::Obsidian).is_none());
    // Compatible with org-mode: the includes by file, not by id
    assert_eq!(to("![[Dragon]]", LinkStyle::File, IncludeStyle::Org).as_deref(), Some("#+INCLUDE: \"Jeux/Dragon.org\""));
    // Options Obsidian has not: kept
    assert!(to("#+INCLUDE: \"Jeux/Dragon.org\" :only-contents t", LinkStyle::Wiki, IncludeStyle::Obsidian).is_none());
}

#[test]
fn completing_an_include_writes_it() {
    let files = project();
    let r = Resolver::new(&files, false, Format::Org);
    let accept = |text: &str, includes, from: &str, kind, name: &str| {
        let caret = text.find('^').map(|b| text[..b].chars().count()).unwrap();
        let mut chars = c(&text.replace('^', ""));
        let start = caret - chars[..caret].iter().rev().take_while(|c| !matches!(c, '[' | ':' | '#')).count();
        let a = accepted_page(&chars, start, caret, kind, name, &writer(LinkStyle::Wiki, includes, from, &r));
        chars.splice(a.from..a.to, a.insert.chars());
        chars.insert(a.cursor, '^');
        chars.into_iter().collect::<String>()
    };
    let (org, md) = ("/p/pages/Notes.org", "/p/pages/Fiche.md");
    assert_eq!(accept("a\n![[dra^]]\nb", IncludeStyle::Org, org, Typed::Link, "Dragon"), "a\n#+INCLUDE: \"Jeux/Dragon.org\"^\nb");
    assert_eq!(accept("![[Dragon::*ai^", IncludeStyle::Org, org, Typed::Place, "*Ailes"), "#+INCLUDE: \"Jeux/Dragon.org::*Ailes\"^");
    assert_eq!(accept("![[Dragon#ai^]]", IncludeStyle::Org, org, Typed::HashPlace, "Ailes"), "#+INCLUDE: \"Jeux/Dragon.org::*Ailes\"^");
    assert_eq!(accept("![[dra^]]", IncludeStyle::Obsidian, org, Typed::Link, "Dragon"), "![[Dragon]]^");
    // In a Markdown page, or within a text
    assert_eq!(accept("![[dra^]]", IncludeStyle::Org, md, Typed::Link, "Dragon"), "![[Dragon]]^");
    assert_eq!(accept("voir ![[dra^]]", IncludeStyle::Org, org, Typed::Link, "Dragon"), "voir ![[Dragon]]^");
}

#[test]
fn a_page_converted_keeps_its_includes() {
    use crate::{convert::convert, Hashtags};
    let (org, md) = ("#+TITLE: T\nTexte\n#+INCLUDE: \"../Jeux/Dragon.org::*Ailes\"\n", "---\ntitle: T\n---\nTexte\n![[Jeux/Dragon#Ailes]]\n");
    let to = |text, from, to| convert(text, from, to, Hashtags::Dashes.into());
    assert_eq!(to(org, Format::Org, Format::Markdown), md);
    // Read as it is in an org-mode page
    assert_eq!(to(md, Format::Markdown, Format::Org), "#+TITLE: T\nTexte\n![[Jeux/Dragon#Ailes]]\n");
}
