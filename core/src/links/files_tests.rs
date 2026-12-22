use super::*;
use crate::{agenda::apply, pages::Resolver, FileEntry, Format};

fn page(name: &str, path: &str) -> FileEntry { FileEntry { name: name.into(), path: path.into(), ..Default::default() } }

fn project() -> Vec<FileEntry> {
    vec![page("Dragon", "/p/pages/Jeux/Dragon.org"), page("Notes", "/p/pages/Notes.org"), page("2026-12-22", "/p/journals/2026-12-22.org")]
}

fn writer<'r, 'a>(style: LinkStyle, from: &'r str, resolver: &'r Resolver<'a>) -> Writer<'r, 'a> {
    Writer { style, from, resolver, pages_root: "/p/pages" }
}

#[test]
fn a_file_link_to_a_page_is_a_page_link() {
    assert_eq!(page_file("file:../Jeux/Dragon.org::*Titre"), Some("../Jeux/Dragon.org"));
    assert_eq!(page_tail("file:./../Jeux/Dragon.org"), Some("Jeux/Dragon.org"));
    for other in ["file:photo.png", "file:/home/a.org", "file:~/a.org", "Dragon", "https://a.b/c.org"] {
        assert_eq!(page_file(other), None, "{other}");
    }
    assert!(is_page_target("file:Dragon.org::*Titre"));
    assert_eq!(file_target("file:Dragon.org"), None);
    assert_eq!(file_target("file:photo.png"), Some("photo.png"));
    assert_eq!(split("file:Dragon.org::*Titre"), ("file:Dragon.org", Some("*Titre")));
    // What renaming the page rewrites: its path
    let chars: Vec<char> = "[[file:Jeux/Dragon.org::*T][x]]".chars().collect();
    let f = &scan(&chars, LinkSyntax::NONE)[0];
    assert_eq!(f.page.map(|(a, b)| chars[a..b].iter().collect::<String>()), Some("Jeux/Dragon.org".into()));
}

#[test]
fn the_resolver_finds_the_page_of_a_file_link() {
    let files = project();
    let r = Resolver::new(&files, false, Format::Org);
    assert_eq!(r.resolve("file:Jeux/Dragon.org").map(|f| f.name.as_str()), Some("Dragon"));
    assert_eq!(r.resolve("file:../pages/Notes.org").map(|f| f.name.as_str()), Some("Notes"));
    assert_eq!(r.resolve("file:Dragon.md"), None);
    assert_eq!(r.pages_root("/p/"), "/p/pages");
}

#[test]
fn paths_relative_to_the_page() {
    assert_eq!(relative("/p/pages/Notes.org", "/p/pages/Jeux/Dragon.org"), "Jeux/Dragon.org");
    assert_eq!(relative("/p/pages/Jeux/Dragon.org", "/p/pages/Notes.org"), "../Notes.org");
    assert_eq!(relative("/p/journals/2026-12-22.org", "/p/pages/Jeux/Dragon.org"), "../pages/Jeux/Dragon.org");
    assert_eq!(relative("/p/pages/Jeux/A.org", "/p/pages/Jeux/Dragon.org"), "Dragon.org");
}

#[test]
fn links_written_in_each_style() {
    let files = project();
    let r = Resolver::new(&files, false, Format::Org);
    let org = writer(LinkStyle::Org, "/p/pages/Notes.org", &r);
    assert_eq!(org.link("Dragon", ""), "[[file:Jeux/Dragon.org][Dragon]]");
    assert_eq!(org.link("Dragon", "le dragon"), "[[file:Jeux/Dragon.org][le dragon]]");
    assert_eq!(org.target("Dragon", Some("*Titre")), "file:Jeux/Dragon.org::*Titre");
    // A page not made yet: in the pages folder
    assert_eq!(org.link("Idée neuve", ""), "[[file:Idée neuve.org][Idée neuve]]");
    assert_eq!(writer(LinkStyle::Org, "/p/journals/2026-12-22.org", &r).link("Notes", ""), "[[file:../pages/Notes.org][Notes]]");
    assert_eq!(org.targets(&["Dragon::*T".into(), "*Ici".into()]), ["file:Jeux/Dragon.org::*T", "*Ici"]);
    let wiki = writer(LinkStyle::Wiki, "/p/pages/Notes.org", &r);
    assert_eq!(wiki.link("Dragon", ""), "[[Dragon]]");
    // A Markdown page keeps its links
    assert_eq!(writer(LinkStyle::Org, "/p/pages/Note.md", &r).link("Dragon", ""), "[[Dragon]]");
    assert_eq!(crate::format::links_list(&["file:Jeux/Dragon.org".into(), "file:A.org::*Titre".into(), "B".into()]),
        "- [[file:Jeux/Dragon.org][Dragon]]\n- [[file:A.org::*Titre][Titre]]\n- [[B]]\n");
}

