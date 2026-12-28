use super::*;

const ORG: Format = Format::Org;
const MD: Format = Format::Markdown;

fn kw() -> TodoKeywords { TodoKeywords::parse("TODO DOING | DONE") }

fn now() -> Stamp { Stamp { year: 2026, month: 12, day: 27, time: Some((9, 5)), active: false, rest: String::new() } }

/// The board as text, its columns by their state: `TODO: a, b | DONE: c`.
fn shown(b: &Board) -> String {
    b.columns.iter().map(|c| format!("{}: {}", c.state.as_ref().unwrap_or(&c.title), c.cards.iter().map(|k| k.label()).collect::<Vec<_>>().join(", ")).trim_end().to_string())
        .collect::<Vec<_>>().join(" | ")
}

/// The view of a page of `format`, its keywords leaked: tests only.
fn view(format: Format) -> View<'static> { View::of(format, Some(Box::leak(Box::new(kw())))) }

/// The card `title` moved, by its title.
fn moved(v: View, text: &str, title: &str, column: usize, index: Option<usize>) -> Option<String> {
    let line = v.board(text).columns.iter().flat_map(|c| &c.cards).find(|c| c.title == title).unwrap().line;
    let m = v.move_card(text, line, column, index, &now())?;
    let board = v.board(&m.text);
    assert_eq!(board.card(board.find(m.line).unwrap()).unwrap().title, title, "{}", m.text);
    Some(m.text)
}

#[test]
fn a_column_is_a_headline_of_level_1() {
    let text = "#+TITLE: x\n* TODO Choses à faire\nintro\n** [#A] Semer [[Tomates][les tomates]] @alice  :potager:mars:\nSCHEDULED: <2026-12-28 Mon>\n- [x] graines\n- [ ] terreau\n*** Détail\n** Lire\n* Notes\n** Une carte\n* DONE\n** Tailler\n** TODO Encore\n";
    let b = view(ORG).board(text);
    assert_eq!(shown(&b), "TODO: Semer les tomates, Lire | Notes: Une carte | DONE: Tailler, Encore");
    assert_eq!(b.columns.iter().map(|c| (c.title.as_str(), c.done)).collect::<Vec<_>>(), [("Choses à faire", false), ("Notes", false), ("", true)]);
    let c = &b.columns[0].cards[0];
    assert_eq!((c.priority, c.tags.join(","), c.checks(), c.line, c.end), (Some('A'), "potager,mars".into(), (1, 2), 3, 8));
    assert_eq!((c.people.clone(), c.scheduled.as_ref().map(|s| s.date_field())), (vec!["alice".to_string()], Some("2026-12-28".into())));
    // Done as its column, but for a keyword of its own
    assert_eq!(b.columns[2].cards.iter().map(|c| c.done).collect::<Vec<_>>(), [true, false]);
    assert_eq!((b.find(8), b.step((0, 0), 1, 3), b.step((1, 0), 5, -1), b.within((9, 9))), (Some((0, 1)), (1, 0), (2, 0), (2, 1)));
    // By the page's own states; the columns are the same without any
    assert_eq!(shown(&view(ORG).board("#+TODO: A B | C\n* B x\n** y\n* TODO z\n")), "B: y | TODO z:");
    assert_eq!(shown(&View::of(ORG, None).board("* a\n** b\n*** c\n* d\n")), "a: b | d:");
    assert!(view(ORG).board("texte\n** b\n").columns.is_empty());
}

#[test]
fn cards_go_from_a_column_to_another() {
    let v = view(ORG);
    let text = "* TODO À faire\n** a\ntexte\n*** sous a\n** b\n\n* DOING En cours\nintro\n* DONE\n** c\n";
    assert_eq!(moved(v, text, "a", 1, None).unwrap(), "* TODO À faire\n** b\n\n* DOING En cours\nintro\n** a\ntexte\n*** sous a\n* DONE\n** c\n");
    assert_eq!(moved(v, text, "a", 2, Some(0)).unwrap(), "* TODO À faire\n** b\n\n* DOING En cours\nintro\n* DONE\n** a\ntexte\n*** sous a\n** c\n");
    assert_eq!(moved(v, text, "c", 0, Some(1)).unwrap(), "* TODO À faire\n** a\ntexte\n*** sous a\n** c\n** b\n\n* DOING En cours\nintro\n* DONE\n");
    // Among those of its column
    assert_eq!(moved(v, text, "a", 0, Some(1)).unwrap(), "* TODO À faire\n** b\n** a\ntexte\n*** sous a\n\n* DOING En cours\nintro\n* DONE\n** c\n");
    assert_eq!((moved(v, text, "a", 0, None), moved(v, text, "b", 0, Some(1)), moved(v, text, "b", 0, Some(9))), (None, None, None));
    // At the level of the cards there; a keyword of its own gives way to its column's
    let text = "* TODO\n*** DONE a  :x:\nCLOSED: [2026-01-01 Thu]\n**** sous a\n* DOING\n** b\n* Idées";
    assert_eq!(moved(v, text, "a", 1, None).unwrap(), "* TODO\n* DOING\n** b\n** a  :x:\n*** sous a\n* Idées");
    // Kept in a column without a state
    assert_eq!(moved(v, text, "a", 2, None).unwrap(), "* TODO\n* DOING\n** b\n* Idées\n** DONE a  :x:\nCLOSED: [2026-01-01 Thu]\n*** sous a");
}

