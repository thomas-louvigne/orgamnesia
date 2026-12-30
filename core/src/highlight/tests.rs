use super::*;

/// The pieces as the window's HTML writes them, to read them at a glance.
fn html(nodes: &[Node]) -> String {
    nodes.iter().map(|n| match n {
        Node::Text(t) => t.clone(),
        Node::Span { class, data, children } => format!("<{class}{}>{}</>", data.as_ref().map(|d| format!(" →{d}")).unwrap_or_default(), html(children)),
    }).collect()
}

#[test]
fn a_headline_in_pieces() {
    let d = Draw { todo: Some(TodoKeywords::parse("TODO | DONE")), ..Draw::new(Format::Org, crate::Hashtags::Off.into()) };
    assert_eq!(html(&line("** TODO Écrire *vite* :a:", &d)),
        "<h2><h-stars><h-lead>*</>*</> <todo>TODO</> Écrire <em-b><mk>*</>vite<mk>*</></> <tags>:<tag-t>a</>:</></>");
}

#[test]
fn links_in_pieces() {
    let broken = |t: &str| t == "Rien";
    let d = Draw { broken: Some(Box::new(broken)), ..Draw::new(Format::Org, crate::Hashtags::Off.into()) };
    assert_eq!(html(&line("voir [[Page][texte]] [[Rien]]", &d)),
        "voir <link><mk>[[<link-t>Page</>][</><link-d>texte</><mk>]]</></> <link to-create><mk>[[</><link-t>Rien</><mk>]]</></>");
    let md = Draw::new(Format::Markdown, crate::Hashtags::Off.into());
    assert_eq!(html(&line("[t](Ma%20page.md) `x`", &md)),
        "<link →Ma page.md><mk>[</><link-d>t</><mk>](<link-t>Ma%20page.md</>)</></> <md-code>`x`</>");
}

#[test]
fn footnotes_in_pieces() {
    let d = Draw::new(Format::Org, crate::Hashtags::Off.into());
    assert_eq!(html(&line("Voir[fn:1].", &d)), "Voir<fn>[fn:1]</>.");
    assert_eq!(html(&line("[fn:1] La *note*", &d)), "<fn fn-def>[fn:1]</> La <em-b><mk>*</>note<mk>*</></>");
    let md = Draw::new(Format::Markdown, crate::Hashtags::Off.into());
    assert_eq!(html(&line("[^1]: Note[^2]", &md)), "<fn fn-def>[^1]:</> Note<fn>[^2]</>");
}

#[test]
fn timestamps_in_pieces() {
    let d = Draw::new(Format::Org, crate::Hashtags::Off.into());
    assert_eq!(html(&line("- <2026-11-24 Tue 14:05-15:00 +1w> [[P]] [2026-11-24 mar.]", &d)),
        "- <ts><mk><</><ts-date>2026-11-24</> <ts-day>Tue</> <ts-time>14:05-15:00</> <ts-rest>+1w</><mk>></></> \
         <link><mk>[[</><link-t>P</><mk>]]</></> <ts ts-off><mk>[</><ts-date>2026-11-24</> <ts-day>mar.</><mk>]</></>");
    assert_eq!(html(&line("  SCHEDULED: <2026-11-24> DEADLINE:x", &d)),
        "  <kw>SCHEDULED:</> <ts><mk><</><ts-date>2026-11-24</><mk>></></> <kw>DEADLINE:</>x");
    assert_eq!(html(&line("NOTSCHEDULED:", &d)), "NOTSCHEDULED:");
    let md = Draw::new(Format::Markdown, crate::Hashtags::Off.into());
    assert!(html(&line("# a <2026-11-24>", &md)).contains("<ts><mk><</><ts-date>2026-11-24</><mk>></></>"));
}

#[test]
fn dates_with_slashes_are_not_italic() {
    let d = Draw::new(Format::Org, crate::Hashtags::Off.into());
    for date in ["le 12/05/26", "12/05/2026", "(2026/05/12)", "du 12/05/2026 au 13/06/2026"] {
        assert_eq!(html(&line(date, &d)), date);
    }
    assert_eq!(html(&line("*/vu/* le 12/05/26", &d)), "<em-b><mk>*</><em-i><mk>/</>vu<mk>/</></><mk>*</></> le 12/05/26");
}

#[test]
fn emphasis_over_several_lines() {
    let page = |text: &str, format| {
        let d = Draw::new(format, crate::Hashtags::Off.into());
        let cut = lines(&text.split('\n').collect::<Vec<_>>(), &d, |_| false);
        cut.iter().map(|l| html(l)).collect::<Vec<_>>().join("\n")
    };
    let md = |t: &str| page(t, Format::Markdown);
    assert_eq!(md("- un **gras\n  et\nfin** x"), "- un <em-b><mk>**</>gras</>\n<em-b>  et</>\n<em-b>fin<mk>**</></> x");
    for (m, class) in [("*", "em-i"), ("_", "em-i"), ("__", "em-b"), ("~~", "em-s")] {
        assert_eq!(md(&format!("{m}a\nb{m}")), format!("<{class}><mk>{m}</>a</>\n<{class}>b<mk>{m}</></>"));
    }
    assert_eq!(md("`a\nb`"), "<md-code>`a</>\n<md-code>b`</>");
    assert_eq!(md("> **a\n> b**"), "<md-quote>> <em-b><mk>**</>a</></>\n<md-quote><em-b>> b<mk>**</></></>");
    let org = |t: &str| page(t, Format::Org);
    for (m, class) in [("*", "em-b"), ("/", "em-i"), ("_", "em-u"), ("+", "em-s")] {
        assert_eq!(org(&format!("x {m}a\nb{m}.")), format!("x <{class}><mk>{m}</>a</>\n<{class}>b<mk>{m}</></>."));
    }
    // Not over a blank line, a headline, another item, a table…
    for t in ["**a\n\nb**", "**a\n# b**", "- **a\n- b**", "* **a\n* b**", "**a\n| b**", "**a\n> b**", "**a\n---\nb**"] {
        assert!(!md(t).contains("em-"), "{t}");
    }
    // … nor two line breaks in org-mode, in code, or within words
    for t in ["/a\nb\nc/", "- /a\n- b/", "/a\n#+x\nb/", "/a\n: b/", "#+begin_src c\n/a\nb/\n#+end_src", "a_b\nc_d", "/home\n/etc x", "le 12/05\n13/06"] {
        assert!(!org(t).contains("em-"), "{t}: {}", org(t));
    }
    // A link is read on its line only
    assert!(!org("[[a][b\nc]]").contains("link"));
}