#[test]
fn the_links_of_a_page_turned_from_one_style_to_the_other() {
    let files = project();
    let r = Resolver::new(&files, false, Format::Org);
    let wiki = "[[Dragon]] [[Dragon::*Ailes][ailes]] [[Absente]] [[https://a.b]] [[*Ici]] [[Notes][Notes]]";
    let org = "[[file:Jeux/Dragon.org][Dragon]] [[file:Jeux/Dragon.org::*Ailes][ailes]] [[Absente]] [[https://a.b]] [[*Ici]] [[file:Notes.org][Notes]]";
    let to_org = restyle(wiki, &writer(LinkStyle::Org, "/p/pages/Notes.org", &r)).unwrap();
    assert_eq!(apply(wiki, &to_org), org);
    let to_wiki = restyle(org, &writer(LinkStyle::Wiki, "/p/pages/Notes.org", &r)).unwrap();
    assert_eq!(apply(org, &to_wiki), "[[Dragon]] [[Dragon::*Ailes][ailes]] [[Absente]] [[https://a.b]] [[*Ici]] [[Notes]]");
    assert!(restyle(org, &writer(LinkStyle::Org, "/p/pages/Notes.org", &r)).is_none());
    assert!(restyle(wiki, &writer(LinkStyle::Org, "/p/pages/Note.md", &r)).is_none());
}

#[test]
fn a_page_moved_keeps_its_file_links() {
    let text = "[[file:Notes.org][Notes]] [[file:Jeux/Dragon.org::*T]] [[Wiki]]";
    let moved = rebase(text, "/p/pages/Idée.org", "/p/pages/Jeux/Idée.org").unwrap();
    assert_eq!(moved, "[[file:../Notes.org][Notes]] [[file:Dragon.org::*T]] [[Wiki]]");
    assert!(rebase(text, "/p/pages/Idée.org", "/p/pages/Autre.org").is_none());
}

#[test]
fn completion_writes_the_file_link() {
    use crate::complete::{accepted_page, Kind};
    let files = project();
    let r = Resolver::new(&files, false, Format::Org);
    let w = writer(LinkStyle::Org, "/p/pages/Notes.org", &r);
    let accept = |text: &str, start, caret| {
        let mut chars: Vec<char> = text.chars().collect();
        let a = accepted_page(&chars, start, caret, Kind::Link, "Dragon", &w);
        chars.splice(a.from..a.to, a.insert.chars());
        (chars.into_iter().collect::<String>(), a.cursor)
    };
    assert_eq!(accept("[[dra", 2, 5).0, "[[file:Jeux/Dragon.org][Dragon]]");
    assert_eq!(accept("[[dra]] x", 2, 5), ("[[file:Jeux/Dragon.org][Dragon]] x".into(), 32));
    // Its text kept
    assert_eq!(accept("[[dra][le dragon]]", 2, 5).0, "[[file:Jeux/Dragon.org][le dragon]]");
}

#[test]
fn org_compatible_reads_only_what_org_mode_reads() {
    let mut p = crate::Settings::default().prefs();
    assert_eq!((p.link_style(), p.tags().hashtags), (LinkStyle::Wiki, crate::Hashtags::Dashes));
    p.org_compatible = true;
    p.org_links = LinkSyntax::ALL;
    p.org_tag_dashes = true;
    p.image_size_format = "logseq".into();
    let tags = p.tags();
    assert_eq!((tags.hashtags, tags.org.dashes, tags.org_links), (crate::Hashtags::Off, false, LinkSyntax::NONE));
    assert_eq!((p.link_style(), p.image_size()), (LinkStyle::Org, "org"));
    // The settings it covers kept, for when it is off
    assert!(p.org_tag_dashes && p.to_settings(vec![]).config.org_links == Some(LinkSyntax::ALL));
    assert!(p.orgzly_ignore);
    // Org-mode pages alone: the Markdown ones left aside
    p.default_format = Format::Markdown;
    p.ask_format = true;
    assert_eq!((p.page_format(), p.formats().single, p.asks_format()), (Format::Org, true, false));
    p.org_compatible = false;
    assert_eq!((p.page_format(), p.formats().single, p.asks_format()), (Format::Markdown, false, true));
}

#[test]
fn pages_orgzly_cannot_tell_apart() {
    let mut files = project();
    assert!(crate::pages::same_file_names(&files).is_empty());
    files.push(page("Dragon", "/p/pages/Dragon.org"));
    files.push(page("Dragon", "/p/pages/Dragon.md"));
    assert_eq!(crate::pages::same_file_names(&files), [["Dragon", "Dragon"]]);
    files[3].name = "Archives/dragon".into();
    files[3].path = "/p/pages/Archives/dragon.org".into();
    assert_eq!(crate::pages::same_file_names(&files), [["Dragon", "Archives/dragon"]]);
}
