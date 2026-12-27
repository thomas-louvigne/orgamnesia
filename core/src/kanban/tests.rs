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

/// The view `by`, its keywords leaked: tests only.
fn view(format: Format, by: Columns) -> View<'static> { View { format, todo: Some(Box::leak(Box::new(kw()))), by } }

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
    let b = view(ORG, Columns::States).board(text);
    assert_eq!(shown(&b), "TODO: Semer les tomates | DOING: Lire | DONE: Tailler");
    let c = &b.columns[0].cards[0];
    assert_eq!((c.priority, c.tags.join(","), c.checks(), c.line, c.end), (Some('A'), "potager,mars".into(), (1, 2), 2, 6));
    assert_eq!(c.scheduled.as_ref().map(|s| s.date_field()).as_deref(), Some("2026-12-28"));
    assert_eq!(c.parent, Some((1, "Jardin".into())));
    assert!(b.columns[2].done && b.columns[2].cards[0].done);
    assert_eq!((b.find(8), b.step((0, 0), 1, 3), b.step((2, 0), 5, -1)), (Some((1, 0)), (1, 0), (2, 0)));
    // The page's own states
    assert_eq!(shown(&view(ORG, Columns::States).board("#+TODO: A B | C\n* B x")), "A: | B: x | C:");
}

#[test]
fn the_headlines_are_columns() {
    let v = view(ORG, Columns::Headings);
    assert_eq!(shown(&v.board("* À faire\n** a\n*** détail\n** b\n* Fait\ntexte\n- c\n  suite\n- d\n")), "À faire: a, b | Fait: c, d");
    // A headline alone at the top is the title of the page
    let md = view(MD, Columns::Headings);
    let text = "---\ntitle: x\n---\n# Projet\nintro\n## À faire\n- [ ] a\n  - [x] sous\n- [x] b\n\n## Fait\n```\n- code\n# code\n```\n";
    let b = md.board(text);
    assert_eq!(shown(&b), "À faire: a, b | Fait:");
    assert_eq!((b.columns[0].cards[0].checks(), b.columns[0].cards[1].done), ((1, 1), true));
    assert_eq!(shown(&v.board("* A\n#+begin_src sh\n- x\n#+end_src\n* B")), "A: | B:");
    assert!(v.board("rien").columns.is_empty());
}

#[test]
fn a_state_changes_as_org_mode_does() {
    let v = view(ORG, Columns::States);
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
    let v = view(ORG, Columns::States);
    let text = "* P\n** TODO a\ntexte\n** TODO b\n** DOING c\n* Q\n** TODO d\n";
    assert_eq!(moved(v, text, "a", 0, Some(1)).unwrap(), "* P\n** TODO b\n** TODO a\ntexte\n** DOING c\n* Q\n** TODO d\n");
    assert_eq!(moved(v, text, "c", 0, Some(0)).unwrap(), "* P\n** TODO c\n** TODO a\ntexte\n** TODO b\n* Q\n** TODO d\n");
    // Under another headline: it doesn't change project
    assert_eq!(moved(v, text, "d", 0, Some(0)), None);
}

#[test]
fn a_block_goes_to_another_headline() {
    let v = view(ORG, Columns::Headings);
    let text = "* A\n** a\ntexte\n** b\n\n* B\n*** c\n* C\n";
    assert_eq!(moved(v, text, "a", 1, None).unwrap(), "* A\n** b\n\n* B\n*** c\n*** a\ntexte\n* C\n");
    assert_eq!(moved(v, text, "b", 2, None).unwrap(), "* A\n** a\ntexte\n\n* B\n*** c\n* C\n** b\n");
    assert_eq!(moved(v, text, "b", 0, Some(0)).unwrap(), "* A\n** b\n** a\ntexte\n\n* B\n*** c\n* C\n");
    assert_eq!(moved(v, text, "b", 0, Some(5)), None);
    // Items stay before the sub-headlines
    let mixed = "* A\n- i\n- j\n* B\n** t\n";
    assert_eq!(moved(v, mixed, "i", 1, None).unwrap(), "* A\n- j\n* B\n- i\n** t\n");
    assert_eq!(moved(v, mixed, "t", 0, Some(0)).unwrap(), "* A\n- i\n- j\n** t\n* B\n");
}