#[test]
fn markdown_lines() {
    let md = Draw::new(Format::Markdown, crate::Hashtags::Off.into());
    assert_eq!(html(&line("---", &md)), "<kw>---</>");
    assert_eq!(html(&line("- [x] fait", &md)), "- <done>[x]</> fait");
    let lines = ["| a |", "|---|", "| b |"];
    assert_eq!(table_heads(&lines).into_iter().collect::<Vec<_>>(), [0]);
    let text = "---\ntitle: x\n---\n```\ncode\n```\nfin";
    let code = code_lines(&text.split('\n').collect::<Vec<_>>(), text);
    assert_eq!((code.get(&1), code.get(&4), code.get(&6)), (Some(&"kw"), Some(&"md-code"), None));
    // `#tags` are links in Markdown too, next to its emphasis
    let tags = Draw::new(Format::Markdown, crate::Hashtags::Dashes.into());
    assert_eq!(html(&line("un #mon_tag *ok*", &tags)), "un <link>#<link-t>mon_tag</></> <em-i><mk>*</>ok<mk>*</></>");
}

#[test]
fn quote_and_comment_blocks() {
    let lines = ["a", "#+BEGIN_QUOTE", "cité", "#+end_quote", "#+begin_comment", "caché", "#+end_comment", "#+begin_quote", "jamais fermé"];
    let b = block_lines(&lines);
    assert_eq!((b.get(&0), b.get(&1), b[&2], b.get(&3)), (None, None, "blk-quote", None));
    assert_eq!((b.get(&4), b[&5], b.get(&6)), (None, "blk-comment", None));
    assert!(!b.contains_key(&7) && !b.contains_key(&8));
}

#[test]
fn each_side_of_a_conflict_in_its_colour() {
    let d = Draw::new(Format::Org, crate::Hashtags::Off.into());
    let page = ["* A", "<<<<<<< HEAD", "mine *bold*", "", "=======", "theirs", ">>>>>>> origin/main", "after"];
    let out: Vec<String> = lines(&page, &d, |_| false).iter().map(|l| html(l)).collect();
    assert_eq!(out[1..], [
        "<conflict conflict-ours><<<<<<< HEAD</>",
        "<side-ours>mine <em-b><mk>*</>bold<mk>*</></></>",
        "",
        "<conflict>=======</>",
        "<side-theirs>theirs</>",
        "<conflict conflict-theirs>>>>>>>> origin/main</>",
        "after",
    ]);
    // diff3's common base between the two
    let page = ["<<<<<<< HEAD", "a", "||||||| base", "o", "=======", "b", ">>>>>>> x"];
    let sides: Vec<String> = lines(&page, &d, |_| false).iter().map(|l| html(l)).collect();
    assert_eq!((sides[1].as_str(), sides[3].as_str(), sides[5].as_str()), ("<side-ours>a</>", "<side-base>o</>", "<side-theirs>b</>"));
}

#[test]
fn a_conflict_indented_under_its_headline_is_seen() {
    let d = Draw::new(Format::Org, crate::Hashtags::Off.into());
    let page = ["* A", "\u{a0}\u{a0}<<<<<<< HEAD", "\u{a0}\u{a0}mine", "\u{a0}\u{a0}=======", "\u{a0}\u{a0}theirs", "\u{a0}\u{a0}>>>>>>> x"];
    let out: Vec<String> = lines(&page, &d, |_| false).iter().map(|l| html(l)).collect();
    assert!(out[1].starts_with("<conflict conflict-ours>") && out[2].starts_with("<side-ours>"), "{out:?}");
    assert!(out[3].starts_with("<conflict>") && out[4].starts_with("<side-theirs>") && out[5].starts_with("<conflict conflict-theirs>"), "{out:?}");
}

#[test]
fn an_address_is_no_emphasis() {
    let org = Draw::new(Format::Org, crate::Hashtags::Off.into());
    let md = Draw::new(Format::Markdown, crate::Hashtags::Off.into());
    for s in ["http://dfsdf.com/stuff/", "voir https://a.org/x/ et https://b.org/y/ fin", "https://a.org/_b_/*c*/d:e:"] {
        assert_eq!(html(&line(s, &org)), s);
        assert_eq!(html(&line(s, &md)), s);
    }
    // The emphasis around it stays, and is not closed inside it
    assert_eq!(html(&line("*https://a.org/x* /ici/", &org)), "<em-b><mk>*</>https://a.org/x<mk>*</></> <em-i><mk>/</>ici<mk>/</></>");
    assert_eq!(html(&line("/voir https://a.org/x ici/", &org)), "<em-i><mk>/</>voir https://a.org/x ici<mk>/</></>");
}
