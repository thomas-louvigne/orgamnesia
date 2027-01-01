//! Closing the tabs: what is not saved is asked about first, and a special screen
//! gives way to the page it was opened from.

use super::*;
use crate::state::Special;

/// Close the tab at `idx` as the user asks: a page with unsaved changes, or
/// settings not applied, are asked about first.
pub fn ask_close_tab(ctx: AppCtx, idx: usize) {
    let Some(tab) = ctx.work.tabs.with_untracked(|t| t.get(idx).cloned()) else { return };
    let path = tab.path.clone();
    ask_unsaved(ctx, vec![tab], move || close_tab_of(ctx, &path));
}

/// Close every tab, as `ask_close_tab` does one.
pub fn ask_close_all_tabs(ctx: AppCtx) {
    ask_unsaved(ctx, ctx.work.tabs.get_untracked(), move || close_all_tabs(ctx));
}

/// Close the tab of the special screen `special`, as `ask_close_tab` does.
pub fn ask_close_special(ctx: AppCtx, special: Special) {
    if let Some(idx) = ctx.work.tab_index(&special.path()) { ask_close_tab(ctx, idx); }
}

/// Run `close`, which closes `tabs`: at once when nothing would be lost, else
/// once the user chose. With auto-save the pages are written first, and only
/// asked about when they could not be.
fn ask_unsaved(ctx: AppCtx, tabs: Vec<Tab>, close: impl Fn() + Clone + Send + Sync + 'static) {
    let lang = ctx.lang.get_untracked();
    if ctx.ui.settings_pending.get_untracked() && tabs.iter().any(|t| t.special_screen() == Some(Special::Settings)) {
        let rest: Vec<Tab> = tabs.into_iter().filter(|t| !t.is_special()).collect();
        ctx.ask_confirm_danger(t("settings_discard", lang).to_string(), "discard", move || ask_unsaved(ctx, rest.clone(), close.clone()));
        return;
    }
    let dirty: Vec<Tab> = tabs.into_iter().filter(|t| !t.is_special() && t.dirty.get_untracked()).collect();
    if dirty.is_empty() { return close(); }
    // A configuration file is applied, not saved: only valid, it can't be on the way out
    if dirty.iter().any(|t| preferences::config_file(&t.path).is_some()) {
        ctx.ask_confirm_danger(t("pref_leave_unapplied", lang).to_string(), "discard", close);
        return;
    }
    let ask = {
        let (close, dirty) = (close.clone(), dirty.clone());
        move || {
            let message = match &dirty[..] {
                [tab] => t("unsaved_close", lang).replace("{}", &tab.name),
                _ => t("unsaved_close_all", lang).replace("{}", &dirty.len().to_string()),
            };
            let (dirty, discard, close) = (dirty.clone(), close.clone(), close.clone());
            ctx.ask_choice_or_cancel(message, "discard", discard, "save", move || {
                let (dirty, close) = (dirty.clone(), close.clone());
                spawn_local(async move { if write_all(ctx, &dirty).await { close(); } });
            });
        }
    };
    if ctx.pref_untracked(|p| p.autosave) {
        spawn_local(async move { if write_all(ctx, &dirty).await { close() } else { ask() } });
    } else {
        ask();
    }
}

/// Write the pages of `tabs`; false (the error shown) when one could not be.
async fn write_all(ctx: AppCtx, tabs: &[Tab]) -> bool {
    for tab in tabs {
        if !write_tab(ctx, tab).await { return false; }
    }
    true
}