#[test]
fn items_move_with_what_is_under_them() {
    let v = view(MD, Columns::Headings);
    let text = "## A\n\n- [ ] a\n  note\n- [ ] b\n\n## B\n\n- [ ] c\n\n***\n";
    assert_eq!(moved(v, text, "a", 1, None).unwrap(), "## A\n\n- [ ] b\n\n## B\n\n- [ ] c\n- [ ] a\n  note\n\n***\n");
    assert_eq!(moved(v, text, "a", 0, Some(1)).unwrap(), "## A\n\n- [ ] b\n- [ ] a\n  note\n\n## B\n\n- [ ] c\n\n***\n");
    // No new line at the end of the page
    assert_eq!(moved(v, "## A\n- a\n## B", "a", 1, None).unwrap(), "## A\n## B\n- a");
}

#[test]
fn cards_are_added_like_the_others() {
    let add = |v: View, text: &str, column, title: &str| v.add_card(text, column, title).map(|m| {
        let b = v.board(&m.text);
        assert_eq!(b.find(m.line).unwrap().0, column, "{}", m.text);
        m.text
    });
    let states = view(ORG, Columns::States);
    assert_eq!(add(states, "* P\n** TODO a\n\n* Q\n", 0, " b \n c ").unwrap(), "* P\n** TODO a\n** TODO b c\n\n* Q\n");
    assert_eq!(add(states, "* P\n** TODO a\n", 1, "b").unwrap(), "* P\n** TODO a\n** DOING b\n");
    assert_eq!(add(states, "* Page\n", 0, "a").unwrap(), "* Page\n** TODO a\n");
    assert_eq!(add(states, "", 0, "a").unwrap(), "* TODO a\n");
    assert_eq!(add(states, "* P", 0, "  "), None);
    let org = view(ORG, Columns::Headings);
    assert_eq!(add(org, "* A\n** a\n\n* B\n", 0, "b").unwrap(), "* A\n** a\n** b\n\n* B\n");
    assert_eq!(add(org, "* A\n* B\n", 0, "b").unwrap(), "* A\n** b\n* B\n");
    // The only headline stays a column
    assert_eq!(add(org, "* A\n", 0, "b").unwrap(), "* A\n- [ ] b\n");
    let md = view(MD, Columns::Headings);
    assert_eq!(add(md, "## A\n## B\n", 1, "b").unwrap(), "## A\n## B\n- [ ] b\n");
    assert_eq!(add(md, "## A\n1. x\n## B\n", 0, "b").unwrap(), "## A\n1. x\n2. b\n## B\n");
}

#[test]
fn renaming_keeps_the_rest() {
    let v = view(ORG, Columns::States);
    assert_eq!(v.rename_card("* TODO [#B] a b   :x:\n", 0, "c").unwrap().text, "* TODO [#B] c   :x:\n");
    assert_eq!(v.rename_card("* TODO", 0, "c").unwrap().text, "* TODO c");
    assert_eq!(v.rename_card("* TODO c", 0, "c"), None);
    assert_eq!(view(MD, Columns::Headings).rename_card("# A\n- [x] a", 1, "b").unwrap().text, "# A\n- [x] b");
}

#[test]
fn pages_are_marked() {
    let text = "#+TITLE: x\n\n* a\n";
    let states = set_mark(text, ORG, Some(Columns::States));
    assert_eq!(states, "#+TITLE: x\n#+VIEW: kanban\n\n* a\n");
    assert_eq!(mark(&states, ORG), Some(Columns::States));
    let headings = set_mark(&states, ORG, Some(Columns::Headings));
    assert_eq!((mark(&headings, ORG), set_mark(&headings, ORG, None).as_str()), (Some(Columns::Headings), text));
    let md = set_mark("# a", MD, Some(Columns::Headings));
    assert_eq!(md, "---\nview: kanban headings\n---\n# a");
    assert_eq!((mark(&md, MD), set_mark(&md, MD, None).as_str()), (Some(Columns::Headings), "# a"));
    assert_eq!((mark("#+VIEW: autre", ORG), mark("view: kanban", MD)), (None, None));
    // Without a mark: the states when there are some
    let k = kw();
    let by = |text| View::of(text, ORG, Some(&k), None).by;
    assert_eq!((by("* TODO a"), by("* a"), by("#+VIEW: kanban\n* a")), (Columns::States, Columns::Headings, Columns::States));
}

