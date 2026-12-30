pub use orgamnesia_core::keybindings::*;

// ─── Groups (settings tab, cheat sheet) ───────────────────────────────────────

/// Application actions about the editor panes; shown in their own section.
pub const SPLIT_ACTIONS: &[AppAction] = &[
    AppAction::SplitVertical, AppAction::SplitHorizontal, AppAction::CloseSplit,
    AppAction::SingleWindow, AppAction::OtherWindow,
];

/// Editor actions of the selection marker; shown in their own section.
pub const MARK_ACTIONS: &[EditorAction] = &[EditorAction::SetMark, EditorAction::KeyboardQuit];

/// Application actions of the git extension; shown in their own section.
pub const GIT_ACTIONS: &[AppAction] = &[AppAction::GitCommit, AppAction::GitPull, AppAction::GitPush, AppAction::GitHistory, AppAction::GitDiff];
/// The actions of the journal extension, left out while it is off.
pub const JOURNAL_ACTIONS: &[AppAction] = &[AppAction::Journal, AppAction::JournalPrevious, AppAction::JournalNext];

/// Editor actions of the TODO states; shown in their own section.
pub const TODO_ACTIONS: &[EditorAction] = &[EditorAction::TodoNext, EditorAction::TodoPrev, EditorAction::Schedule, EditorAction::Deadline];

/// Label key of a built-in profile.
pub fn preset_label_key(preset: &str) -> &'static str {
    match preset {
        "emacs" => "preset_emacs",
        _       => "preset_classic",
    }
}

/// Name of the active profile: a built-in one's label, or a custom one's name.
pub fn profile_name(kb: &Keybindings, lang: crate::i18n::Lang) -> String {
    let active = kb.resolved_active();
    match kb.profiles.iter().find(|p| p.id == active) {
        Some(p) => p.name.clone(),
        None => crate::i18n::t(preset_label_key(&active), lang).to_string(),
    }
}

/// First shortcut of the action `id` (application or editor), shown ("Ctrl+W").
pub fn first_shortcut(kb: &Keybindings, id: &str) -> Option<String> {
    kb.app.get(id).or_else(|| kb.editor.get(id))?
        .iter().find(|b| !b.is_empty()).map(|b| display(b))
}

// ─── Matching / capture / display ─────────────────────────────────────────────

// A binding is one key combination ("ctrl+s") or a chord of several, separated
// by spaces ("ctrl+x ctrl+s"): the keys are pressed one after the other.

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Scope { App, Editor }

#[derive(Debug, Clone, PartialEq)]
pub enum Resolution {
    /// The key (or completed chord) triggers this action.
    Action(Scope, String),
    /// First key(s) of a chord: waiting for the next one. Carries the keys so far.
    Pending(String),
    /// A chord was started and the key that followed matches nothing, or it was cancelled.
    Aborted,
    /// Not a shortcut.
    None,
}

/// A chord is dropped when its next key takes longer than this (ms).
const CHORD_TIMEOUT_MS: f64 = 4000.0;

#[derive(Default)]
struct ChordState {
    pending: Vec<String>,
    at: f64,
    /// Last event resolved, so the editor and the global handler, which both see
    /// the same event, don't advance a chord twice.
    last_ts: f64,
    last_key: String,
    last: Option<Resolution>,
}

thread_local! {
    static CHORD: std::cell::RefCell<ChordState> = Default::default();
    /// What each physical key types (with Shift or not), learned from the keys
    /// pressed: on a Mac, the key an Option combination is made with, as the
    /// keyboard's layout has it (Option+W types ∑).
    static TYPED: std::cell::RefCell<std::collections::HashMap<(String, bool), String>> = Default::default();
    static MAC: bool = web_sys::window()
        .and_then(|w| w.navigator().platform().ok())
        .is_some_and(|p| p.starts_with("Mac"));
}

/// Whether the application runs on a Mac.
pub fn is_mac() -> bool {
    MAC.with(|m| *m)
}

/// Whether the shortcuts are those of the Emacs profile.
fn is_emacs(kb: &Keybindings) -> bool {
    kb.editor_preset == "emacs"
}

