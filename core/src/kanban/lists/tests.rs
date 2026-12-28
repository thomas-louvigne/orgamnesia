use super::super::*;

const MD: Format = Format::Markdown;

fn view() -> View<'static> { View::of(MD, None) }

fn now() -> Stamp { Stamp { year: 2026, month: 12, day: 27, time: None, active: false, rest: String::new() } }

const BOARD: &str = "---\nkanban-plugin: board\n---\n\n## À faire\n\n- [ ] Écrire la doc #docs @alice\n- [ ] Corriger le bug @{2026-12-30} @@{14:30}\n  Ça plante au démarrage.\n  - [x] trouver\n  - [ ] corriger\n\n## En cours\n\n- [ ] Refonte du thème\n\n## Fait\n\n- [x] Traduction allemande\n\n***\n\n## Archive\n\n- [x] Vieux\n\n%% kanban:settings\n```\n{\"kanban-plugin\":\"board\"}\n```\n%%\n";

/// The board as text: `À faire: a, b | Fait: c`.
fn shown(b: &Board) -> String {
    b.columns.iter().map(|c| format!("{}: {}", c.title, c.cards.iter().map(|k| k.title.clone()).collect::<Vec<_>>().join(", ")).trim_end().to_string())
        .collect::<Vec<_>>().join(" | ")
}

#[test]
fn titles_are_columns_and_items_cards() {
    let b = view().board(BOARD);
    // The archive and the settings of the plugin left out
    assert_eq!(shown(&b), "À faire: Écrire la doc #docs, Corriger le bug | En cours: Refonte du thème | Fait: Traduction allemande");
    let bug = &b.columns[0].cards[1];
    assert_eq!((bug.line, bug.end, bug.people.clone(), b.columns[0].cards[0].people.clone()), (7, 11, vec![], vec!["alice".to_string()]));
    let due = bug.deadline.as_ref().unwrap();
    assert_eq!((due.date_field(), due.time_field()), ("2026-12-30".into(), "14:30".into()));
    assert_eq!((bug.description.as_str(), bug.summary.as_str(), bug.checks()), ("Ça plante au démarrage.\n- [x] trouver\n- [ ] corriger", "Ça plante au démarrage.", (1, 2)));
    // Done when ticked, whatever its column
    assert!(b.columns[2].cards[0].done && !b.columns[2].done && b.columns[2].cards[0].tick == Some(Tick::Done));
    assert!(mark(BOARD, MD));
}

#[test]
fn cards_move_between_lists() {
    let v = view();
    let line = |text: &str, title: &str| v.board(text).columns.iter().flat_map(|c| &c.cards).find(|c| c.title == title).unwrap().line;
    let moved = |text: &str, title: &str, column, index| {
        let m = v.move_card(text, line(text, title), column, index, &now()).unwrap();
        let b = v.board(&m.text);
        assert_eq!(b.card(b.find(m.line).unwrap()).unwrap().title, title, "{}", m.text);
        m.text
    };
    let text = "## A\n\n- [ ] a\n- [ ] b\n  sous b\n\n## B\n\n## C\n\n- [ ] c\n";
    // To an empty list, with what is under it; the box stays as it is
    assert_eq!(moved(text, "b", 1, None), "## A\n\n- [ ] a\n\n## B\n\n- [ ] b\n  sous b\n\n## C\n\n- [ ] c\n");
    assert_eq!(moved(text, "a", 2, Some(0)), "## A\n\n- [ ] b\n  sous b\n\n## B\n\n## C\n\n- [ ] a\n- [ ] c\n");
    assert_eq!(moved(text, "a", 0, Some(1)), "## A\n\n- [ ] b\n  sous b\n- [ ] a\n\n## B\n\n## C\n\n- [ ] c\n");
    assert_eq!(v.move_card(text, 2, 0, None, &now()), None);
    // Its last card gone, a list keeps one blank line
    assert_eq!(moved("## A\n\n- [ ] a\n\n## B\n", "a", 1, None), "## A\n\n## B\n\n- [ ] a\n");
}

#[test]
fn cards_and_lists_are_added() {
    let v = view();
    assert_eq!(v.add_card("## A\n\n- [ ] a\n\n## B\n", 0, " b ").unwrap().text, "## A\n\n- [ ] a\n- [ ] b\n\n## B\n");
    assert_eq!(v.add_card("## A\n## B\n", 0, "b").unwrap().text, "## A\n\n- [ ] b\n\n## B\n");
    assert_eq!(v.add_column("## A\n\n- [ ] a\n", "En cours"), Some(("## A\n\n- [ ] a\n\n## En cours\n".into(), 1)));
    assert_eq!(v.add_column("## A\n", "A"), Some(("## A\n".into(), 0)));
    // Before the archive
    assert_eq!(v.add_column("## A\n\n***\n\n## Archive\n", "B").unwrap().0, "## A\n\n## B\n\n***\n\n## Archive\n");
    // A sub-task set in under its card, not a card of its own
    assert_eq!(v.add_task("## A\n- [ ] a\n- [ ] b\n", 1, "x").unwrap().text, "## A\n- [ ] a\n  - [ ] x\n- [ ] b\n");
}

#[test]
fn a_card_is_edited_in_its_line() {
    let v = view();
    let today = crate::agenda::day_of(2026, 12, 28);
    let people = ["alice".to_string(), "bob".into()];
    let edit = |text: &str, line, title, description, due| v.edit_card(text, line, &CardEdit { title, description, due, people: &people }, today);
    let text = "## A\n\n- [ ] a @{2026-12-30} @@{14:30} @zoé\n  vieux\n- [ ] b\n";
    assert_eq!(edit(text, 2, "Écrire #docs", "un\n\ndeux", "2027-01-15").unwrap().unwrap().text, "## A\n\n- [ ] Écrire #docs @alice @bob @{2027-01-15} @@{14:30}\n  un\n\n  deux\n- [ ] b\n");
    assert_eq!(edit(text, 2, "a", "", "").unwrap().unwrap().text, "## A\n\n- [ ] a @alice @bob\n- [ ] b\n");
    assert!(edit(text, 2, "a", "", "jamais").is_err());
}
