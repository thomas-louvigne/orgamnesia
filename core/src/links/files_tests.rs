use super::*;
use crate::{agenda::apply, pages::Resolver, FileEntry, Format};

fn page(name: &str, path: &str) -> FileEntry { FileEntry { name: name.into(), path: path.into(), ..Default::default() } }

fn project() -> Vec<FileEntry> {
    let mut files = vec![page("Dragon", "/p/pages/Jeux/Dragon.org"), page("Notes", "/p/pages/Notes.org"), page("2026-12-22", "/p/journals/2026-12-22.org")];
    let id = |id: &str, heading: Option<&str>| PageId { id: id.into(), heading: heading.map(Into::into) };
    files[0].ids = vec![id("dragon", None), id("ailes", Some("** Ailes :a:"))];
    files[1].ids = vec![id("notes", None), id("ici", Some("* Ici"))];
    files
}

fn writer<'r, 'a>(style: LinkStyle, from: &'r str, resolver: &'r Resolver<'a>) -> Writer<'r, 'a> {
    Writer::new(style, from, resolver, "/p/pages", None)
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
    let org = writer(LinkStyle::Id, "/p/pages/Notes.org", &r);
    assert_eq!(org.link("Dragon", ""), "[[id:dragon][Dragon]]");
    assert_eq!(org.link("Dragon", "le dragon"), "[[id:dragon][le dragon]]");
    assert_eq!(org.target("Dragon", Some("*ailes")), "id:ailes");
    // A `<<cible>>` has no id: by the file
    assert_eq!(org.target("Dragon", Some("cible")), "file:Jeux/Dragon.org::cible");
    // A page not made yet: in the pages folder
    assert_eq!(org.link("Idée neuve", ""), "[[file:Idée neuve.org][Idée neuve]]");
    assert_eq!(writer(LinkStyle::Id, "/p/journals/2026-12-22.org", &r).link("Absente", ""), "[[file:../pages/Absente.org][Absente]]");
    assert_eq!(org.targets(&["Dragon::*Ailes".into(), "Dragon".into(), "*Ici".into()]), ["id:ailes][Ailes", "id:dragon][Dragon", "*Ici"]);
    assert!(org.anchors().is_empty());
    // No id yet: one to write, the same each time
    let org = writer(LinkStyle::Id, "/p/pages/Notes.org", &r);
    let target = org.target("Dragon", Some("*La  queue"));
    assert_eq!((target.starts_with("id:"), org.target("Dragon", Some("*La queue"))), (true, target.clone()));
    let anchors = org.anchors();
    assert_eq!(anchors, [Anchor { path: "/p/pages/Jeux/Dragon.org".into(), title: Some("La queue".into()), id: target[3..].into() }]);
    // By file: no id looked for nor asked
    let file = writer(LinkStyle::File, "/p/pages/Notes.org", &r);
    assert_eq!(file.link("Dragon", ""), "[[file:Jeux/Dragon.org][Dragon]]");
    assert_eq!(file.targets(&["Dragon::*Ailes".into()]), ["file:Jeux/Dragon.org::*Ailes"]);
    assert!(file.anchors().is_empty());
    let wiki = writer(LinkStyle::Wiki, "/p/pages/Notes.org", &r);
    assert_eq!(wiki.link("Dragon", ""), "[[Dragon]]");
    // A Markdown page keeps its links
    assert_eq!(writer(LinkStyle::Id, "/p/pages/Note.md", &r).link("Dragon", ""), "[[Dragon]]");
    assert_eq!(crate::format::links_list(&["file:Jeux/Dragon.org".into(), "file:A.org::*Titre".into(), "B".into()]),
        "- [[file:Jeux/Dragon.org][Dragon]]\n- [[file:A.org::*Titre][Titre]]\n- [[B]]\n");
}

#[test]
fn the_links_of_a_page_turned_from_one_style_to_the_other() {
    let files = project();
    let r = Resolver::new(&files, false, Format::Org);
    let wiki = "[[Dragon]] [[Dragon::*Ailes][les ailes]] [[Dragon::*Ailes]] [[Absente]] [[https://a.b]] [[*Ici]] [[Notes][Notes]] [[Dragon::*Non]]";
    let org = "[[id:dragon][Dragon]] [[id:ailes][les ailes]] [[id:ailes][Ailes]] [[Absente]] [[https://a.b]] [[id:ici][Ici]] [[id:notes][Notes]] [[Dragon::*Non]]";
    // The headline `Non` isn't in the page: by the file
    let exists = |_: &str, title: &str| title != "Non";
    let to_org = restyle(wiki, &writer(LinkStyle::Id, "/p/pages/Notes.org", &r).checking(&exists)).unwrap();
    assert_eq!(apply(wiki, &to_org), org.replace("[[Dragon::*Non]]", "[[file:Jeux/Dragon.org::*Non][Non]]"));
    let to_wiki = restyle(org, &writer(LinkStyle::Wiki, "/p/pages/Notes.org", &r)).unwrap();
    assert_eq!(apply(org, &to_wiki), wiki.replace("[[Notes][Notes]]", "[[Notes]]"));
    // The links by the file of before, both ways
    let file = "[[file:Jeux/Dragon.org::*Ailes][x]] [[file:Notes.org][Notes]]";
    let by_id = restyle(file, &writer(LinkStyle::Id, "/p/pages/Notes.org", &r)).unwrap();
    assert_eq!(apply(file, &by_id), "[[id:ailes][x]] [[id:notes][Notes]]");
    let by_name = restyle(file, &writer(LinkStyle::Wiki, "/p/pages/Notes.org", &r)).unwrap();
    assert_eq!(apply(file, &by_name), "[[Dragon::*Ailes][x]] [[Notes]]");
    // From ids to files, and nothing more to do then
    let ids = "[[id:dragon][Dragon]] [[id:ailes][x]] [[id:ici][Ici]] [[id:absent][?]]";
    let files_w = || writer(LinkStyle::File, "/p/pages/Notes.org", &r);
    let by_file = apply(ids, &restyle(ids, &files_w()).unwrap());
    assert_eq!(by_file, "[[file:Jeux/Dragon.org][Dragon]] [[file:Jeux/Dragon.org::*Ailes][x]] [[*Ici][Ici]] [[id:absent][?]]");
    assert!(restyle(&by_file, &files_w()).is_none());
    let org = org.replace(" [[Dragon::*Non]]", "");
    let org = org.as_str();
    assert!(restyle(org, &writer(LinkStyle::Id, "/p/pages/Notes.org", &r)).is_none());
    assert!(restyle(wiki, &writer(LinkStyle::Id, "/p/pages/Note.md", &r)).is_none());
}