#[test]
fn cards_are_added_like_the_others() {
    let add = |text: &str, column, title: &str| view(ORG).add_card(text, column, title).map(|m| {
        assert_eq!(view(ORG).board(&m.text).find(m.line).unwrap().0, column, "{}", m.text);
        m.text
    });
    assert_eq!(add("* TODO P\n** a\n\n* DONE\n", 0, " b \n c ").unwrap(), "* TODO P\n** a\n** b c\n\n* DONE\n");
    assert_eq!(add("* TODO P\n** a\n\n* DONE\n", 1, "b").unwrap(), "* TODO P\n** a\n\n* DONE\n** b\n");
    assert_eq!((add("* TODO P", 0, "  "), add("* P", 0, "a").unwrap()), (None, "* P\n** a".into()));
}

/// On a page opened as a board, the agenda and the To do list see the cards in the
/// state of their column.
#[test]
fn cards_are_tasks_in_the_state_of_their_column() {
    let page = "* TODO À faire\n** a @alice\nDEADLINE: <2027-01-15 Fri>\n* DONE\n** b\nDEADLINE: <2026-01-15 Thu>\n** DOING c :x:\n* Notes\n** d\nDEADLINE: <2026-01-15 Thu>\n";
    let board = format!("#+VIEW: kanban\n{page}");
    let todos = |text: &str| crate::todo::headlines(text, &kw(), ORG).into_iter().map(|h| (h.line, h.keyword, h.done, h.title)).collect::<Vec<_>>();
    assert_eq!(todos(&board), [(2, "TODO".into(), false, "a @alice".into()), (5, "DONE".into(), true, "b".into()), (7, "DOING".into(), false, "c".into())]);
    let dated = |text: &str| agenda::entries(text, Some(&kw()), ORG).into_iter().filter(|e| e.deadline.is_some()).map(|e| (e.title, e.keyword, e.done)).collect::<Vec<_>>();
    assert_eq!(dated(&board), [("a".into(), Some("TODO".into()), false), ("b".into(), Some("DONE".into()), true), ("d".into(), None, false)]);
    // Any other page: as it is written
    assert_eq!(todos(page).len(), 3);
    assert_eq!(dated(page), [("a".into(), None, false), ("b".into(), None, false), ("d".into(), None, false)]);
}

#[test]
fn renaming_keeps_the_rest() {
    let v = view(ORG);
    assert_eq!(v.rename_card("* TODO\n** [#B] a b   :x:\n", 1, "c").unwrap().text, "* TODO\n** [#B] c   :x:\n");
    assert_eq!(v.rename_card("* TODO\n** c", 1, "c"), None);
}

#[test]
fn pages_are_marked() {
    let text = "#+TITLE: x\n\n* a\n";
    let marked = set_mark(text, ORG, true);
    assert_eq!(marked, "#+TITLE: x\n#+VIEW: kanban\n\n* a\n");
    assert!(mark(&marked, ORG) && !mark(text, ORG));
    assert_eq!(set_mark(&marked, ORG, false), text);
    // Markdown: as Obsidian's Kanban plugin, the older mark read and replaced
    let md = set_mark("# a", MD, true);
    assert_eq!(md, "---\nkanban-plugin: board\n---\n# a");
    assert!(mark(&md, MD) && mark("---\nview: kanban\n---\n", MD));
    assert_eq!(set_mark(&md, MD, false), "# a");
    assert_eq!(set_mark("---\ntitle: t\nview: kanban\n---\n", MD, true), "---\nkanban-plugin: board\ntitle: t\n---\n");
    assert!(!mark("#+VIEW: autre", ORG) && !mark("view: kanban", MD));
    // What older pages wrote still opens them as a board
    assert!(mark("#+VIEW: kanban headings\n* a", ORG));
    assert_eq!(set_mark("#+VIEW: kanban headings\n* a", ORG, true), "#+VIEW: kanban\n* a");
}

