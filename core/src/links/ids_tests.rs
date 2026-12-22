use super::*;
use crate::{agenda::apply, pages::Resolver, FileEntry};

const PAGE: &str = "# note\n:PROPERTIES:\n:ID: page-1\n:END:\n#+title: X\n* TODO Ailes :a:\nSCHEDULED: <2026-12-22 mar.>\n:PROPERTIES:\n:Effort: 1h\n:id:   ailes-1\n:END:\ntexte\n:PROPERTIES:\n:ID: pas-un-id\n:END:\n** Queue\n";

fn anchor(title: Option<&str>) -> Anchor { Anchor { path: "/p/A.org".into(), title: title.map(Into::into), id: "X".into() } }

fn written(text: &str, title: Option<&str>) -> Option<String> {
    let todo = TodoKeywords::parse("TODO | DONE");
    write_id(text, &anchor(title), Some(&todo)).map(|e| apply(text, &e))
}

#[test]
fn ids_of_a_page_and_its_headlines() {
    let found = ids(PAGE, Format::Org);
    let read: Vec<(&str, Option<&str>)> = found.iter().map(|i| (i.id.as_str(), i.heading.as_deref())).collect();
    assert_eq!(read, [("page-1", None), ("ailes-1", Some("* TODO Ailes :a:"))]);
    assert!(ids(PAGE, Format::Markdown).is_empty());
    // The keywords of the page itself are left out
    assert_eq!(ids("#+TODO: A | B\n* A Titre\n:PROPERTIES:\n:ID: 1\n:END:\n", Format::Org)[0].heading.as_deref(), Some("* Titre"));
    // Where they are
    let at = PAGE.find("* TODO").unwrap();
    assert_eq!(find(PAGE, "id:ailes-1", None, Format::Org).map(|(a, _)| a), Some(at));
    assert_eq!(find(PAGE, "id:page-1", None, Format::Org), Some((0, 0)));
    assert_eq!(find(PAGE, "id:pas-un-id", None, Format::Org), None);
}

#[test]
fn an_id_is_written_in_its_drawer() {
    let drawer = ":PROPERTIES:\n:ID:       X\n:END:\n";
    assert_eq!(written("#+title: A\n", None).unwrap(), format!("{drawer}#+title: A\n"));
    assert_eq!(written("", None).unwrap(), drawer);
    // In the drawer there is, after the planning of a headline, at the end of the page
    assert_eq!(written(":PROPERTIES:\n:A: 1\n:END:\n", None).unwrap(), ":PROPERTIES:\n:ID:       X\n:A: 1\n:END:\n");
    assert_eq!(written("* TODO Été\nSCHEDULED: <x>\ntexte\n", Some("été")).unwrap(), format!("* TODO Été\nSCHEDULED: <x>\n{drawer}texte\n"));
    assert_eq!(written("* A\n:PROPERTIES:\n:B: 1\n:END:\n", Some("A")).unwrap(), "* A\n:PROPERTIES:\n:ID:       X\n:B: 1\n:END:\n");
    assert_eq!(written("* A", Some("A")).unwrap(), format!("* A\n{drawer}"));
    assert_eq!(written("* A\n", Some("A")).unwrap(), format!("* A\n{drawer}"));
    // One there already, or no such headline
    assert_eq!((written(PAGE, None), written(PAGE, Some("Ailes")), written(PAGE, Some("Absent"))), (None, None, None));
    assert!(written(PAGE, Some("Queue")).unwrap().ends_with(&format!("** Queue\n{drawer}")));
}

#[test]
fn a_minted_id_is_a_steady_uuid() {
    let id = mint("Dragon\n", |_| false);
    assert_eq!(id, mint("Dragon\n", |_| false));
    let parts: Vec<usize> = id.split('-').map(str::len).collect();
    assert_eq!(parts, [8, 4, 4, 4, 12]);
    assert!(id.split('-').nth(2).unwrap().starts_with('8') && "89ab".contains(&id.split('-').nth(3).unwrap()[..1]));
    // Taken (the page of that name was renamed): another
    assert_ne!(mint("Dragon\n", |i| i == id), id);
    assert_ne!(mint("Dragon\nailes", |_| false), id);
}

#[test]
fn an_id_leads_to_its_page_and_headline() {
    let files = vec![FileEntry { name: "Dragon".into(), path: "/p/Dragon.org".into(), ids: ids(PAGE, Format::Org), ..Default::default() }];
    let r = Resolver::new(&files, false, Format::Org);
    assert_eq!(r.resolve("id:ailes-1").map(|f| f.name.as_str()), Some("Dragon"));
    assert_eq!(r.resolve("id:absent"), None);
    assert_eq!(r.destination("id:ailes-1"), ("id:ailes-1", Some("id:ailes-1")));
    assert_eq!(r.destination("id:page-1"), ("id:page-1", None));
    assert_eq!(r.destination("Dragon::*Queue"), ("Dragon", Some("*Queue")));
    assert!(is_page_target("id:x") && file_target("id:x").is_none());
    // Renaming the page leaves the link alone
    let chars: Vec<char> = "[[id:page-1][Dragon]]".chars().collect();
    assert_eq!(scan(&chars, LinkSyntax::ALL)[0].page, None);
}

#[test]
fn what_is_added_at_the_top_goes_after_the_drawer() {
    let page = ":PROPERTIES:\n:ID: 1\n:END:\n* T\n";
    assert_eq!(crate::org::set_title(page, "Titre"), ":PROPERTIES:\n:ID: 1\n:END:\n#+TITLE: Titre\n* T\n");
    assert_eq!(crate::org::add_filetag(page, "a").unwrap(), ":PROPERTIES:\n:ID: 1\n:END:\n#+FILETAGS: :a:\n* T\n");
    assert_eq!(crate::templates::mark(page, "Tag", Format::Org), ":PROPERTIES:\n:ID: 1\n:END:\n#+TEMPLATE: Tag\n* T\n");
    // And the drawer is no tag
    let chars: Vec<char> = format!("{page}:vrai: tag\n").chars().collect();
    let tags = crate::hashtags::text_tag_ranges(&chars, crate::OrgTags { links: true, dashes: false });
    assert_eq!(tags.iter().map(|&(a, b)| chars[a..b].iter().collect::<String>()).collect::<Vec<_>>(), ["vrai"]);
}
