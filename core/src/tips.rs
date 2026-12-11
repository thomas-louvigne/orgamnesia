//! "Did you know?": the tips on the features, shared by the window and the
//! terminal. `{key}` stands for the shortcut of the action, in the active profile.

use crate::Prefs;

pub struct Tip {
    /// The action whose shortcut replaces `{key}`; the tip is left out while it has none.
    pub action: Option<&'static str>,
    pub en: &'static str,
    pub fr: &'static str,
    pub de: &'static str,
    pub es: &'static str,
    /// Where it makes sense: the window, the terminal.
    pub window: bool,
    pub terminal: bool,
    /// Whether the feature is on with these settings.
    pub on: fn(&Prefs) -> bool,
}

const fn tip(action: Option<&'static str>, en: &'static str, fr: &'static str, de: &'static str, es: &'static str,
    (window, terminal): (bool, bool), on: fn(&Prefs) -> bool) -> Tip {
    Tip { action, en, fr, de, es, window, terminal, on }
}

pub const TIPS: &[Tip] = &[
    tip(Some("quick_open"), "Type > in {key}: every command, with its shortcut.",
        "Tapez > dans {key} : toutes les commandes, avec leur raccourci.",
        "Tippe > in {key}: alle Befehle, mit ihrem Kürzel.",
        "Escribe > en {key}: todos los comandos, con su atajo.", (true, true), |_| true),
    tip(Some("quick_open"), "Type # in {key} to go to a tag.",
        "Tapez # dans {key} pour aller à un tag.",
        "Tippe # in {key}, um zu einem Tag zu gehen.",
        "Escribe # en {key} para ir a una etiqueta.", (true, true), |p| p.show_tags),
    tip(Some("switch_project"), "{key} switches project; arrows and Enter choose it.",
        "{key} change de projet ; les flèches et Entrée le choisissent.",
        "{key} wechselt das Projekt; Pfeile und Enter wählen es.",
        "{key} cambia de proyecto; las flechas e Intro lo eligen.", (true, false), |p| p.show_project),
    tip(Some("switch_project"), "{key} switches project.",
        "{key} change de projet.",
        "{key} wechselt das Projekt.",
        "{key} cambia de proyecto.", (false, true), |_| true),
    tip(Some("show_shortcuts"), "{key} shows every shortcut, with a search.",
        "{key} affiche tous les raccourcis, avec une recherche.",
        "{key} zeigt alle Kürzel, mit einer Suche.",
        "{key} muestra todos los atajos, con una búsqueda.", (true, false), |_| true),
    tip(Some("show_shortcuts"), "{key} shows every shortcut.",
        "{key} affiche tous les raccourcis.",
        "{key} zeigt alle Kürzel.",
        "{key} muestra todos los atajos.", (false, true), |_| true),
    tip(Some("project_search"), "{key} searches the whole project (regular expressions too).",
        "{key} cherche dans tout le projet (expressions régulières aussi).",
        "{key} durchsucht das ganze Projekt (auch mit regulären Ausdrücken).",
        "{key} busca en todo el proyecto (también con expresiones regulares).", (true, true), |_| true),
    tip(Some("add_tag"), "{key} adds a tag to the page.",
        "{key} ajoute un tag à la page.",
        "{key} fügt der Seite einen Tag hinzu.",
        "{key} añade una etiqueta a la página.", (true, false), |_| true),
    tip(Some("split_vertical"), "{key} splits the editor to see two pages side by side.",
        "{key} coupe l'éditeur pour voir deux pages côte à côte.",
        "{key} teilt den Editor, um zwei Seiten nebeneinander zu sehen.",
        "{key} divide el editor para ver dos páginas lado a lado.", (true, true), |_| true),
    tip(Some("page_back"), "{key} goes back to the page seen before.",
        "{key} revient à la page vue avant.",
        "{key} geht zur zuvor gesehenen Seite zurück.",
        "{key} vuelve a la página vista antes.", (true, true), |_| true),
    tip(Some("graph"), "{key} opens the graph view: the pages and their links.",
        "{key} ouvre la vue graphe : les pages et leurs liens.",
        "{key} öffnet die Graphansicht: die Seiten und ihre Links.",
        "{key} abre la vista de grafo: las páginas y sus enlaces.", (true, false), |p| p.graph),
    tip(Some("git_commit"), "{key} commits the changes of the project.",
        "{key} commite les changements du projet.",
        "{key} committet die Änderungen des Projekts.",
        "{key} confirma (commit) los cambios del proyecto.", (true, true), |p| p.git_ext),
    tip(Some("export_pdf"), "{key} exports the page to PDF.",
        "{key} exporte la page en PDF.",
        "{key} exportiert die Seite als PDF.",
        "{key} exporta la página en PDF.", (true, false), |_| true),
    tip(Some("random_page"), "{key} opens a page picked at random: old notes come back.",
        "{key} ouvre une page au hasard : de vieilles notes remontent.",
        "{key} öffnet eine zufällige Seite: alte Notizen tauchen wieder auf.",
        "{key} abre una página al azar: vuelven notas antiguas.", (true, true), |_| true),
    tip(Some("zen_mode"), "{key} switches to zen mode: only the page, full screen.",
        "{key} passe en mode zen : seulement la page, en plein écran.",
        "{key} wechselt in den Zen-Modus: nur die Seite, im Vollbild.",
        "{key} pasa al modo zen: solo la página, a pantalla completa.", (true, false), |_| true),
    tip(Some("zen_mode"), "{key} switches to zen mode: only the page.",
        "{key} passe en mode zen : seulement la page.",
        "{key} wechselt in den Zen-Modus: nur die Seite.",
        "{key} pasa al modo zen: solo la página.", (false, true), |_| true),
    tip(Some("capture"), "{key} notes an idea beside the page, in the day's page (or Inbox); {key} again closes it.",
        "{key} note une idée à côté de la page, dans celle du jour (ou Inbox) ; {key} à nouveau la referme.",
        "{key} notiert eine Idee neben der Seite, in der Seite des Tages (oder Inbox); {key} schließt sie wieder.",
        "{key} anota una idea junto a la página, en la del día (o Inbox); {key} otra vez la cierra.", (true, true), |_| true),
    tip(Some("quick_open"), "Type “template” in {key} to fill the page with a template (meeting, person, reading…).",
        "Tapez « modèle » dans {key} pour remplir la page avec un modèle (réunion, personne, lecture…).",
        "Tippe „Vorlage“ in {key}, um die Seite mit einer Vorlage zu füllen (Besprechung, Person, Lektüre…).",
        "Escribe «plantilla» en {key} para llenar la página con una plantilla (reunión, persona, lectura…).", (true, true), |_| true),
    tip(Some("quick_open"), "Type “folder” in {key}: make, rename or delete a folder of pages.",
        "Tapez « dossier » dans {key} : créer, renommer ou supprimer un dossier de pages.",
        "Tippe „Ordner“ in {key}: einen Seitenordner erstellen, umbenennen oder löschen.",
        "Escribe «carpeta» en {key}: crear, renombrar o borrar una carpeta de páginas.", (true, true), |_| true),
    tip(None, "A right click in the pages makes a folder; on a page, moves it into one (its links follow).",
        "Un clic droit dans les pages crée un dossier ; sur une page, la déplace dans un dossier (ses liens suivent).",
        "Ein Rechtsklick in den Seiten erstellt einen Ordner; auf einer Seite verschiebt er sie in einen (ihre Links folgen).",
        "Un clic derecho en las páginas crea una carpeta; en una página, la mueve a una (sus enlaces la siguen).", (true, false), |p| p.show_pages),
    tip(None, "In a link, [[dra finds Games/Dragon: a page in a folder, by its own name.",
        "Dans un lien, [[dra trouve Jeux/Dragon : une page rangée dans un dossier, par son propre nom.",
        "In einem Link findet [[dra Spiele/Drache: eine Seite in einem Ordner, über ihren eigenen Namen.",
        "En un enlace, [[dra encuentra Juegos/Dragón: una página en una carpeta, por su propio nombre.", (true, true), |_| true),
    tip(None, "Orgamnesia also runs in a terminal: orgamnesia -nw [folder or page].",
        "Orgamnesia tourne aussi dans un terminal : orgamnesia -nw [dossier ou page].",
        "Orgamnesia läuft auch in einem Terminal: orgamnesia -nw [Ordner oder Seite].",
        "Orgamnesia también funciona en una terminal: orgamnesia -nw [carpeta o página].", (true, false), |_| true),
    tip(None, "Started in the folder of a project (or below), the app opens that project: orgamnesia, or orgamnesia -nw in a terminal.",
        "Lancée dans le dossier d'un projet (ou en dessous), l'application ouvre ce projet : orgamnesia, ou orgamnesia -nw dans un terminal.",
        "Im Ordner eines Projekts (oder darunter) gestartet, öffnet die Anwendung dieses Projekt: orgamnesia, oder orgamnesia -nw in einem Terminal.",
        "Iniciada en la carpeta de un proyecto (o debajo), la aplicación abre ese proyecto: orgamnesia, u orgamnesia -nw en una terminal.", (true, true), |_| true),
    tip(None, "orgamnesia note.org opens a page in its project, or alone when it is in no project.",
        "orgamnesia note.org ouvre une page dans son projet, ou seule quand elle n'est dans aucun projet.",
        "orgamnesia notiz.org öffnet eine Seite in ihrem Projekt, oder allein, wenn sie zu keinem Projekt gehört.",
        "orgamnesia nota.org abre una página en su proyecto, o sola cuando no está en ningún proyecto.", (true, true), |_| true),
    tip(None, "A page opened alone becomes a project: the “Create a project” button of the pages frame.",
        "Une page ouverte seule devient un projet : le bouton « Créer un projet » du panneau des pages.",
        "Eine allein geöffnete Seite wird zum Projekt: die Schaltfläche „Projekt erstellen“ im Seitenrahmen.",
        "Una página abierta sola se convierte en proyecto: el botón «Crear un proyecto» del marco de páginas.", (true, false), |_| true),
    tip(None, "A page opened alone becomes a project: >create_project in the command list.",
        "Une page ouverte seule devient un projet : >create_project dans la liste des commandes.",
        "Eine allein geöffnete Seite wird zum Projekt: >create_project in der Befehlsliste.",
        "Una página abierta sola se convierte en proyecto: >create_project en la lista de comandos.", (false, true), |_| true),
    tip(None, "“Link the unlinked mentions of the page”, in the command list (>): every mention made a link at once.",
        "« Lier les mentions non liées de la page », dans la liste des commandes (>) : toutes les mentions deviennent des liens d'un coup.",
        "„Die unverlinkten Erwähnungen der Seite verlinken“, in der Befehlsliste (>): alle Erwähnungen auf einmal zu Links.",
        "«Enlazar las menciones sin enlazar de la página», en la lista de comandos (>): todas las menciones se vuelven enlaces de una vez.", (true, true), |_| true),
    tip(None, "The Unlinked mentions frame lists the pages naming this one without a link: each opens there, or becomes a link.",
        "Le cadre Mentions non liées liste les pages qui citent celle-ci sans lien : chacune s'ouvre à cet endroit, ou devient un lien.",
        "Der Rahmen Unverlinkte Erwähnungen listet die Seiten, die diese ohne Link nennen: jede öffnet sich an der Stelle, oder wird zum Link.",
        "El marco Menciones sin enlazar lista las páginas que nombran esta sin enlace: cada una se abre en ese punto, o se convierte en enlace.", (true, false), |p| p.frame_shown(crate::Frame::Mentions)),
    tip(None, "“Preview the link at the cursor”, in the command list (>): the preview of a link without the mouse.",
        "« Aperçu du lien sous le curseur », dans la liste des commandes (>) : l'aperçu d'un lien sans la souris.",
        "„Vorschau des Links am Cursor“, in der Befehlsliste (>): die Vorschau eines Links ohne Maus.",
        "«Vista previa del enlace en el cursor», en la lista de comandos (>): la vista previa de un enlace sin el ratón.", (true, true), |_| true),
    tip(Some("insert_tag_links"), "{key} inserts the list of links to the pages with some tags.",
        "{key} insère la liste des liens vers les pages qui ont certains tags.",
        "{key} fügt die Liste der Links auf die Seiten mit bestimmten Tags ein.",
        "{key} inserta la lista de enlaces a las páginas con ciertas etiquetas.", (true, true), |_| true),
    tip(None, "In the git history, the commits not pushed yet are in another colour.",
        "Dans l'historique git, les commits pas encore poussés sont d'une autre couleur.",
        "Im Git-Verlauf haben die noch nicht gepushten Commits eine andere Farbe.",
        "En el historial git, los commits aún sin push tienen otro color.", (true, false), |p| p.git_ext),
    tip(Some("terminal"), "{key} opens your shell under the editor, at the root of the project; it keeps running when hidden.",
        "{key} ouvre votre shell sous l'éditeur, à la racine du projet ; il continue de tourner une fois caché.",
        "{key} öffnet deine Shell unter dem Editor, im Wurzelordner des Projekts; sie läuft verborgen weiter.",
        "{key} abre tu shell bajo el editor, en la raíz del proyecto; sigue funcionando mientras está oculto.", (true, true), |p| p.terminal),
    tip(Some("keyboard_quit"), "{key} with no mark closes the popups and dialogs, as Escape does.",
        "{key} sans marque ferme les fenêtres et les dialogues, comme Échap.",
        "{key} ohne Marke schließt Popups und Dialoge, wie Escape.",
        "{key} sin marca cierra las ventanas emergentes y los diálogos, como Escape.", (true, true), |_| true),
    tip(None, "The frames around the editor can be moved or hidden: Settings, Display.",
        "Les cadres autour de l'éditeur se déplacent ou se masquent : Réglages, Affichage.",
        "Die Rahmen um den Editor lassen sich verschieben oder ausblenden: Einstellungen, Anzeige.",
        "Los marcos alrededor del editor se pueden mover u ocultar: Ajustes, Visualización.", (true, false), |_| true),
    tip(None, "A button, a menu or the command list recalls the shortcut of its action (Settings, Shortcuts).",
        "Un bouton, un menu ou la liste de commandes rappelle le raccourci de son action (Réglages, Raccourcis).",
        "Eine Schaltfläche, ein Menü oder die Befehlsliste erinnert an das Kürzel ihrer Aktion (Einstellungen, Tastenkürzel).",
        "Un botón, un menú o la lista de comandos recuerda el atajo de su acción (Ajustes, Atajos).", (true, false), |p| p.shortcut_tips),
];