#[test]
fn titles_show_the_text_of_links() {
    assert_eq!(plain("voir [[A][b]], [[C]] et [d](e.md) [ ] [x"), "voir b, C et d [ ] [x");
}

#[test]
fn columns_are_added() {
    let add = |v: View, text: &str, title: &str| v.add_column(text, title);
    let some = |text: &str, column| Some((text.to_string(), column));
    let org = view(ORG, Columns::Headings);
    assert_eq!(add(org, "* A\n** a\n* B\n- b\n", " C  d "), some("* A\n** a\n* B\n- b\n* C d\n", 2));
    assert_eq!(add(org, "* A\n\n* B\n", "C"), some("* A\n\n* B\n\n* C\n", 2));
    assert_eq!(add(org, "* Page\n** A\n*** a", "B"), some("* Page\n** A\n*** a\n** B", 1));
    assert_eq!(add(org, "", "A"), some("* A\n", 0));
    assert_eq!(add(org, "* A", " "), None);
    assert_eq!(add(view(MD, Columns::Headings), "# P\n## A\n", "B"), some("# P\n## A\n## B\n", 1));
    // By states: a word of the page's own line, before the done ones
    let states = view(ORG, Columns::States);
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
    let (text, _) = add(view(MD, Columns::States), "---\nview: kanban\n---\n# TODO a\n", "review").unwrap();
    assert!(text.starts_with("---\nview: kanban\n---\n#+TODO: "), "{text}");
    assert_eq!(View { todo: None, ..states }.add_column("* a", "b"), None);
}

#[test]
fn only_the_states_of_the_page_are_columns() {
    let v = view(ORG, Columns::States);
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
    assert_eq!(shown(&view(ORG, Columns::Headings).board("* A\n* B\n")), ["A", "B"]);
}

#[test]
fn the_checkboxes_are_on_their_card() {
    let tasks = |c: &Card| c.tasks.iter().map(|t| format!("{}{}{} {}", t.line, ">".repeat(t.depth + 1), t.tick.mark(), t.label)).collect::<Vec<_>>();
    let text = "* TODO a\n- [ ] un [[P][lien]]\n  - [X] deux\n    texte\n    1. [-] trois\n  - quatre\n- [x] cinq\n#+begin_src sh\n- [ ] non\n#+end_src\n** Détail\n  - [ ] six\n** DONE b\n- [X] sept\n";
    let v = view(ORG, Columns::States);
    let b = v.board(text);
    assert_eq!(tasks(&b.columns[0].cards[0]), ["1>[ ] un lien", "2>>[x] deux", "4>>>[-] trois", "6>[x] cinq", "11>[ ] six"]);
    // Those of a card under it are its own
    assert_eq!(tasks(&b.columns[2].cards[0]), ["13>[x] sept"]);
    // Ticked, unticked, as each format writes it
    let tick = |v: View, text: &str, line| v.tick(text, line).map(|m| m.text.lines().nth(line).unwrap().to_string());
    assert_eq!((tick(v, text, 1).unwrap(), tick(v, text, 2).unwrap()), ("- [X] un [[P][lien]]".into(), "  - [ ] deux".into()));
    assert_eq!((tick(v, text, 4).unwrap(), tick(v, text, 5), tick(v, text, 8), tick(v, text, 99)), ("    1. [X] trois".into(), None, None, None));
    // An item that is a card has its own
    let md = view(MD, Columns::Headings);
    let text = "# A\n- [ ] é [x]\n  - [x] sous\n# B\n- c\n";
    let b = md.board(text);
    assert_eq!((b.columns[0].cards[0].tick, tasks(&b.columns[0].cards[0]), b.columns[1].cards[0].tick), (Some(Tick::Open), vec!["2>[x] sous".to_string()], None));
    assert_eq!(tick(md, text, 1).unwrap(), "- [x] é [x]");
}
