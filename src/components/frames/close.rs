//! Closing a frame of the columns, and the menu of a right click on one: to close
//! it, or to add one that is not shown. The same settings as Settings › Frames.

use leptos::prelude::*;
use orgamnesia_core::Frame;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;

use crate::{components::{settings::frame_label, terminal}, i18n::t, invoke, state::{AppCtx, Prefs}};

/// The button closing `frame`, at the top right of it.
#[component]
pub fn CloseFrame(frame: Frame) -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let label = move || format!("{} — {}", t("frame_close", ctx.lang.get()), t(frame_label(frame), ctx.lang.get()));
    view! {
        <button class="frame-close" data-closes=frame.id() title=label aria-label=label
            on:click=move |_| close(ctx, frame)>"×"</button>
    }
}

/// Where a right click was: on which frame of the column (`None`: below them).
#[derive(Clone, Copy)]
pub struct Clicked { x: i32, y: i32, frame: Option<Frame> }

impl Clicked {
    /// `None` when the click has another menu: that of a line of the list, of a text field.
    pub fn by(e: &web_sys::MouseEvent) -> Option<Self> {
        if e.default_prevented() { return None; }
        let el = e.target()?.dyn_into::<web_sys::Element>().ok()?;
        if el.closest("input, textarea").ok().flatten().is_some() { return None; }
        e.prevent_default();
        let frame = el.closest(".frame").ok().flatten()
            .and_then(|f| f.query_selector("[data-closes]").ok().flatten())
            .and_then(|b| Frame::from_id(&b.get_attribute("data-closes")?));
        Some(Self { x: e.client_x(), y: e.client_y(), frame })
    }
}

/// The menu of a right click on a frame of a column.
#[component]
pub fn FrameMenu(menu: RwSignal<Option<Clicked>>, right: bool) -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    move || menu.get().map(|Clicked { x, y, frame }| {
        let lang = ctx.lang.get();
        let to_add = ctx.prefs.with_untracked(Prefs::frames_to_add);
        let shell = ctx.pref_untracked(|p| p.terminal) && !ctx.ui.terminal.get_untracked();
        let add = move |name: &'static str| t("frame_add", lang).replace("{frame}", name);
        let nothing = to_add.is_empty() && !shell;
        // Whole in the window: lines of 32px at most
        let height = 32 * (to_add.len() + shell as usize + 2) + 20;
        view! {
            <div class="ctx-overlay" on:click=move |_| menu.set(None)
                on:contextmenu=move |e: web_sys::MouseEvent| { e.prevent_default(); menu.set(None); } />
            <div class="ctx-menu frame-menu" style=format!("left:min({x}px, calc(100vw - 270px));top:max(4px, min({y}px, calc(100vh - {height}px)))")>
                {frame.map(|f| view! {
                    <button class="ctx-menu-item" on:click=move |_| { menu.set(None); close(ctx, f); }>
                        {format!("{} — {}", t("frame_close", lang), t(frame_label(f), lang))}
                    </button>
                    <div class="ctx-menu-sep" />
                })}
                {to_add.into_iter().map(|f| view! {
                    <button class="ctx-menu-item" on:click=move |_| { menu.set(None); change(ctx, |p| p.add_frame(f, right, frame)); }>
                        {add(t(frame_label(f), lang))}
                    </button>
                }).collect_view()}
                {shell.then(|| view! {
                    <button class="ctx-menu-item" on:click=move |_| { menu.set(None); terminal::toggle(ctx); }>{add("Terminal")}</button>
                })}
                {nothing.then(|| view! { <button class="ctx-menu-item" disabled=true>{t("frame_all_shown", lang)}</button> })}
            </div>
        }
    })
}

/// `frame` closed; the status bar offers to undo it (the last one closed takes its column away).
fn close(ctx: AppCtx, frame: Frame) {
    change(ctx, |p| *p.frame_setting(frame) = false);
    let lang = ctx.lang.get_untracked();
    ctx.notify_undo(format!("{} {}", t("frame_closed", lang), t(frame_label(frame), lang)),
        move || change(ctx, |p| *p.frame_setting(frame) = true));
}

/// The settings changed by `f`: in effect at once, and saved.
pub fn change(ctx: AppCtx, f: impl FnOnce(&mut Prefs)) {
    let mut prefs = ctx.prefs_untracked();
    f(&mut prefs);
    let settings = prefs.to_settings(ctx.project.projects.get_untracked());
    ctx.prefs.set(prefs);
    spawn_local(async move {
        match invoke::save_settings(&settings).await {
            // `settings.yaml`, when open, shows it
            Ok(_) => crate::preferences::refresh(ctx),
            Err(e) => ctx.error("error", &e),
        }
    });
}