/// Resolve a key press against the application and editor bindings, tracking
/// multi-key chords. Safe to call several times for the same event.
pub fn resolve(kb: &Keybindings, event: &web_sys::KeyboardEvent) -> Resolution {
    let ts = event.time_stamp();
    let key = event.key();
    CHORD.with(|c| {
        let mut c = c.borrow_mut();
        if c.last_ts == ts && c.last_key == key && let Some(r) = &c.last { return r.clone(); }
        let res = resolve_step(&mut c, kb, event, ts);
        c.last_ts = ts;
        c.last_key = key;
        c.last = Some(res.clone());
        res
    })
}

fn resolve_step(c: &mut ChordState, kb: &Keybindings, event: &web_sys::KeyboardEvent, ts: f64) -> Resolution {
    // On a Mac, Cmd in the Emacs profile does what it does in the classic one
    // (Cmd+S saves, Cmd+Z undoes), as in Emacs on a Mac: Ctrl is Emacs'
    if is_mac() && is_emacs(kb) && event.meta_key() && !event.ctrl_key() {
        let was_chord = !c.pending.is_empty();
        c.pending.clear();
        return match mac_command(event) {
            Some((scope, id)) => Resolution::Action(scope, id),
            None if was_chord => Resolution::Aborted,
            None => Resolution::None,
        };
    }
    // A bare modifier is just the start of a combination
    let Some(token) = capture_from_event(event, is_emacs(kb)) else { return Resolution::None };
    chord_step(c, kb, token, ts)
}

/// One key (`token`, as `capture_from_event` writes it) pressed at `ts` (ms),
/// against the bindings and the chord begun in `c`.
fn chord_step(c: &mut ChordState, kb: &Keybindings, token: String, ts: f64) -> Resolution {
    if !c.pending.is_empty() && ts - c.at > CHORD_TIMEOUT_MS {
        c.pending.clear();
    }
    if !c.pending.is_empty() && token == "Escape" {
        c.pending.clear();
        return Resolution::Aborted;
    }
    let mut seq = c.pending.clone();
    seq.push(token);
    let seq_str = seq.join(" ");

    let tables = [(Scope::Editor, &kb.editor), (Scope::App, &kb.app)];
    let find = |seq_str: &str| -> Option<(Scope, String)> {
        for (scope, map) in tables {
            for (id, binds) in map {
                if binds.iter().any(|b| b == seq_str) {
                    return Some((scope, id.clone()));
                }
            }
        }
        None
    };
    if let Some((scope, id)) = find(&seq_str) {
        c.pending.clear();
        return Resolution::Action(scope, id);
    }
    // Emacs users often keep Ctrl held through a chord (`C-x C-o` for `C-x o`):
    // when the key after the first one matches nothing with Ctrl, try it without.
    if !c.pending.is_empty() && let Some(bare) = seq.last().and_then(|t| t.strip_prefix("ctrl+")) {
        let relaxed = format!("{} {}", c.pending.join(" "), bare);
        if let Some((scope, id)) = find(&relaxed) {
            c.pending.clear();
            return Resolution::Action(scope, id);
        }
    }
    let prefix = format!("{seq_str} ");
    let is_prefix = tables.iter().any(|(_, map)| {
        map.values().flatten().any(|b| b.starts_with(&prefix))
    });
    if is_prefix {
        c.pending = seq;
        c.at = ts;
        return Resolution::Pending(display(&seq_str));
    }
    let was_chord = !c.pending.is_empty();
    c.pending.clear();
    if was_chord { Resolution::Aborted } else { Resolution::None }
}

/// The action of the classic profile's Ctrl shortcut for this Cmd one, if any.
fn mac_command(event: &web_sys::KeyboardEvent) -> Option<(Scope, String)> {
    let token = capture_from_event(event, false)?;
    [(Scope::Editor, preset_editor("classic")), (Scope::App, preset_app("classic"))]
        .into_iter()
        .find_map(|(scope, map)| {
            map.into_iter().find(|(_, binds)| binds.contains(&token)).map(|(id, _)| (scope, id))
        })
}

/// Run `f` after `ms` milliseconds.
pub fn after_ms(ms: i32, f: impl FnOnce() + 'static) {
    if let Some(w) = web_sys::window() {
        let cb = wasm_bindgen::closure::Closure::once_into_js(f);
        let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(
            wasm_bindgen::JsCast::unchecked_ref(&cb), ms);
    }
}

