//! Tests of the conversion of a page between org-mode and Markdown.

use super::*;
use crate::Hashtags;

fn md(text: &str) -> String { convert(text, Format::Org, Format::Markdown, Hashtags::Dashes.into()) }
fn org(text: &str) -> String { convert(text, Format::Markdown, Format::Org, Hashtags::Dashes.into()) }

/// The two texts are one another, both ways.
#[track_caller]
fn same(in_org: &str, in_md: &str) {
    assert_eq!(md(in_org), in_md, "to Markdown");
    assert_eq!(org(in_md), in_org, "to org-mode");
}

#[test]
fn the_top_of_the_page() {
    same("#+TITLE: Le potager\n#+DATE: 2026-12-27\n#+FILETAGS: :jardin:idée:\n#+ALIAS: Jardin, Mon potager\n#+VIEW: kanban\n\n* A\n",
         "---\ntitle: Le potager\ndate: 2026-12-27\ntags: [jardin, idée]\naliases: [Jardin, Mon potager]\nview: kanban\n---\n\n# A\n");
    same("#+TITLE: Un : deux\n* A", "---\ntitle: \"Un : deux\"\n---\n# A");
    // The states of the page, its drawer: read in both formats
    same(":PROPERTIES:\n:ID: x-1\n:END:\n#+TITLE: T\n#+TODO: A B | C\n* A Faire\n",
         "---\ntitle: T\n---\n:PROPERTIES:\n:ID: x-1\n:END:\n#+TODO: A B | C\n# A Faire\n");
    // Lists under their key, and what org-mode has no line for
    assert_eq!(org("---\ntags:\n  - a\n  - b\nauthor: \"Moi\"\nx:\n  y: 1\n---\nTexte"), "#+FILETAGS: :a:b:\n#+AUTHOR: Moi\n# x:\n#   y: 1\nTexte");
    assert_eq!(md("Texte\n#+TITLE: non"), "Texte\n#+TITLE: non");
}

#[test]
fn headlines_and_tasks() {
    same("* TODO [#A] Écrire :doc:urgent:\nSCHEDULED: <2026-12-27 dim. +1w>\n:LOGBOOK:\n- note *x*\n:END:\n** DONE Relire\n",
         "# TODO [#A] Écrire :doc:urgent:\nSCHEDULED: <2026-12-27 dim. +1w>\n:LOGBOOK:\n- note *x*\n:END:\n## DONE Relire\n");
    assert_eq!(org("## Titre ##\n# C#\n# Note 10:30:"), "** Titre\n* C#\n* Note 10:30:");
    same("- [ ] un\n- [X] deux\n  1. sous\n  2) suite", "- [ ] un\n- [x] deux\n  1. sous\n  2) suite");
    // `* ` would be a headline
    assert_eq!(org("* un\n  * deux\n+ trois"), "- un\n  - deux\n+ trois");
}

#[test]
fn emphasis_and_code() {
    same("Du *gras*, de l'/italique/, du +barré+, du _souligné_, du =code= et */les deux/*.",
         "Du **gras**, de l'*italique*, du ~~barré~~, du <u>souligné</u>, du `code` et ***les deux***.");
    same("Un *gras sur\ndeux lignes* fini", "Un **gras sur\ndeux lignes** fini");
    same("~a = b~", "`a = b`");
    same("Ligne\\\\\nsuite", "Ligne\\\nsuite");
    assert_eq!(org("Ligne  \nsuite  "), "Ligne \\\\\nsuite  ");
    same("(=.git=…), =assets/=, «*mot*»", "(`.git`…), `assets/`, «**mot**»");
    // No emphasis in paths, names, addresses, dates, placeholders
    for plain in ["src/app/main.rs et a_b_c", "5 * 3 * 2 / 1", "https://a.fr/x_y_z/*b*", "{{états:_x_}} <2026-12-27 dim.>"] {
        same(plain, plain);
    }
    assert_eq!(org("un \\*mot\\* et __gras__ et *ital **gras** x*"), "un *mot* et *gras* et /ital *gras* x/");
}