/// Close the tab at `idx`, nothing asked. The active tab is then the one before
/// it; after a special screen, the page it was opened from; after the history of a page, that page.
pub fn close_tab(ctx: AppCtx, idx: usize) {
    let work = ctx.work;
    let len = work.tabs.with_untracked(|t| t.len());
    if idx >= len { return; }
    let active = work.active_tab.get_untracked();
    let closed = work.tabs.try_update(|tabs| tabs.remove(idx));
    let history = closed.as_ref().is_some_and(|tab| tab.special_screen() == Some(Special::History));
    let back = closed.filter(|tab| tab.is_special() && active == Some(idx)).and_then(|_| {
        let open: Vec<String> = work.tabs.with_untracked(|tabs| tabs.iter().map(|t| t.path.clone()).collect());
        let other = work.other_path.get_untracked();
        work.recent.with_value(|recent| last_seen(recent, &open, other.as_deref()))
    });
    work.active_tab.set(back.or_else(|| active_after_close(active, idx, len)));
    if history {
        let page = ctx.ui.git_history.get_untracked();
        ctx.ui.git_history.set(None);
        if let Some(page) = page.filter(|_| active == Some(idx)) { open_file(ctx, page, Some(crate::state::Goto::Focus)); }
    }
}

/// Close the tab of the special screen `special`, if open.
pub fn close_special(ctx: AppCtx, special: Special) {
    close_tab_of(ctx, &special.path());
}

/// Close every tab, nothing asked.
pub fn close_all_tabs(ctx: AppCtx) {
    ctx.work.tabs.set(vec![]);
    ctx.work.active_tab.set(None);
}

/// Close the tab showing the page at `path`, if any, nothing asked.
pub fn close_tab_of(ctx: AppCtx, path: &str) {
    if let Some(idx) = ctx.work.tab_index(path) {
        close_tab(ctx, idx);
    }
}

/// Keep the order in which the tabs were last shown (`Workspace::recent`).
pub fn track_recent(ctx: AppCtx) {
    Effect::new(move |_| {
        let Some(path) = ctx.work.active_tab_any().map(|t| t.path) else { return };
        let open: Vec<String> = ctx.work.tabs.with_untracked(|tabs| tabs.iter().map(|t| t.path.clone()).collect());
        ctx.work.recent.update_value(|recent| {
            recent.retain(|p| *p != path && open.contains(p));
            recent.push(path);
        });
    });
}

/// The index in `open` of the tab shown last (`recent`: most recent last), but
/// the one of the other pane (`other`).
fn last_seen(recent: &[String], open: &[String], other: Option<&str>) -> Option<usize> {
    recent.iter().rev().filter(|p| Some(p.as_str()) != other).find_map(|p| open.iter().position(|o| o == p))
}

/// The active tab once tab `closed` of `len` is closed: the same tab (its index
/// shifts when it was after the closed one), or the one before the closed tab.
fn active_after_close(active: Option<usize>, closed: usize, len: usize) -> Option<usize> {
    match active? {
        i if i == closed => (len > 1).then(|| closed.saturating_sub(1)),
        i if i > closed => Some(i - 1),
        i => Some(i),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_a_tab_keeps_a_sensible_active_one() {
        // Closing the active tab: the previous one, or the first when it was first
        assert_eq!(active_after_close(Some(2), 2, 4), Some(1));
        assert_eq!(active_after_close(Some(0), 0, 3), Some(0));
        // The last tab: none left
        assert_eq!(active_after_close(Some(0), 0, 1), None);
        // Another tab: the active one stays, shifted when it was after it
        assert_eq!(active_after_close(Some(3), 1, 4), Some(2));
        assert_eq!(active_after_close(Some(1), 2, 4), Some(1));
        assert_eq!(active_after_close(None, 0, 2), None);
    }

    #[test]
    fn a_special_screen_gives_way_to_the_page_it_was_opened_from() {
        let list = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        // Garden, then the agenda (closed since): back to Garden, not to its neighbour
        let recent = list(&["Seeds", "Garden", "agenda"]);
        let open = list(&["Garden", "Seeds", "Reading list"]);
        assert_eq!(last_seen(&recent, &open, None), Some(0));
        // The page of the other pane is already in view
        assert_eq!(last_seen(&recent, &open, Some("Garden")), Some(1));
        assert_eq!(last_seen(&list(&["agenda"]), &open, None), None);
    }
}