/// The texts of the tips that make sense here (`terminal` or the window) with
/// `prefs`, in the language `lang` (`en`, `fr`, `de`, `es`; English else), `{key}`
/// replaced by `shortcut` of their action.
pub fn available(prefs: &Prefs, terminal: bool, lang: &str, shortcut: impl Fn(&str) -> Option<String>) -> Vec<String> {
    TIPS.iter()
        .filter(|t| (if terminal { t.terminal } else { t.window }) && (t.on)(prefs))
        .filter_map(|t| {
            let text = match lang { "fr" => t.fr, "de" => t.de, "es" => t.es, _ => t.en };
            match t.action {
                Some(id) => shortcut(id).map(|k| text.replace("{key}", &k)),
                None => Some(text.to_string()),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keybindings::{AppAction, EditorAction};

    /// Each tip naming an action says where its shortcut goes, in every language.
    #[test]
    fn tips_name_real_actions() {
        for t in TIPS {
            for text in [t.en, t.fr, t.de, t.es] {
                assert_eq!(text.contains("{key}"), t.action.is_some(), "{text}");
            }
            if let Some(id) = t.action { assert!(AppAction::from_id(id).is_some() || EditorAction::from_id(id).is_some(), "{id}"); }
        }
        let prefs = crate::Settings::default().prefs();
        let tui = available(&prefs, true, "en", |id| Some(id.to_string()));
        let also = |t: &String| t.contains("also runs") || t.contains("tourne aussi");
        assert!(tui.iter().any(|t| t.starts_with("random_page")) && !tui.iter().any(also));
        assert!(available(&prefs, false, "fr", |_| None).iter().any(also));
        // An editor action's shortcut too
        assert!(tui.iter().any(|t| t.starts_with("insert_tag_links")));
    }
}
