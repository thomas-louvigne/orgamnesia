//! The terminal under the editor (terminal extension): xterm.js (`public/xterm/`)
//! drawing the user's shell, which runs in the backend. It slides down into
//! view by its shortcut and back out the same way; the shell keeps running
//! while hidden, and is started again after an `exit`.

use std::{cell::{Cell, RefCell}, rc::Rc};

use leptos::{html, prelude::*};
use serde::Serialize;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;

use crate::{components::project_search::focus_editor, i18n::t, invoke, state::{AppCtx, Drag}};

#[wasm_bindgen]
extern "C" {
    /// xterm.js' `Terminal`.
    #[wasm_bindgen(js_name = Terminal)]
    type XTerm;
    #[wasm_bindgen(catch, constructor, js_class = "Terminal")]
    fn new(options: &JsValue) -> Result<XTerm, JsValue>;
    #[wasm_bindgen(catch, method)]
    fn open(this: &XTerm, parent: &web_sys::HtmlElement) -> Result<(), JsValue>;
    #[wasm_bindgen(catch, method)]
    fn write(this: &XTerm, data: &str) -> Result<(), JsValue>;
    #[wasm_bindgen(method, js_name = onData)]
    fn on_data(this: &XTerm, f: &Closure<dyn FnMut(String)>);
    #[wasm_bindgen(method, js_name = onResize)]
    fn on_resize(this: &XTerm, f: &Closure<dyn FnMut(JsValue)>);
    #[wasm_bindgen(method, js_name = attachCustomKeyEventHandler)]
    fn custom_keys(this: &XTerm, f: &Closure<dyn FnMut(web_sys::KeyboardEvent) -> bool>);
    #[wasm_bindgen(catch, method, js_name = loadAddon)]
    fn load_addon(this: &XTerm, addon: &JsValue) -> Result<(), JsValue>;
    #[wasm_bindgen(catch, method)]
    fn focus(this: &XTerm) -> Result<(), JsValue>;
    #[wasm_bindgen(catch, method)]
    fn dispose(this: &XTerm) -> Result<(), JsValue>;
    #[wasm_bindgen(method, getter)]
    fn cols(this: &XTerm) -> u16;
    #[wasm_bindgen(method, getter)]
    fn rows(this: &XTerm) -> u16;
}

#[wasm_bindgen]
extern "C" {
    /// `@xterm/addon-fit`: as many rows and columns as the element holds.
    #[wasm_bindgen(js_namespace = FitAddon, js_name = FitAddon)]
    type Fit;
    #[wasm_bindgen(catch, constructor, js_namespace = FitAddon, js_class = "FitAddon")]
    fn new() -> Result<Fit, JsValue>;
    #[wasm_bindgen(catch, method)]
    fn fit(this: &Fit) -> Result<(), JsValue>;

    /// `@xterm/addon-unicode11`: the widths of Unicode 11 (emoji, symbols), as
    /// the shell counts them; else the prompt and the cursor drift apart.
    #[wasm_bindgen(js_namespace = Unicode11Addon, js_name = Unicode11Addon)]
    type Unicode11;
    #[wasm_bindgen(catch, constructor, js_namespace = Unicode11Addon, js_class = "Unicode11Addon")]
    fn new() -> Result<Unicode11, JsValue>;
}

/// The terminal drawn, and the closures it calls (dropped after it).
struct Live {
    term: XTerm,
    fit: Fit,
    _data: Closure<dyn FnMut(String)>,
    _resize: Closure<dyn FnMut(JsValue)>,
    _keys: Closure<dyn FnMut(web_sys::KeyboardEvent) -> bool>,
}

// Every call into xterm.js is `catch`: a JS exception thrown through wasm skips
// the Rust drops, leaving the running task borrowed ("RefCell already borrowed"
// at its next poll, a crash)
thread_local! {
    static LIVE: RefCell<Option<Live>> = const { RefCell::new(None) };
}

/// Whether `e` is a shortcut of the terminal's action (a single key: a chord
/// would be typed into the shell).
pub fn is_toggle(ctx: AppCtx, e: &web_sys::KeyboardEvent) -> bool {
    ctx.keybindings.with_untracked(|kb| kb.app_binds("terminal").iter()
        .any(|b| !b.contains(' ') && crate::keybindings::key_matches(e, b)))
}

