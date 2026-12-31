//! Tests of a page renamed with the extension of the other format: converted.

use super::*;

#[test]
fn renamed_with_an_extension_a_page_takes_its_format() {
    let (dir, mut p) = project("format", &[
        ("Note", "#+TITLE: Ma note\n* TODO Un *mot* :doc:\n:PROPERTIES:\n:ID: n-1\n:END:\n[[Autre][ici]]\n"),
        ("Autre", "[[Note]] [[Note.org]] [[file:Note.org][f]] [[id:n-1][id]] #Note\n"),
        ("Loin", "* Loin\n"),
    ]);
    let prefs = Prefs { todo_enabled: true, ..Prefs::default() };
    let old = path_of(&p, "Note");
    let nf = p.rename(&old, "Note.md", &prefs).unwrap();
    assert_eq!((nf.name.as_str(), nf.path.ends_with("/pages/Note.md")), ("Note", true));
    assert_eq!(p.read(&nf.path).unwrap(),
        "---\ntitle: Ma note\n---\n# TODO Un **mot** :doc:\n:PROPERTIES:\n:ID: n-1\n:END:\n[[Autre|ici]]\n");
    // The links still lead to it; its original is in the trash
    assert_eq!(p.read(&path_of(&p, "Autre")).unwrap(), "[[Note]] [[Note.md]] [[file:Note.md][f]] [[Note::*Un **mot**][id]] #Note\n");
    assert!(!Path::new(&old).exists());
    assert_eq!(p.trash_list().unwrap().len(), 1);
    assert_eq!(p.files().len(), 3);
    // Back, another name and a folder at once
    let nf = p.rename(&nf.path, "Jeux/Fiche.org", &prefs).unwrap();
    assert_eq!(nf.name, "Jeux/Fiche");
    assert_eq!(p.read(&nf.path).unwrap(),
        "#+TITLE: Ma note\n* TODO Un *mot* :doc:\n:PROPERTIES:\n:ID: n-1\n:END:\n[[Autre][ici]]\n");
    assert!(p.read(&path_of(&p, "Autre")).unwrap().starts_with("[[Jeux/Fiche]] [[Jeux/Fiche.org]] [[file:Jeux/Fiche.org][f]]"));
    // Its own extension: only a name. A page with only its title: the title follows
    assert_eq!(p.rename(&nf.path, "Jeux/Suite.org", &prefs).unwrap().name, "Jeux/Suite");
    let nf = p.rename(&path_of(&p, "Loin"), "Près.md", &prefs).unwrap();
    assert_eq!(p.read(&nf.path).unwrap(), "# Près\n");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_page_is_not_converted_over_another_nor_out_of_the_project() {
    let (dir, mut p) = project("format-refused", &[("A", "* A\ntexte\n")]);
    std::fs::write(dir.join("pages/A.md"), "# Autre\n").unwrap();
    let prefs = Prefs::default();
    let org = dir.join("pages/A.org").to_string_lossy().into_owned();
    let mut p2 = Project::open(dir.to_str().unwrap(), prefs.tags(), Formats::default(), "journals", "templates").unwrap();
    assert!(matches!(p2.rename(&org, "A.md", &prefs), Err(AppError::PageExists(_))));
    assert_eq!(std::fs::read_to_string(dir.join("pages/A.md")).unwrap(), "# Autre\n");
    // Only org-mode pages read: the page would vanish from the list
    p.formats = Formats { single: true, ..Formats::default() };
    assert!(matches!(p.rename(&org, "B.md", &prefs), Err(AppError::OtherFormat(_))));
    assert_eq!(std::fs::read_to_string(&org).unwrap(), "* A\ntexte\n");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_template_is_converted_too() {
    let (dir, mut p) = project("format-template", &[]);
    std::fs::create_dir_all(dir.join("templates")).unwrap();
    std::fs::write(dir.join("templates/Fiche.org"), "#+VIEW: kanban\n\n{{états:Tâche}}\n").unwrap();
    let path = p.templates()[0].path.clone();
    let nf = p.rename(&path, "Fiche.md", &Prefs::default()).unwrap();
    assert_eq!(std::fs::read_to_string(&nf.path).unwrap(), "---\nview: kanban\n---\n\n{{états:Tâche}}\n");
    assert!(!Path::new(&path).exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn includes_follow_their_page_and_the_settings() {
    let conte = "#+INCLUDE: \"Dragon.org::*Ailes\" :only-contents t\n![[Dragon#Ailes]]\n";
    let (dir, mut p) = project("includes", &[("Dragon", "* Ailes\n"), ("Conte", conte)]);
    let (dragon, path) = (path_of(&p, "Dragon"), path_of(&p, "Conte"));
    assert_eq!(p.backlinks(&dragon, false), vec!["Conte"]);
    assert!(p.broken_links(false).is_empty());
    let mut prefs = Prefs { org_compatible: true, include_format: "obsidian".into(), ..Prefs::default() };
    p.rename(&dragon, "Jeux/Wyrm", &prefs).unwrap();
    assert_eq!(p.read(&path).unwrap(), "#+INCLUDE: \"Jeux/Wyrm.org::*Ailes\" :only-contents t\n![[Jeux/Wyrm#Ailes]]\n");
    // Compatible with org-mode: its form, whatever `include_format`; and back
    assert_eq!(p.convert_links(&prefs).unwrap(), 1);
    let org = "#+INCLUDE: \"Jeux/Wyrm.org::*Ailes\" :only-contents t\n#+INCLUDE: \"Jeux/Wyrm.org::*Ailes\"\n";
    assert_eq!(p.read(&path).unwrap(), org);
    prefs.org_compatible = false;
    p.convert_links(&prefs).unwrap();
    assert_eq!(p.read(&path).unwrap(), "#+INCLUDE: \"Jeux/Wyrm.org::*Ailes\" :only-contents t\n![[Jeux/Wyrm#Ailes]]\n");
    std::fs::remove_dir_all(dir).unwrap();
}
