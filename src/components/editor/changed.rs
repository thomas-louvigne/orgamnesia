//! The lines changed since the last commit (git extension), marked beside their
//! number: the page as it is typed beside its text in that commit.

use std::collections::HashSet;

use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

use crate::{invoke, state::AppCtx};

/// The lines (from 0) of the page `path` changed; none when they aren't marked.
pub fn lines(ctx: AppCtx, path: String, content: RwSignal<String>) -> Memo<HashSet<usize>> {
    let committed = RwSignal::new(None::<String>);
    let on = Memo::new(move |_| ctx.pref(|p| p.git_changed_lines && p.show_line_numbers) && crate::git::history_available(ctx));
    let seq = StoredValue::new(0u32);
    Effect::new(move |_| {
        // Read again when the git state moves: a commit, a pull, another branch
        ctx.project.git.track();
        let n = seq.get_value() + 1;
        seq.set_value(n);
        if !on.get() { committed.set(None); return; }
        let path = path.clone();
        spawn_local(async move {
            let text = invoke::git_committed(&path).await.ok().flatten();
            // Only the answer to the last question counts
            if seq.try_get_value() == Some(n) && committed.with_untracked(|c| *c != text) { committed.set(text); }
        });
    });
    Memo::new(move |_| committed.with(|old| old.as_ref()
        .map(|old| content.with(|new| orgamnesia_core::diff::changed_lines(old, new).into_iter().collect()))
        .unwrap_or_default()))
}