/// Returns true if the keyboard event matches a binding string like "ctrl+shift+n".
pub fn key_matches(event: &web_sys::KeyboardEvent, binding: &str) -> bool {
    if binding.is_empty() { return false; }
    let parts: Vec<&str> = binding.split('+').collect();
    let Some(key) = parts.last() else { return false };
    let need_ctrl  = parts.contains(&"ctrl");
    let need_shift = parts.contains(&"shift");
    let need_alt   = parts.contains(&"alt");
    let ev_key = event_key(event);
    let ev_key_norm = match ev_key.as_str() {
        " " => "space".to_string(),
        k if k.len() == 1 => k.to_lowercase(),
        _ => ev_key,
    };
    event.ctrl_key()  == need_ctrl
        && event.shift_key() == need_shift
        && event.alt_key()   == need_alt
        && ev_key_norm == *key
}

/// `key` of the event. Shift+Tab is the `ISO_Left_Tab` key under GTK, which
/// WebKitGTK may not report as "Tab": go by the physical key.
fn event_key(event: &web_sys::KeyboardEvent) -> String {
    if event.code() == "Tab" { "Tab".to_string() } else { event.key() }
}

/// Best-effort key name from a physical `KeyboardEvent.code` ("KeyA" -> "a", "Minus" -> "-").
fn key_from_code(code: &str) -> Option<String> {
    if let Some(l) = code.strip_prefix("Key") { return Some(l.to_lowercase()); }
    if let Some(d) = code.strip_prefix("Digit") { return Some(d.to_string()); }
    Some(match code {
        "Space" => "space", "Minus" => "-", "Equal" => "=", "Comma" => ",", "Period" => ".", "Slash" => "/",
        "Semicolon" => ";", "Quote" => "'", "Backquote" => "`", "Backslash" => "\\",
        "BracketLeft" => "[", "BracketRight" => "]",
        _ => return None,
    }.to_string())
}

/// Builds a binding string from a KeyboardEvent (returns None for bare modifiers).
/// On a Mac, Cmd counts as Ctrl outside the `emacs` profile; in it Option is
/// Emacs' Meta: the combination is made with the key held, not the sign it types.
pub fn capture_from_event(event: &web_sys::KeyboardEvent, emacs: bool) -> Option<String> {
    let mut key = event_key(event);
    if matches!(key.as_str(), "Control" | "Shift" | "Alt" | "Meta") {
        return None;
    }
    let code = event.code();
    let shift = event.shift_key();
    if !event.ctrl_key() && !event.alt_key() && !event.meta_key() && key.chars().count() == 1 {
        TYPED.with(|t| t.borrow_mut().insert((code.clone(), shift), key.clone()));
    }
    let mac = is_mac();
    // Some layouts/input methods report no usable `key` while a modifier is held:
    // fall back to the physical key.
    if matches!(key.as_str(), "Unidentified" | "Dead") || (mac && emacs && event.alt_key() && !key.is_ascii()) {
        key = TYPED.with(|t| t.borrow().get(&(code.clone(), shift)).cloned())
            .or_else(|| key_from_code(&code))?;
    }
    let mut parts: Vec<String> = Vec::new();
    if event.ctrl_key() || (mac && !emacs && event.meta_key()) { parts.push("ctrl".into()); }
    if event.shift_key() { parts.push("shift".into()); }
    if event.alt_key()   { parts.push("alt".into()); }
    let key_part = match key.as_str() {
        " " => "space".to_string(),
        k if k.len() == 1 => k.to_lowercase(),
        _ => key,
    };
    parts.push(key_part);
    Some(parts.join("+"))
}

/// Returns a human-readable label ("ctrl+k" → "Ctrl+K", "ctrl+x ctrl+s" → "Ctrl+X Ctrl+S").
pub fn display(binding: &str) -> String {
    if binding.is_empty() { return "—".into(); }
    binding.split_whitespace().map(display_combo).collect::<Vec<_>>().join(" ")
}