#[test]
fn titles_show_the_text_of_links() {
    assert_eq!(plain("voir [[A][b]], [[C]] et [d](e.md) [ ] [x"), "voir b, C et d [ ] [x");
}

#[test]
fn columns_are_added() {
    let v = view(ORG);
    let text = "* TODO À faire\n** a\n\n";
    // As typed, its state too
    assert_eq!(v.add_column(text, " En  cours ").unwrap(), ("* TODO À faire\n** a\n* En cours\n\n".into(), 1));
    let (done, at) = v.add_column(text, "DONE Fini").unwrap();
    assert_eq!((done.as_str(), v.board(&done).columns[at].done), ("* TODO À faire\n** a\n* DONE Fini\n\n", true));
    assert_eq!(v.add_column("#+TITLE: x\n", "a").unwrap(), ("#+TITLE: x\n* a\n".into(), 0));
    // Already there; nothing typed
    assert_eq!((v.add_column(text, "TODO À faire"), v.add_column(text, " ")), (Some((text.into(), 0)), None));
}

#[test]
fn the_checkboxes_are_on_their_card() {
    let tasks = |c: &Card| c.tasks.iter().map(|t| format!("{}{}{} {}", t.line, ">".repeat(t.depth + 1), t.tick.mark(), t.label)).collect::<Vec<_>>();
    let text = "* TODO\n** a\n- [ ] un [[P][lien]]\n  - [X] deux\n    texte\n    1. [-] trois\n  - quatre\n- [x] cinq\n#+begin_src sh\n- [ ] non\n#+end_src\n*** Détail\n  - [ ] six\n** b\n- [X] sept\n";
    let v = view(ORG);
    let b = v.board(text);
    assert_eq!(tasks(&b.columns[0].cards[0]), ["2>[ ] un lien", "3>>[x] deux", "5>>>[-] trois", "7>[x] cinq", "12>[ ] six"]);
    assert_eq!(tasks(&b.columns[0].cards[1]), ["14>[x] sept"]);
    // Ticked, unticked, as each format writes it
    let tick = |v: View, text: &str, line| v.tick(text, line).map(|m| m.text.lines().nth(line).unwrap().to_string());
    assert_eq!((tick(v, text, 2).unwrap(), tick(v, text, 3).unwrap()), ("- [X] un [[P][lien]]".into(), "  - [ ] deux".into()));
    assert_eq!((tick(v, text, 5).unwrap(), tick(v, text, 6), tick(v, text, 9), tick(v, text, 99)), ("    1. [X] trois".into(), None, None, None));
}

#[test]
fn a_card_gets_its_end_date_and_its_sub_tasks() {
    let today = crate::agenda::day_of(2026, 12, 28);
    let due = |v: View, text: &str, line, typed| v.set_due(text, line, typed, today).unwrap().map(|m| m.text);
    // A headline: its DEADLINE, as org-mode writes it
    let org = view(ORG);
    let text = "* TODO\n** a\n- [ ] un\n*** Détail\n";
    let dated = due(org, text, 1, "2027-01-15").unwrap();
    assert_eq!(dated, "* TODO\n** a\nDEADLINE: <2027-01-15 Fri>\n- [ ] un\n*** Détail\n");
    assert_eq!(org.board(&dated).columns[0].cards[0].deadline.as_ref().map(|d| d.date_field()).as_deref(), Some("2027-01-15"));
    assert_eq!(due(org, &dated, 1, "-").unwrap(), text);
    assert!(org.set_due(text, 1, "pas une date", today).is_err());
    // A sub-task: after the others, as they are written, else under the card
    let task = |v: View, text: &str, line, title| v.add_task(text, line, title).map(|m| m.text);
    assert_eq!(task(org, "* TODO\n** a\n  + [X] un\n\n*** Détail\n** b\n", 1, " deux ").unwrap(), "* TODO\n** a\n  + [X] un\n  + [ ] deux\n\n*** Détail\n** b\n");
    assert_eq!(task(org, "* TODO\n** a\nSCHEDULED: <2026-12-28 Mon>\n** b", 1, "x").unwrap(), "* TODO\n** a\nSCHEDULED: <2026-12-28 Mon>\n- [ ] x\n** b");
    assert_eq!((task(org, text, 1, "  "), task(org, text, 9, "x")), (None, None));
    // Renamed, its box kept
    let named = |v: View, text: &str, line, title| v.rename_task(text, line, title).map(|m| m.text);
    assert_eq!(named(org, "* TODO a\n  + [X] un\n", 1, " deux  trois ").unwrap(), "* TODO a\n  + [X] deux trois\n");
    assert_eq!((named(org, "* TODO a\n- un\n", 1, "x"), named(org, "* TODO a\n- [ ] un\n", 1, "un"), named(org, "* TODO a\n- [ ] un", 1, " "), named(org, "", 5, "x")), (None, None, None, None));
}