#[test]
fn a_page_moved_keeps_its_file_links() {
    let text = "[[file:Notes.org][Notes]] [[file:Jeux/Dragon.org::*T]] [[Wiki]]";
    let moved = rebase(text, "/p/pages/Idée.org", "/p/pages/Jeux/Idée.org").unwrap();
    assert_eq!(moved, "[[file:../Notes.org][Notes]] [[file:Dragon.org::*T]] [[Wiki]]");
    assert!(rebase(text, "/p/pages/Idée.org", "/p/pages/Autre.org").is_none());
}

#[test]
fn completion_writes_the_link_by_id() {
    use crate::complete::{accepted_page, Kind};
    let files = project();
    let r = Resolver::new(&files, false, Format::Org);
    let w = writer(LinkStyle::Id, "/p/pages/Notes.org", &r);
    let accept_as = |text: &str, start, caret, kind, name: &str| {
        let mut chars: Vec<char> = text.chars().collect();
        let a = accepted_page(&chars, start, caret, kind, name, &w);
        chars.splice(a.from..a.to, a.insert.chars());
        (chars.into_iter().collect::<String>(), a.cursor)
    };
    let accept = |text: &str, start, caret| accept_as(text, start, caret, Kind::Link, "Dragon");
    assert_eq!(accept("[[dra", 2, 5).0, "[[id:dragon][Dragon]]");
    assert_eq!(accept("[[dra]] x", 2, 5), ("[[id:dragon][Dragon]] x".into(), 21));
    // Its text kept
    assert_eq!(accept("[[dra][le dragon]]", 2, 5).0, "[[id:dragon][le dragon]]");
    // A headline: the whole target written again; of the page itself, as typed
    assert_eq!(accept_as("x [[Dragon::*Ai", 12, 15, Kind::Place, "*Ailes"), ("x [[id:ailes][Ailes]]".into(), 21));
    assert_eq!(accept_as("[[Dragon::*Ai][les]]", 10, 13, Kind::Place, "*Ailes").0, "[[id:ailes][les]]");
    assert_eq!(accept_as("[[*Ic", 2, 5, Kind::Place, "*Ici").0, "[[*Ici]]");
}

#[test]
fn org_compatible_reads_only_what_org_mode_reads() {
    let mut p = crate::Settings::default().prefs();
    assert_eq!((p.link_style(), p.tags().hashtags), (LinkStyle::Wiki, crate::Hashtags::Dashes));
    p.org_compatible = true;
    p.org_links = LinkSyntax::ALL;
    p.org_tag_dashes = true;
    p.image_size_format = "logseq".into();
    p.include_format = "obsidian".into();
    let tags = p.tags();
    assert_eq!((tags.hashtags, tags.org.dashes, tags.org_links), (crate::Hashtags::Off, false, LinkSyntax::NONE));
    assert_eq!((p.link_style(), p.image_size()), (LinkStyle::Id, "org"));
    assert_eq!(p.include_style(), IncludeStyle::Org);
    // Without ids in the pages
    p.org_id_links = false;
    assert_eq!(p.link_style(), LinkStyle::File);
    // The settings it covers kept, for when it is off
    assert!(p.org_tag_dashes && p.to_settings(vec![]).config.org_links == Some(LinkSyntax::ALL));
    assert!(p.orgzly_ignore);
    // Org-mode pages alone: the Markdown ones left aside
    p.default_format = Format::Markdown;
    p.ask_format = true;
    assert_eq!((p.page_format(), p.formats().single, p.asks_format()), (Format::Org, true, false));
    p.org_compatible = false;
    assert_eq!(p.include_style(), IncludeStyle::Obsidian);
    assert_eq!((p.page_format(), p.formats().single, p.asks_format()), (Format::Markdown, false, true));
}

#[test]
fn folders_orgzly_may_not_read() {
    let mut files = project();
    files.push(page("Racine", "/p/Racine.org"));
    files.push(page("Autre", "/p/md/Autre.md"));
    assert_eq!(crate::pages::page_folders(&files, "/p/"), ["journals", "pages", "pages/Jeux"]);
}
