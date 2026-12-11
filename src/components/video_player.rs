//! The window playing a video in the app: a click on its thumbnail, when the
//! setting "Play the videos in the app" is on. The site's player in a frame, and
//! a button opening the video in the browser instead; a video file of the
//! project (`.webm`) in the webview's own player.

use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

use crate::{i18n::t, invoke, state::AppCtx};

#[component]
pub fn VideoPlayer(
    /// Address of the site's player for the video; a `blob:` one for a video file.
    embed: String,
    /// The link to the video, as written in the page.
    url: String,
) -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let lang = move || ctx.lang.get();
    let close = move || {
        crate::actions::close_special(ctx, crate::state::Special::Video);
        ctx.ui.video.set(None);
    };
    let root = NodeRef::<leptos::html::Div>::new();
    super::panel::opened(root);
    let file = embed.starts_with("blob:");
    let open = move |_| {
        let url = url.clone();
        spawn_local(async move {
            if let Err(e) = invoke::open_url(&url).await { ctx.error("open_url_failed", &e); }
        });
        close();
    };
    view! {
            <div node_ref=root class="main-panel video-modal" tabindex="-1" role="region" aria-label=move || t("video_player", lang())
                on:keydown=move |e: web_sys::KeyboardEvent| if e.key() == "Escape" { close(); }>
                <div class="modal-header">
                    <h2>{move || t("video_player", lang())}</h2>
                    <button class="btn-close" aria-label=move || t("close", lang()) on:click=move |_| close()>"×"</button>
                </div>
                <div class="video-frame">
                    {if file {
                        view! { <video src=embed controls=true autoplay=true></video> }.into_any()
                    } else {
                        view! { <iframe
                            src=embed
                            allow="autoplay; encrypted-media; fullscreen; picture-in-picture"
                            allowfullscreen="true"
                            referrerpolicy="strict-origin-when-cross-origin"
                        ></iframe> }.into_any()
                    }}
                </div>
                <div class="modal-footer">
                    {(!file).then(|| view! { <button class="btn-secondary" on:click=open>{move || t("video_open_browser", lang())}</button> })}
                    <button class="btn-primary" on:click=move |_| close()>{move || t("close", lang())}</button>
                </div>
            </div>
    }
}