#[test]
fn links_images_and_footnotes() {
    same("[[Page]] [[Page][texte]] [[Page::*Titre][là]] [[*Ici]]", "[[Page]] [[Page|texte]] [[Page#Titre|là]] [[*Ici]]");
    same("[[https://a.fr/x_1][un /site/]] et [[../assets/mon doc.pdf][doc]]", "[un *site*](https://a.fr/x_1) et [doc](../assets/mon%20doc.pdf)");
    assert_eq!(md("[[https://a.fr]] ([[https://a.fr]]) [[file:../a.pdf]] [[id:x-1][là]]"), "https://a.fr (<https://a.fr>) [a.pdf](../a.pdf) [[id:x-1|là]]");
    assert_eq!(org("[t](Page.md) [t](#mon-titre) [t](https://a.fr \"Titre\") [![b](b.svg)](https://a.fr)"),
        "[[Page.md][t]] [[*mon titre][t]] [[https://a.fr][t]] [[https://a.fr][b.svg]]");
    same("[[../assets/a.png]]\nvoir", "![](../assets/a.png)\nvoir");
    same("#+CAPTION: Un chat\n#+ATTR_ORG: :width 300\n[[../assets/a.png]]", "![Un chat|300](../assets/a.png)");
    assert_eq!(org("![[photo.png|300x200]]"), "#+ATTR_ORG: :width 300\n[[photo.png]]");
    same("Un[fn:1] et[fn:: en *ligne*]\n\n[fn:1] La note", "Un[^1] et^[en **ligne**]\n\n[^1]: La note");
    same("[[Page][sur deux\nlignes]]", "[[Page][sur deux\nlignes]]");
    assert_eq!(org("[x]( pas un lien )"), "[x]( pas un lien )");
    // The links Markdown pages are not read with are not written
    let mut tags: TagSyntax = Hashtags::Dashes.into();
    tags.md_links = crate::links::LinkSyntax::NONE;
    assert_eq!(convert("[[P::*T][x]] [[https://a.fr][y]]", Format::Org, Format::Markdown, tags), "[[P::*T][x]] [[https://a.fr][y]]");
}

#[test]
fn blocks() {
    same("#+BEGIN_SRC rust\n,* pas un titre\nlet a = *b;\n#+END_SRC", "```rust\n* pas un titre\nlet a = *b;\n```");
    same("#+BEGIN_EXAMPLE\n# x\n#+END_EXAMPLE", "```\n# x\n```");
    same("#+BEGIN_QUOTE\nUn *mot*\n\n- a\n#+END_QUOTE", "> Un **mot**\n>\n> - a");
    same("# une remarque\n#+BEGIN_COMMENT\nsur *deux*\nlignes\n#+END_COMMENT", "<!-- une remarque -->\n<!--\nsur *deux*\nlignes\n-->");
    same("#+BEGIN: links\n- [[A]]\n#+END:\n#+BEGIN: links :tags \"a+b\"\n#+END:", "<!-- links -->\n- [[A]]\n<!-- /links -->\n<!-- links tags=\"a+b\" -->\n<!-- /links -->");
    assert_eq!(md(": un\n: deux"), "```\nun\ndeux\n```");
    assert_eq!(md("#+begin_src md\n```\n#+end_src"), "~~~md\n```\n~~~");
    // Never closed: text in org-mode, up to the end in Markdown
    assert_eq!(md("#+BEGIN_SRC\n*a*"), "#+BEGIN_SRC\n**a**");
    assert_eq!(org("```\n* a"), "#+BEGIN_EXAMPLE\n,* a\n#+END_EXAMPLE");
    assert_eq!(md("a\n-----\n\n-----"), "a\n***\n\n---");
    assert_eq!(org("a\n***\n\n---"), "a\n-----\n\n-----");
}

#[test]
fn tables() {
    same("| Nom   | Prix |\n|-------+------|\n| *Thé* | 3    |", "| Nom     | Prix |\n|---------|------|\n| **Thé** | 3    |");
    same("| a   | b   |\n|-----+-----|\n| <c> | <r> |\n| 1   | 2   |", "| a   | b   |\n|:---:|----:|\n| 1   | 2   |");
    // A rule above the header, none at all; a bar in a cell
    assert_eq!(md("|---+---|\n| a | b |\n|---+---|\n| c | d |"), "| a   | b   |\n|-----|-----|\n| c   | d   |");
    assert_eq!(md("| a | [[P][x]] |"), "| a   | [[P][x]] |\n|-----|----------|");
    assert_eq!(org("| [[P|x]] | `a\\|b` |\n|---|---|"), "| [[P][x]] | =a\\vert{}b= |\n|----------+-------------|");
}

#[test]
fn line_ends_are_kept() {
    assert_eq!(md("* A\r\n*b*\r\n"), "# A\r\n**b**\r\n");
    assert_eq!(md(""), "");
    assert_eq!(org("\n\nTexte\n"), "\n\nTexte\n");
}
