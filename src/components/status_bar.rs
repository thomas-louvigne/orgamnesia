//! The status bar at the bottom of the window: the last message, a failure told
//! apart from the others, with "Undo" when it can be. Read out by the screen
//! readers, at once for a failure.

use leptos::prelude::*;

use crate::{i18n::t, state::AppCtx};

#[component]
pub fn StatusBar() -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let failed = Memo::new(move |_| {
        let msg = ctx.ui.status.get();
        msg.is_some() && ctx.ui.status_error.get() == msg
    });
    let said = move |failure: bool| ctx.ui.status.get().filter(|_| failed.get() == failure);
    view! {
        // Always there: a region added with its text is not read out
        <div class="sr-only" role="status">{move || said(false)}</div>
        <div class="sr-only" role="alert">{move || said(true)}</div>
        {move || ctx.ui.status.get().map(|msg| {
            // The "Undo" button of this message, if it has one
            let undo = ctx.ui.status_undo.get().filter(|(m, _)| *m == msg).map(|(_, f)| f);
            view! {
                <div class="status-bar" class:failed=move || failed.get()>
                    {failed.get().then(|| view! {
                        <svg class="status-icon" viewBox="0 0 16 16" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
                            <circle cx="8" cy="8" r="6.5" /><path d="M8 4.5v4M8 11.2v.1" />
                        </svg>
                    })}
                    <span class="status-text">{msg}</span>
                    {undo.map(|f| view! {
                        <button class="status-undo" on:click=move |_| {
                            ctx.ui.status_undo.set(None);
                            ctx.ui.status.set(None);
                            f.run(());
                        }>{move || t("undo", ctx.lang.get())}</button>
                    })}
                    <button class="status-close" aria-label=move || t("close", ctx.lang.get()) on:click=move |_| ctx.ui.status.set(None)>"×"</button>
                </div>
            }
        })}
    }
}
