use super::*;

const ORG: Format = Format::Org;
const MD: Format = Format::Markdown;

fn kw() -> TodoKeywords { TodoKeywords::parse("TODO DOING | DONE") }

fn now() -> Stamp { Stamp { year: 2026, month: 12, day: 27, time: Some((9, 5)), active: false, rest: String::new() } }

/// The board as text: `TODO: a, b | DONE: c`.
fn shown(b: &Board) -> String {
    b.columns.iter().map(|c| format!("{}: {}", c.title, c.cards.iter().map(|k| k.label()).collect::<Vec<_>>().join(", ")).trim_end().to_string())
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
fn the_states_are_columns() {
    let text = "#+TITLE: x\n* Jardin\n** TODO [#A] Semer [[Tomates][les tomates]]  :potager:mars:\nSCHEDULED: <2026-12-28 Mon>\n- [x] graines\n- [ ] terreau\n** Notes\n** DONE Tailler\n* DOING Lire\n";
    let b = view(ORG).board(text);
    assert_eq!(shown(&b), "TODO: Semer les tomates | DOING: Lire | DONE: Tailler");
    let c = &b.columns[0].cards[0];
    assert_eq!((c.priority, c.tags.join(","), c.checks(), c.line, c.end), (Some('A'), "potager,mars".into(), (1, 2), 2, 6));
    assert_eq!(c.scheduled.as_ref().map(|s| s.date_field()).as_deref(), Some("2026-12-28"));
    assert_eq!(c.parent, Some((1, "Jardin".into())));
    assert!(b.columns[2].done && b.columns[2].cards[0].done);
    assert_eq!((b.find(8), b.step((0, 0), 1, 3), b.step((2, 0), 5, -1)), (Some((1, 0)), (1, 0), (2, 0)));
    // The page's own states
    assert_eq!(shown(&view(ORG).board("#+TODO: A B | C\n* B x")), "A: | B: x | C:");
}

#[test]
fn a_state_changes_as_org_mode_does() {
    let v = view(ORG);
    let text = "* TODO a\n* DONE b\n  CLOSED: [2026-01-01 Thu]\n* TODO c\n  SCHEDULED: <2026-12-27 Sun +1w>\n";
    let closed = moved(v, text, "a", 2, None).unwrap();
    assert!(closed.starts_with("* DONE a\nCLOSED: [2026-12-27 Sun 09:05]\n"), "{closed}");
    assert!(moved(v, text, "b", 0, None).unwrap().starts_with("* TODO a\n* TODO b\n* TODO c"));
    // A repeated task is planned again
    let again = moved(v, text, "c", 2, Some(0)).unwrap();
    assert!(again.contains("* TODO c\n  SCHEDULED: <2027-01-03 Sun +1w>"), "{again}");
    assert_eq!(moved(v, text, "a", 0, None), None);
}

#[test]
fn cards_of_a_state_are_ordered_among_siblings() {
    let v = view(ORG);
    let text = "* P\n** TODO a\ntexte\n** TODO b\n** DOING c\n* Q\n** TODO d\n";
    assert_eq!(moved(v, text, "a", 0, Some(1)).unwrap(), "* P\n** TODO b\n** TODO a\ntexte\n** DOING c\n* Q\n** TODO d\n");
    assert_eq!(moved(v, text, "c", 0, Some(0)).unwrap(), "* P\n** TODO c\n** TODO a\ntexte\n** TODO b\n* Q\n** TODO d\n");
    // Under another headline: it doesn't change project
    assert_eq!(moved(v, text, "d", 0, Some(0)), None);
}

#[test]
fn cards_are_added_like_the_others() {
    let add = |v: View, text: &str, column, title: &str| v.add_card(text, column, title).map(|m| {
        let b = v.board(&m.text);
        assert_eq!(b.find(m.line).unwrap().0, column, "{}", m.text);
        m.text
    });
    let states = view(ORG);
    assert_eq!(add(states, "* P\n** TODO a\n\n* Q\n", 0, " b \n c ").unwrap(), "* P\n** TODO a\n** TODO b c\n\n* Q\n");
    assert_eq!(add(states, "* P\n** TODO a\n", 1, "b").unwrap(), "* P\n** TODO a\n** DOING b\n");
    assert_eq!(add(states, "* Page\n", 0, "a").unwrap(), "* Page\n** TODO a\n");
    assert_eq!(add(states, "", 0, "a").unwrap(), "* TODO a\n");
    assert_eq!(add(states, "* P", 0, "  "), None);
}

#[test]
fn renaming_keeps_the_rest() {
    let v = view(ORG);
    assert_eq!(v.rename_card("* TODO [#B] a b   :x:\n", 0, "c").unwrap().text, "* TODO [#B] c   :x:\n");
    assert_eq!(v.rename_card("* TODO", 0, "c").unwrap().text, "* TODO c");
    assert_eq!(v.rename_card("* TODO c", 0, "c"), None);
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
    let add = |v: View, text: &str, title: &str| v.add_column(text, title);
    let some = |text: &str, column| Some((text.to_string(), column));
    // By states: a word of the page's own line, before the done ones
    let states = view(ORG);
    let line = |text: &str, title: &str| add(states, text, title).map(|(t, c)| (t.lines().next().unwrap().to_string(), c));
    assert_eq!(line("#+TODO: TODO(t) | DONE(d!)\n* TODO a", "à relire"), some("#+TODO: TODO(t) À-RELIRE | DONE(d!)", 1));
    assert_eq!(line("#+todo: A B C", "D"), some("#+todo: A B D | C", 2));
    assert_eq!(line("#+TODO: A", "B"), some("#+TODO: A | B", 1));
    assert_eq!((line("#+TODO: A | B", "b"), line("#+TODO: A | B", "(|)")), (some("#+TODO: A | B", 1), None));
    // From the settings, and what was on the board stays there
    let (text, column) = add(states, "#+TITLE: x\n\n* TODO a\n", "review").unwrap();
    assert!(text.starts_with("#+TITLE: x\n#+TODO: TODO ") && text.ends_with("\n\n* TODO a\n"), "{text}");
    let (before, after) = (states.board("* TODO a"), states.board(&text));
    assert_eq!((after.columns.len(), after.columns[column].title.as_str(), after.columns[column].done), (before.columns.len() + 1, "REVIEW", false));
    assert_eq!(View { todo: None, ..states }.add_column("* a", "b"), None);
}

#[test]
fn only_the_states_of_the_page_are_columns() {
    let v = view(ORG);
    let shown = |b: &Board| b.columns.iter().filter(|c| c.shown).map(|c| c.title.clone()).collect::<Vec<_>>();
    let mut b = v.board("#+TODO: A B C | D\n* A a\n* C c\n");
    assert_eq!(shown(&b), ["A", "C"]);
    // The arrows go from one shown to the next
    assert_eq!((b.step((0, 0), 1, 0), b.step((2, 0), 1, 0), b.step((2, 0), -1, 0)), ((2, 0), (2, 0), (0, 0)));
    assert_eq!((b.within((1, 0)), b.within((3, 5))), ((0, 0), (2, 0)));
    b.keep(&["D".to_string()]);
    assert_eq!((shown(&b).len(), b.step((2, 0), 1, 0)), (3, (3, 0)));
    // The first card of a page can go in any
    assert_eq!(shown(&v.board("#+TODO: A | B\n")), ["A", "B"]);
}

#[test]
fn the_checkboxes_are_on_their_card() {
    let tasks = |c: &Card| c.tasks.iter().map(|t| format!("{}{}{} {}", t.line, ">".repeat(t.depth + 1), t.tick.mark(), t.label)).collect::<Vec<_>>();
    let text = "* TODO a\n- [ ] un [[P][lien]]\n  - [X] deux\n    texte\n    1. [-] trois\n  - quatre\n- [x] cinq\n#+begin_src sh\n- [ ] non\n#+end_src\n** Détail\n  - [ ] six\n** DONE b\n- [X] sept\n";
    let v = view(ORG);
    let b = v.board(text);
    assert_eq!(tasks(&b.columns[0].cards[0]), ["1>[ ] un lien", "2>>[x] deux", "4>>>[-] trois", "6>[x] cinq", "11>[ ] six"]);
    // Those of a card under it are its own
    assert_eq!(tasks(&b.columns[2].cards[0]), ["13>[x] sept"]);
    // Ticked, unticked, as each format writes it
    let tick = |v: View, text: &str, line| v.tick(text, line).map(|m| m.text.lines().nth(line).unwrap().to_string());
    assert_eq!((tick(v, text, 1).unwrap(), tick(v, text, 2).unwrap()), ("- [X] un [[P][lien]]".into(), "  - [ ] deux".into()));
    assert_eq!((tick(v, text, 4).unwrap(), tick(v, text, 5), tick(v, text, 8), tick(v, text, 99)), ("    1. [X] trois".into(), None, None, None));
}

#[test]
fn a_card_gets_its_end_date_and_its_sub_tasks() {
    let today = crate::agenda::day_of(2026, 12, 28);
    let due = |v: View, text: &str, line, typed| v.set_due(text, line, typed, today).unwrap().map(|m| m.text);
    // A headline: its DEADLINE, as org-mode writes it
    let org = view(ORG);
    let text = "* TODO a\n- [ ] un\n** Détail\n";
    let dated = due(org, text, 0, "2027-01-15").unwrap();
    assert_eq!(dated, "* TODO a\nDEADLINE: <2027-01-15 Fri>\n- [ ] un\n** Détail\n");
    assert_eq!(org.board(&dated).columns[0].cards[0].deadline.as_ref().map(|d| d.date_field()).as_deref(), Some("2027-01-15"));
    assert_eq!(due(org, &dated, 0, "-").unwrap(), text);
    assert!(org.set_due(text, 0, "pas une date", today).is_err());
    // A sub-task: after the others, as they are written, else under the card
    let task = |v: View, text: &str, line, title| v.add_task(text, line, title).map(|m| m.text);
    assert_eq!(task(org, "* TODO a\n  + [X] un\n\n** Détail\n* TODO b\n", 0, " deux ").unwrap(), "* TODO a\n  + [X] un\n  + [ ] deux\n\n** Détail\n* TODO b\n");
    assert_eq!(task(org, "* TODO a\nSCHEDULED: <2026-12-28 Mon>\n* TODO b", 0, "x").unwrap(), "* TODO a\nSCHEDULED: <2026-12-28 Mon>\n- [ ] x\n* TODO b");
    assert_eq!((task(org, text, 0, "  "), task(org, text, 9, "x")), (None, None));
    // Renamed, its box kept
    let named = |v: View, text: &str, line, title| v.rename_task(text, line, title).map(|m| m.text);
    assert_eq!(named(org, "* TODO a\n  + [X] un\n", 1, " deux  trois ").unwrap(), "* TODO a\n  + [X] deux trois\n");
    assert_eq!((named(org, "* TODO a\n- un\n", 1, "x"), named(org, "* TODO a\n- [ ] un\n", 1, "un"), named(org, "* TODO a\n- [ ] un", 1, " "), named(org, "", 5, "x")), (None, None, None, None));
}

#[test]
fn a_title_keeps_its_emphasis() {
    let styled = |format, title: &str| {
        let text = if format == ORG { format!("* TODO {title}\n") } else { format!("## A\n- [ ] {title}\n") };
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
    let text = "* TODO a  :x:\nSCHEDULED: <2026-12-28 Mon>\nnote\n- [ ] un\n\n** Détail\n* TODO b\n";
    let card = v.board(text).columns[0].cards[0].clone();
    assert_eq!(card.description, "note\n- [ ] un");
    // Shown without its boxes and drawers, on one line
    let text2 = "* TODO a\n:PROPERTIES:\n:ID: 1\n:END:\nUne  *note*\n- [ ] un\n- pas une case\n\nsuite\n** Détail\nnon\n";
    assert_eq!(v.board(text2).columns[0].cards[0].summary, "Une *note* - pas une case suite");
    let edit = |title, description, due| v.edit_card(text, 0, &CardEdit { title, description, due, people: &[] }, today).unwrap().map(|m| m.text);
    // All three at once, one change; what is under a sub-headline stays
    assert_eq!(edit("A", "autre\r\nnote\n\n", "2027-01-15").unwrap(), "* TODO A  :x:\nSCHEDULED: <2026-12-28 Mon> DEADLINE: <2027-01-15 Fri>\nautre\nnote\n\n** Détail\n* TODO b\n");
    assert_eq!(edit("a", "", "").unwrap(), "* TODO a  :x:\nSCHEDULED: <2026-12-28 Mon>\n\n** Détail\n* TODO b\n");
    assert_eq!(edit("a", "note\n- [ ] un", ""), None);
    assert!(v.edit_card(text, 0, &CardEdit { title: "a", description: "", due: "jamais", people: &[] }, today).is_err());
    // A card without anything under it
    assert_eq!(v.edit_card("* TODO a", 0, &CardEdit { title: "a", description: "texte", due: "", people: &[] }, today).unwrap().unwrap().text, "* TODO a\ntexte");
}

#[test]
fn people_are_given_a_card() {
    let today = crate::agenda::day_of(2026, 12, 28);
    let text = "* TODO Écrire @alice la doc  :x:\n:PROPERTIES:\n:ASSIGNEE: bob\n:END:\nnote\n* TODO b\n";
    let card = view(ORG).board(text).columns[0].cards[0].clone();
    assert_eq!((card.title.as_str(), card.people.clone(), card.description.as_str()), ("Écrire la doc", vec!["alice".to_string(), "bob".into()], "note"));
    let people = ["alice".to_string(), "zoé".into()];
    let edit = |v: View| v.edit_card(text, 0, &CardEdit { title: "Écrire la doc", description: "note", due: "", people: &people }, today).unwrap().unwrap().text;
    // By default `@name` after the title, the property taken away
    assert_eq!(edit(view(ORG)), "* TODO Écrire la doc @alice @zoé  :x:\nnote\n* TODO b\n");
    // Else in the property
    assert_eq!(edit(view(ORG).by_property(true)), "* TODO Écrire la doc  :x:\n:PROPERTIES:\n:ASSIGNEE: alice zoé\n:END:\nnote\n* TODO b\n");
    // Filtered by who, and the people of the board
    let mut b = view(ORG).board("* TODO a @alice\n* TODO b\n* DONE c @bob @alice\n");
    assert_eq!(b.people(), ["alice", "bob"]);
    b.only(Some("alice"));
    assert_eq!(shown(&b), "TODO: a | DOING: | DONE: c");
    let mut b = view(ORG).board("* TODO a @alice\n* TODO b\n");
    b.only(None);
    assert_eq!(shown(&b), "TODO: b | DOING: | DONE:");
}