fn display_combo(binding: &str) -> String {
    binding.split('+')
        .map(|p| match p {
            "ctrl"  => "Ctrl".to_string(),
            "shift" => "Shift".to_string(),
            "alt"   => "Alt".to_string(),
            "ArrowLeft"  => "←".to_string(),
            "ArrowRight" => "→".to_string(),
            "ArrowUp"    => "↑".to_string(),
            "ArrowDown"  => "↓".to_string(),
            k       => {
                let mut c = k.chars();
                match c.next() {
                    None    => String::new(),
                    Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                }
            }
        })
        .collect::<Vec<_>>()
        .join("+")
}

// ─── Recalling shortcuts ──────────────────────────────────────────────────────

thread_local! {
    static SHOWN: std::cell::RefCell<std::collections::HashMap<String, u8>> = Default::default();
    static TOASTS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Recall the shortcut of the action `id`, used without it (a click, the command
/// list): in the status bar and a toast, three times at most per action and per
/// session, while the setting is on.
pub fn recall_shortcut(ctx: crate::state::AppCtx, id: &str) {
    use leptos::prelude::*;
    if !ctx.pref_untracked(|p| p.shortcut_tips) { return; }
    let Some(keys) = ctx.keybindings.with_untracked(|kb| first_shortcut(kb, id)) else { return };
    let fresh = SHOWN.with_borrow_mut(|shown| {
        let n = shown.entry(id.to_string()).or_insert(0);
        *n += 1;
        *n <= 3
    });
    if !fresh { return; }
    let lang = ctx.lang.get_untracked();
    let label = APP_ACTIONS.iter().find(|a| a.id == id).map(|a| a.label_key)
        .or_else(|| EDITOR_ACTIONS.iter().find(|a| a.id == id).map(|a| a.label_key))
        .map(|k| crate::i18n::t(k, lang).to_string());
    let tip = crate::i18n::t("shortcut_tip", lang);
    ctx.notify(match &label {
        Some(label) => format!("{tip} {label} — {keys}"),
        None => format!("{tip} {keys}"),
    });
    let n = TOASTS.get() + 1;
    TOASTS.set(n);
    ctx.ui.key_toast.set(Some((n, label, keys)));
    // Hidden after a while, unless another one took its place
    set_timeout(move || if ctx.ui.key_toast.with_untracked(|t| t.as_ref().is_some_and(|t| t.0 == n)) {
        ctx.ui.key_toast.set(None);
    }, std::time::Duration::from_secs(5));
}

/// The key caps of a shortcut as shown ("Ctrl+W", "Ctrl+X 3", "Ctrl++"):
/// `Some(key)` for a key, `None` for the "+" between two keys of a chord step.
pub fn key_caps(keys: &str) -> Vec<Option<String>> {
    let mut caps = Vec::new();
    for step in keys.split(' ').filter(|s| !s.is_empty()) {
        // "Ctrl++": the last "+" is the key itself
        let (mods, last) = match step.strip_suffix("++") {
            Some(m) => (m, "+"),
            None => step.rsplit_once('+').unwrap_or(("", step)),
        };
        for m in mods.split('+').filter(|m| !m.is_empty()) {
            caps.push(Some(m.to_string()));
            caps.push(None);
        }
        caps.push(Some(last.to_string()));
    }
    caps
}

/// A button or menu item with a `data-shortcut` (the id of an action) clicked
/// with the mouse recalls the shortcut of that action (`recall_shortcut`).
pub fn listen_tips(ctx: crate::state::AppCtx) {
    use wasm_bindgen::{closure::Closure, JsCast};
    let on_click = Closure::<dyn Fn(web_sys::MouseEvent)>::new(move |e: web_sys::MouseEvent| {
        // `detail` 0: Enter or Space on the button, or a click made by the app; the keyboard is already used
        if e.detail() == 0 { return; }
        let Some(el) = e.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            .and_then(|t| t.closest("[data-shortcut]").ok().flatten()) else { return };
        if let Some(id) = el.get_attribute("data-shortcut") { recall_shortcut(ctx, &id); }
    });
    let Some(window) = web_sys::window() else { return };
    let _ = window.add_event_listener_with_callback_and_bool("click", on_click.as_ref().unchecked_ref(), true);
    on_click.forget(); // as long as the app
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_caps_of_shortcuts() {
        let caps = |k: &str| key_caps(k).into_iter().map(|c| c.unwrap_or("·".into())).collect::<Vec<_>>().join(" ");
        assert_eq!(caps("Ctrl+W"), "Ctrl · W");
        assert_eq!(caps("Ctrl+Alt+V"), "Ctrl · Alt · V");
        assert_eq!(caps("Ctrl++"), "Ctrl · +");
        assert_eq!(caps("Ctrl+X 3"), "Ctrl · X 3");
        assert_eq!(caps("F5"), "F5");
    }

    fn kb() -> Keybindings {
        let mut kb = Keybindings::default();
        kb.app.clear();
        kb.editor.clear();
        kb.app.insert("save".into(), vec!["ctrl+x ctrl+s".into()]);
        kb.app.insert("other".into(), vec!["ctrl+x o".into()]);
        kb.editor.insert("undo".into(), vec!["ctrl+z".into(), String::new()]);
        kb
    }

    fn press(c: &mut ChordState, kb: &Keybindings, keys: &[(&str, f64)]) -> Vec<Resolution> {
        keys.iter().map(|(k, ts)| chord_step(c, kb, k.to_string(), *ts)).collect()
    }

    #[test]
    fn single_keys_and_chords() {
        let (kb, mut c) = (kb(), ChordState::default());
        assert_eq!(press(&mut c, &kb, &[("ctrl+z", 0.0)]), [Resolution::Action(Scope::Editor, "undo".into())]);
        assert_eq!(press(&mut c, &kb, &[("a", 0.0)]), [Resolution::None]);
        assert_eq!(press(&mut c, &kb, &[("ctrl+x", 0.0), ("ctrl+s", 10.0)]),
            [Resolution::Pending("Ctrl+X".into()), Resolution::Action(Scope::App, "save".into())]);
    }

    #[test]
    fn ctrl_held_through_a_chord() {
        let (kb, mut c) = (kb(), ChordState::default());
        assert_eq!(press(&mut c, &kb, &[("ctrl+x", 0.0), ("ctrl+o", 10.0)])[1], Resolution::Action(Scope::App, "other".into()));
    }

    #[test]
    fn chords_abort() {
        let (kb, mut c) = (kb(), ChordState::default());
        // Escape, a key bound to nothing, or a key coming too late
        assert_eq!(press(&mut c, &kb, &[("ctrl+x", 0.0), ("Escape", 1.0)])[1], Resolution::Aborted);
        assert_eq!(press(&mut c, &kb, &[("ctrl+x", 0.0), ("q", 1.0)])[1], Resolution::Aborted);
        assert_eq!(press(&mut c, &kb, &[("ctrl+x", 0.0), ("ctrl+s", CHORD_TIMEOUT_MS + 1.0)])[1], Resolution::None);
        assert!(c.pending.is_empty());
    }

    #[test]
    fn labels() {
        assert_eq!(display("ctrl+shift+k"), "Ctrl+Shift+K");
        assert_eq!(display("ctrl+x ctrl+s"), "Ctrl+X Ctrl+S");
        assert_eq!(display("alt+ArrowUp"), "Alt+↑");
        assert_eq!(display(""), "—");
        assert_eq!(preset_label_key("emacs"), "preset_emacs");
        assert_eq!(preset_label_key("anything"), "preset_classic");
    }

    #[test]
    fn keys_from_physical_codes() {
        assert_eq!(key_from_code("KeyA").as_deref(), Some("a"));
        assert_eq!(key_from_code("Digit7").as_deref(), Some("7"));
        assert_eq!(key_from_code("BracketLeft").as_deref(), Some("["));
        assert_eq!(key_from_code("F5"), None);
    }

    #[test]
    fn first_shortcut_skips_empty_bindings() {
        let mut kb = kb();
        kb.editor.insert("undo".into(), vec![String::new(), "ctrl+z".into()]);
        assert_eq!(first_shortcut(&kb, "undo").as_deref(), Some("Ctrl+Z"));
        assert_eq!(first_shortcut(&kb, "save").as_deref(), Some("Ctrl+X Ctrl+S"));
        assert_eq!(first_shortcut(&kb, "nope"), None);
    }
}