#[test]
fn a_title_keeps_its_emphasis() {
    let styled = |format, title: &str| {
        let text = if format == ORG { format!("* TODO\n** {title}\n") } else { format!("## A\n- [ ] {title}\n") };
        let card = view(format).board(&text).columns[0].cards[0].clone();
        card.styled(format, crate::Hashtags::Off.into()).into_iter().map(|(t, c)| format!("{t}{}", c.join("+"))).collect::<Vec<_>>()
    };
    assert_eq!(styled(ORG, "un *gras* /it/ _sous_ +non+ [[P][lien]] *a /b/*"), ["un ", "grasem-b", " ", "item-i", " ", "sousem-u", " ", "nonem-s", " lien ", "a em-b", "bem-b+em-i"]);
    assert_eq!(styled(MD, "**gras** et *it* [l](P.md)"), ["grasem-b", " et ", "item-i", " l"]);
}

#[test]
fn a_card_is_edited_whole() {
    let today = crate::agenda::day_of(2026, 12, 28);
    let v = view(ORG);
    let text = "* TODO\n** a  :x:\nSCHEDULED: <2026-12-28 Mon>\nnote\n- [ ] un\n\n*** Détail\n** b\n";
    let card = v.board(text).columns[0].cards[0].clone();
    assert_eq!(card.description, "note\n- [ ] un");
    // Shown without its boxes and drawers, on one line
    let text2 = "* TODO\n** a\n:PROPERTIES:\n:ID: 1\n:END:\nUne  *note*\n- [ ] un\n- pas une case\n\nsuite\n*** Détail\nnon\n";
    assert_eq!(v.board(text2).columns[0].cards[0].summary, "Une *note* - pas une case suite");
    let edit = |title, description, due| v.edit_card(text, 1, &CardEdit { title, description, due, people: &[] }, today).unwrap().map(|m| m.text);
    // All three at once, one change; what is under a sub-headline stays
    assert_eq!(edit("A", "autre\r\nnote\n\n", "2027-01-15").unwrap(), "* TODO\n** A  :x:\nSCHEDULED: <2026-12-28 Mon> DEADLINE: <2027-01-15 Fri>\nautre\nnote\n\n*** Détail\n** b\n");
    assert_eq!(edit("a", "", "").unwrap(), "* TODO\n** a  :x:\nSCHEDULED: <2026-12-28 Mon>\n\n*** Détail\n** b\n");
    assert_eq!(edit("a", "note\n- [ ] un", ""), None);
    assert!(v.edit_card(text, 1, &CardEdit { title: "a", description: "", due: "jamais", people: &[] }, today).is_err());
    // A card without anything under it
    assert_eq!(v.edit_card("* TODO\n** a", 1, &CardEdit { title: "a", description: "texte", due: "", people: &[] }, today).unwrap().unwrap().text, "* TODO\n** a\ntexte");
}

#[test]
fn people_are_given_a_card() {
    let today = crate::agenda::day_of(2026, 12, 28);
    let text = "* TODO\n** Écrire @alice la doc  :x:\n:PROPERTIES:\n:ASSIGNEE: bob\n:END:\nnote\n** b\n";
    let card = view(ORG).board(text).columns[0].cards[0].clone();
    assert_eq!((card.title.as_str(), card.people.clone(), card.description.as_str()), ("Écrire la doc", vec!["alice".to_string(), "bob".into()], "note"));
    let people = ["alice".to_string(), "zoé".into()];
    let edit = |v: View| v.edit_card(text, 1, &CardEdit { title: "Écrire la doc", description: "note", due: "", people: &people }, today).unwrap().unwrap().text;
    // By default `@name` after the title, the property taken away
    assert_eq!(edit(view(ORG)), "* TODO\n** Écrire la doc @alice @zoé  :x:\nnote\n** b\n");
    // Else in the property
    assert_eq!(edit(view(ORG).by_property(true)), "* TODO\n** Écrire la doc  :x:\n:PROPERTIES:\n:ASSIGNEE: alice zoé\n:END:\nnote\n** b\n");
    // Filtered by who, and the people of the board
    let mut b = view(ORG).board("* TODO\n** a @alice\n** b\n* DONE\n** c @bob @alice\n");
    assert_eq!(b.people(), ["alice", "bob"]);
    b.only(Some("alice"));
    assert_eq!(shown(&b), "TODO: a | DONE: c");
    let mut b = view(ORG).board("* TODO\n** a @alice\n** b\n* DOING\n* DONE\n");
    b.only(None);
    assert_eq!(shown(&b), "TODO: b | DOING: | DONE:");
}
