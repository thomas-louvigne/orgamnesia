//! The frames of the two columns beside the editor, each column showing its
//! frames in the order set in the Display settings.

mod backlinks;
mod broken;
mod buttons;
mod close;
mod git;
mod mentions;
mod org_bloom;
mod pages;
pub mod project;
mod tags;
mod tips;
mod todos;

use leptos::prelude::*;
use orgamnesia_core::Frame;

use crate::{actions, i18n::t, state::{AppCtx, Goto}};
use backlinks::BacklinksFrame;
use broken::BrokenFrame;
pub use close::change;
use close::{CloseFrame, FrameMenu, Clicked};
use buttons::{Brand, GraphButton, QuitButton, SettingsButton};
use git::GitLine;
use mentions::MentionsFrame;
use org_bloom::OrgBloomFrame;
use pages::PagesFrame;
use project::ProjectSwitcher;
use tags::TagsFrame;
pub use tags::TagAddPopin;
use tips::TipsFrame;
use todos::TodosFrame;

/// The frames shown in the column left of the editor, or right of it.
#[component]
pub fn Column(right: bool) -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    // Only when the frames of this column change: the others keep their state
    let frames = Memo::new(move |_| ctx.pref(|p| p.column(right)));
    let menu = RwSignal::new(None::<Clicked>);
    view! {
        // In the "preference" project, the frames about a project's pages are
        // hidden (kept mounted: they are as they were on coming back)
        <aside
            class=move || format!("side-column {}{}{}", if right { "right" } else { "left" },
                if ctx.project.preference.get() { " preference" } else { "" },
                // What is about a page, or about a project, has nothing to say without one
                if ctx.project.vault_path.get().is_none() { " no-project" } else if ctx.work.active_tab_data().is_none() { " no-page" } else { "" })
            aria-label=move || t(if right { "layout_right" } else { "layout_left" }, ctx.lang.get())
            on:contextmenu=move |e: web_sys::MouseEvent| if let Some(clicked) = Clicked::by(&e) { menu.set(Some(clicked)); }
        >
            <For each=move || frames.get() key=|f| *f let:frame>
                {frame_view(frame, right)}
            </For>
        </aside>
        <FrameMenu menu right />
    }
}

fn frame_view(frame: Frame, right: bool) -> AnyView {
    match frame {
        Frame::Brand => view! { <Brand /> }.into_any(),
        Frame::Project => view! { <ProjectSwitcher /> }.into_any(),
        Frame::Git => view! { <GitLine /> }.into_any(),
        Frame::Pages => view! { <PagesFrame /> }.into_any(),
        Frame::Settings => view! { <SettingsButton /> }.into_any(),
        Frame::Backlinks => view! { <BacklinksFrame /> }.into_any(),
        Frame::Mentions => view! { <MentionsFrame /> }.into_any(),
        Frame::Tags => view! { <TagsFrame /> }.into_any(),
        Frame::Todos => view! { <TodosFrame /> }.into_any(),
        Frame::Broken => view! { <BrokenFrame right /> }.into_any(),
        Frame::Quit => view! { <QuitButton /> }.into_any(),
        Frame::OrgBloom => view! { <OrgBloomFrame /> }.into_any(),
        Frame::Graph => view! { <GraphButton /> }.into_any(),
        Frame::Tips => view! { <TipsFrame /> }.into_any(),
    }
}

/// Open the page called `name`; with `target`, also move the cursor there.
fn open_page(ctx: AppCtx, name: String, target: Option<Goto>) {
    actions::open_page_named(ctx, &name, target)
}