/// Whether the keyboard is in the terminal.
pub fn has_focus() -> bool {
    web_sys::window().and_then(|w| w.document()).and_then(|d| d.active_element())
        .is_some_and(|el| el.closest(".terminal-panel").ok().flatten().is_some())
}

/// The terminal's action: shown or hidden, when the extension is on.
pub fn toggle(ctx: AppCtx) {
    if !ctx.pref_untracked(|p| p.terminal) {
        ctx.notify_t("terminal_off", "");
    } else {
        ctx.ui.terminal.update(|shown| *shown = !*shown);
    }
}

/// What the shell writes, and its end, for the whole life of the app.
pub fn listen(ctx: AppCtx) {
    invoke::listen(invoke::TERMINAL_OUTPUT, |text: String| LIVE.with_borrow(|live| {
        if let Some(live) = live { let _ = live.term.write(&text); }
    }));
    invoke::listen(invoke::TERMINAL_EXIT, move |_: ()| {
        stop();
        if ctx.ui.terminal.get_untracked() {
            ctx.ui.terminal.set(false);
            focus_editor();
        }
    });
}

fn stop() {
    if let Some(live) = LIVE.take() { let _ = live.term.dispose(); }
}

/// The sizes of `term`, given to the shell.
fn send_size(term: &XTerm) {
    let (cols, rows) = (term.cols(), term.rows());
    spawn_local(async move { let _ = invoke::terminal_resize(cols, rows).await; });
}

const NERD_FONTS: &str = "'JetBrainsMono Nerd Font', 'JetBrainsMono NF', 'MesloLGS NF', 'MesloLGS Nerd Font', \
    'FiraCode Nerd Font', 'Hack Nerd Font', 'CaskaydiaCove Nerd Font', 'FantasqueSansM Nerd Font Mono', 'Symbols Nerd Font Mono'";

/// The colours and font of the theme in effect, for xterm.js.
fn options(host: &web_sys::HtmlElement) -> JsValue {
    let style = web_sys::window().and_then(|w| w.get_computed_style(host).ok().flatten());
    let var = |name: &str| style.as_ref().and_then(|s| s.get_property_value(name).ok())
        .map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    let mut theme = serde_json::Map::new();
    for (key, name) in [("background", "--bg"), ("foreground", "--fg"), ("cursor", "--accent"), ("selectionBackground", "--bg3")] {
        if let Some(v) = var(name) { theme.insert(key.into(), v.into()); }
    }
    // A Nerd Font first, when installed: the prompts of oh-my-zsh, starship or
    // powerlevel10k draw with its symbols, missing from the app's own font
    let font = format!("{NERD_FONTS}, {}", var("--font-mono").unwrap_or_else(|| "monospace".into()));
    let options = serde_json::json!({
        "fontFamily": font,
        "fontSize": 13,
        "cursorBlink": true,
        // `unicode`, for the Unicode 11 widths, is one of xterm.js' proposed APIs
        "allowProposedApi": true,
        "theme": theme,
    });
    // A plain object, as xterm.js reads it (a JSON map is a JS `Map` by default)
    options.serialize(&serde_wasm_bindgen::Serializer::json_compatible()).unwrap_or(JsValue::UNDEFINED)
}

/// What was typed, for the shell. On a keyboard with dead keys (US international),
/// WebKitGTK gives the accent alone for a quote followed by a letter that takes none
/// (`"t`: `¨t`): the quote typed. A longer text (pasted) is left as it is.
fn quotes(typed: &str) -> String {
    if typed.chars().count() > 4 { return typed.to_string(); }
    let rest = typed.trim_start_matches(['´', '¨']);
    typed[..typed.len() - rest.len()].replace('´', "'").replace('¨', "\"") + rest
}

fn write(data: String) {
    spawn_local(async move { let _ = invoke::terminal_write(&data).await; });
}

/// xterm.js in `host`, the shell started at its size.
fn start(ctx: AppCtx, host: &web_sys::HtmlElement) -> Result<(), JsValue> {
    let term = XTerm::new(&options(host))?;
    let fit = Fit::new()?;
    term.load_addon(&fit)?;
    term.load_addon(&Unicode11::new()?.into())?;
    if let Ok(unicode) = js_sys::Reflect::get(&term, &"unicode".into()) {
        let _ = js_sys::Reflect::set(&unicode, &"activeVersion".into(), &"11".into());
    }
    // A dead key just typed alone: the key that ended it (Enter, Tab) is lost by
    // WebKitGTK, only its release is told
    let alone = Rc::new(Cell::new(false));
    let typed = alone.clone();
    let data = Closure::<dyn FnMut(String)>::new(move |data: String| {
        typed.set(matches!(data.as_str(), "´" | "¨" | "`" | "^" | "~"));
        write(quotes(&data));
    });
    term.on_data(&data);
    let resize = Closure::<dyn FnMut(JsValue)>::new(|_| LIVE.with_borrow(|l| if let Some(l) = l { send_size(&l.term) }));
    term.on_resize(&resize);
    // The terminal's shortcut is left to the window (`app.rs`), which hides it
    let keys = Closure::<dyn FnMut(web_sys::KeyboardEvent) -> bool>::new(move |e: web_sys::KeyboardEvent| {
        match (e.type_().as_str(), e.key().as_str()) {
            ("keydown", _) => alone.set(false),
            ("keyup", key @ ("Enter" | "Tab")) if alone.take() && !e.alt_key() => write(if key == "Tab" { "\t" } else { "\r" }.into()),
            _ => {}
        }
        !is_toggle(ctx, &e)
    });
    term.custom_keys(&keys);
    term.open(host)?;
    let _ = fit.fit();
    let (cols, rows) = (term.cols(), term.rows());
    LIVE.set(Some(Live { term, fit, _data: data, _resize: resize, _keys: keys }));
    spawn_local(async move {
        if let Err(e) = invoke::terminal_open(cols, rows).await {
            ctx.error("terminal_error", &e);
            return;
        }
        // Its size may have changed while the shell started
        LIVE.with_borrow(|l| if let Some(l) = l { let _ = l.fit.fit(); send_size(&l.term); let _ = l.term.focus(); });
    });
    Ok(())
}

/// The terminal's panel, under the editor: drawn once first shown, then kept
/// (hidden by its height) with the shell running.
#[component]
pub fn TerminalPanel() -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let host = NodeRef::<html::Div>::new();
    Effect::new(move |_| {
        let shown = ctx.ui.terminal.get();
        let Some(el) = host.get() else { return };
        if !shown {
            if has_focus() { focus_editor(); }
            return;
        }
        if LIVE.with_borrow(Option::is_none) {
            if let Err(e) = start(ctx, &el) {
                ctx.error("terminal_error", &format!("{e:?}"));
            }
        } else {
            LIVE.with_borrow(|l| if let Some(l) = l { let _ = l.term.focus(); });
        }
    });
    // Fitted to its panel whenever that one changes size (shown, window, columns)
    Effect::new(move |_| if let Some(el) = host.get() {
        let fit = Closure::<dyn FnMut(JsValue)>::new(|_| LIVE.with_borrow(|l| if let Some(l) = l { let _ = l.fit.fit(); }));
        if let Ok(observer) = web_sys::ResizeObserver::new(fit.into_js_value().unchecked_ref()) { observer.observe(&el); }
    });
    on_cleanup(move || {
        stop();
        ctx.ui.terminal.set(false);
        spawn_local(async { let _ = invoke::terminal_close().await; });
    });
    view! {
        <div class="terminal-panel" class:open=move || ctx.ui.terminal.get()
            aria-hidden=move || (!ctx.ui.terminal.get()).to_string()>
            <div class="resizer-h" on:mousedown=move |e: web_sys::MouseEvent| {
                e.prevent_default();
                ctx.ui.drag.set(Some(Drag::Terminal));
            } />
            // Not reached by Tab while hidden
            {move || ctx.ui.terminal.get().then(|| view! {
                <button class="frame-close" title=move || ctx.with_shortcut("terminal_hide", "terminal")
                    aria-label=move || t("terminal_hide", ctx.lang.get()) on:click=move |_| toggle(ctx)>"×"</button>
            })}
            <div class="terminal-host" node_ref=host></div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::quotes;

    #[test]
    fn a_quote_that_makes_no_accent_is_a_quote() {
        assert_eq!(["´t", "¨", "¨¨$", "´-"].map(quotes), ["'t", "\"", "\"\"$", "'-"]);
        // Accents, and a text pasted, stay
        assert_eq!(["é", "ä", "a´", "´ et ¨ collés"].map(quotes), ["é", "ä", "a´", "´ et ¨ collés"]);
    }
}
