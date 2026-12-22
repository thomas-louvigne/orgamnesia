//! The tabs: opening a page or following a link in one, creating a page, closing them.

use super::*;
use crate::state::Special;

/// Add `tab` and make it the active one; when its page got opened meanwhile
/// (two quick clicks), only activate the existing tab.
fn push_tab(ctx: AppCtx, tab: Tab) {
    if let Some(idx) = ctx.work.tab_index(&tab.path) {
        ctx.work.active_tab.set(Some(idx));
        return;
    }
    ctx.work.tabs.update(|tabs| tabs.push(tab));
    ctx.work.active_tab.set(Some(ctx.work.tabs.with_untracked(|t| t.len()) - 1));
}

/// Open `file` in a tab (or activate its tab); with `goto`, also move the cursor there.
pub fn open_file(ctx: AppCtx, file: FileEntry, goto: Option<Goto>) {
    let go = move |path: String| {
        if let Some(g) = goto { ctx.work.goto.set(Some((path, g))); }
    };
    if let Some(idx) = ctx.work.tab_index(&file.path) {
        ctx.work.active_tab.set(Some(idx));
        go(file.path);
        return;
    }
    // Signals are created here, in the reactive owner, not after the await
    let tab = Tab::new(&file, String::new(), false);
    spawn_local(async move {
        match read_page(&file.path).await {
            Ok(content) => {
                tab.content.set(content);
                push_tab(ctx, tab);
                go(file.path);
            }
            Err(e) => ctx.error("error", &e),
        }
    });
}

/// Open the existing page called `name` (per the case-sensitivity setting).
pub fn open_page_named(ctx: AppCtx, name: &str, goto: Option<Goto>) {
    if let Some(file) = ctx.find_page(name) {
        open_file(ctx, file, goto);
    }
}

/// The page of the day (`2026-11-15`): opened, or created when it doesn't exist yet.
pub fn open_journal(ctx: AppCtx) {
    let now = js_sys::Date::new_0();
    follow_link(ctx, format!("{:04}-{:02}-{:02}", now.get_full_year(), now.get_month() + 1, now.get_date()));
}

/// The page of the journal before the day shown (the page open, when it is a
/// day; else today), or after it with `forward`.
pub fn journal_step(ctx: AppCtx, forward: bool) {
    use orgamnesia_core::agenda;
    let shown = ctx.work.active_tab_data().and_then(|t| agenda::day_of_name(&t.name)).unwrap_or_else(super::today);
    let days: Vec<agenda::Day> = ctx.project.files.with_untracked(|fs| fs.iter().filter_map(|f| agenda::day_of_name(&f.name)).collect());
    match agenda::journal_step(days, shown, forward) {
        Some(day) => open_page_named(ctx, &day_page_name(day), None),
        None => ctx.notify_t(if forward { "journal_no_next" } else { "journal_no_previous" }, ""),
    }
}

/// The name of the journal's page of `day`: `2026-11-24`.
pub fn day_page_name(day: orgamnesia_core::agenda::Day) -> String {
    let (y, m, d) = orgamnesia_core::agenda::date_of(day);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Where a link points outside the project's pages: a web page, or a file
/// (`file:`, `./`, `../`, `/`, `~/`).
#[derive(Debug, PartialEq)]
pub enum Outside { Web(String), File(String) }

pub fn outside(target: &str) -> Option<Outside> {
    // `[[file:Jeux/Dragon.org]]` is a page of the project (org-mode's link to it)
    if orgamnesia_core::links::page_file(target).is_some() { return None; }
    let t = target.trim();
    if t.contains("://") && !t.starts_with("file://") { return Some(Outside::Web(t.to_string())); }
    let path = t.strip_prefix("file://").or_else(|| t.strip_prefix("file:")).unwrap_or(t);
    // `C:/…` or `C:\…`: a Windows path
    let drive = path.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) && matches!(path.get(1..3), Some(":/" | ":\\"));
    (path != t || drive || ["./", "../", "/", "~/"].iter().any(|p| path.starts_with(p))).then(|| Outside::File(path.to_string()))
}

/// Follow what is at `pos` in `chars`: a `#tag` or `:tag:` lists what it tags in
/// the tags frame (its page when that frame is off), a link opens its page.
/// `false` when nothing there.
pub fn follow_at(ctx: AppCtx, chars: &[char], pos: usize, format: orgamnesia_core::Format) -> bool {
    use orgamnesia_core::edit;
    let tags = ctx.tags_untracked();
    if let Some(tag) = edit::tag_at(chars, pos, tags, format) {
        if !crate::a11y::reveal_tag(ctx, tag.clone()) { follow_link(ctx, tag); }
    } else if let Some(name) = edit::linked_page_at(chars, pos, tags, format) {
        follow_link(ctx, name);
    } else {
        return false;
    }
    true
}

/// Open the page a link points to, creating it when it doesn't exist yet, at the
/// place the link names (`[[Page::*Titre]]`); a web link opens in the browser, a
/// link to a file with its application.
pub fn follow_link(ctx: AppCtx, name: String) {
    if let Some(target) = outside(&name) {
        spawn_local(async move {
            let done = match target {
                Outside::Web(url) => invoke::open_url(&url).await,
                Outside::File(path) => {
                    // From the folder of the pages (every page is in it)
                    let base = ctx.work.active_tab_data().map(|t| t.path)
                        .or_else(|| ctx.project.files.with_untracked(|f| f.first().map(|f| f.path.clone())))
                        .unwrap_or_default();
                    invoke::open_file_link(&crate::images::resolve(&base, &path)).await
                }
            };
            if let Err(e) = done { ctx.error("open_link_failed", &e); }
        });
        return;
    }
    // `[[Page::*Titre]]`: the headline `Titre` of `Page`; `[[*Titre]]`: of this page
    let (page, place) = ctx.project.resolver.with_untracked(|r| r.destination(&name));
    // The caret in the page reached, as quick open does: the keyboard goes on there
    let goto = Some(place.map_or(Goto::Focus, |p| Goto::Place(p.to_string())));
    if page.is_empty() {
        if let (Some(tab), Some(goto)) = (ctx.work.active_tab_data(), goto) {
            ctx.work.goto.set(Some((tab.path, goto)));
        }
        return;
    }
    let file = ctx.find_page(page);
    let open = file.as_ref().and_then(|f| ctx.work.tabs.with_untracked(|tabs| tabs.iter().position(|t| t.path == f.path)));
    if let Some(idx) = open {
        ctx.work.active_tab.set(Some(idx));
        let path = ctx.work.tabs.with_untracked(|tabs| tabs[idx].path.clone());
        ctx.work.goto.set(goto.map(|g| (path, g)));
    } else if let Some(file) = file {
        open_file(ctx, file, goto);
    } else {
        // `[[file:Jeux/Dragon.org]]`: the page `Jeux/Dragon.org` of the pages folder
        create_and_open_page(ctx, orgamnesia_core::links::page_tail(page).unwrap_or(page).to_string());
    }
}

/// Create the page `name`, add it to the list and open it in a new tab. When
/// the format of new pages is asked (and `name` doesn't tell it, as `Note.md`
/// does), the new page window opens with the name instead.
pub fn create_and_open_page(ctx: AppCtx, name: String) {
    // `[[id:…]]` leading nowhere: no name to give a page
    if let Some(id) = orgamnesia_core::links::target_id(&name) { return ctx.notify_t("link_id_missing", id); }
    if asks_format(ctx) && orgamnesia_core::format::split_ext(name.trim()).is_none() {
        ctx.ui.new_page_name.set(name);
        ctx.ui.show_new_page.set(true);
        return;
    }
    create_page_as(ctx, name, None);
}

/// Whether the format of each new page is asked (both formats being read).
pub fn asks_format(ctx: AppCtx) -> bool {
    ctx.pref_untracked(|p| p.asks_format())
}

/// Create the page `name` in `format` (`None`: the default one), add it to the
/// list and open it in a new tab.
pub fn create_page_as(ctx: AppCtx, name: String, format: Option<orgamnesia_core::Format>) {
    create_page_then(ctx, name, format, Some(Goto::Focus));
}

/// A new page `Sans titre` (`Sans titre 2`…) in `folder` (`""`: at the top), in
/// the default format, opened in a new tab with its name in the title's field
/// to type the real one (the caret in the page when the title isn't shown).
pub fn new_untitled(ctx: AppCtx, folder: &str) {
    if ctx.project.vault_path.get_untracked().is_none() {
        ctx.ui.status.set(Some(crate::i18n::t("no_vault", ctx.lang.get_untracked()).to_string()));
        return;
    }
    let base = crate::i18n::t("untitled", ctx.lang.get_untracked());
    let name = ctx.project.files.with_untracked(|fs| orgamnesia_core::pages::untitled(fs, folder, base));
    let goto = (!ctx.pref_untracked(|p| p.show_page_title)).then_some(Goto::Focus);
    create_page_then(ctx, name, None, goto);
}

/// The same, the caret then going to `goto` in the new page; `None`: the
/// title's field opened instead, to name it.
fn create_page_then(ctx: AppCtx, name: String, format: Option<orgamnesia_core::Format>, goto: Option<Goto>) {
    // Signals are created here, in the reactive owner, not after the await
    let content = RwSignal::new(String::new());
    let dirty = RwSignal::new(true);
    spawn_local(async move {
        match invoke::create_page(&name, format).await {
            Ok(file) => {
                let format = orgamnesia_core::Format::of_page(&file.path);
                // The page's own name, without its folder: `Dragon` for `Jeux/Dragon`
                content.set(format.title_line(file.name.rsplit('/').next().unwrap_or(&file.name)));
                ctx.project.files.update(|files| {
                    files.push(file.clone());
                    files.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.path.cmp(&b.path)));
                });
                ctx.warn_twin(&file);
                let path = file.path.clone();
                offer_tag_template(ctx, &file, content, dirty);
                push_tab(ctx, Tab { path: file.path, name: file.name, content, dirty, history: StoredValue::new(Default::default()) });
                // The caret in the new page, to write in it straight away
                match goto {
                    Some(goto) => ctx.work.goto.set(Some((path, goto))),
                    None => ctx.ui.rename_new.set(Some(path)),
                }
            }
            Err(e) => ctx.error("error", &e),
        }
    });
}

/// A new page named like a tag: offer the template `Tag` (the project's, else the
/// suggested one), its `{{links}}` the pages pointing to it.
fn offer_tag_template(ctx: AppCtx, file: &FileEntry, content: RwSignal<String>, dirty: RwSignal<bool>) {
    use orgamnesia_core::templates::{self, TAG_TEMPLATE};
    let ignore_case = ctx.pref_untracked(|p| p.case_insensitive_links);
    let key = |s: &str| orgamnesia_core::names::page_key(s, ignore_case);
    let title = file.name.rsplit('/').next().unwrap_or(&file.name).to_string();
    if !ctx.project.tags.with_untracked(|tags| tags.iter().any(|t| key(&t.name) == key(&title))) { return; }
    let (path, format) = (file.path.clone(), orgamnesia_core::Format::of_page(&file.path));
    let lang = ctx.lang.get_untracked();
    spawn_local(async move {
        let own = invoke::list_templates().await.unwrap_or_default().into_iter()
            .find(|t| t.name == TAG_TEMPLATE && orgamnesia_core::Format::of_page(&t.path) == format);
        let text = match own { Some(t) => invoke::read_file(&t.path).await.ok(), None => None }
            .unwrap_or_else(|| templates::tag_template(lang.as_str(), format).to_string());
        let names = invoke::get_backlinks(&path).await.unwrap_or_default();
        let links = ctx.with_link_writer(&path, |w| w.targets(&names));
        let text = templates::with_links(&templates::fill(&text, &title, now()), &links, format);
        let text = super::links_filled(ctx, &path, &text, format).await.ok().flatten().unwrap_or(text);
        let message = t("tag_page_template", lang).replace("{n}", &names.len().to_string());
        // Like typing in the page: marked unsaved, then auto-saved if enabled
        ctx.ask_confirm(message, move || {
            content.update(|c| if templates::replaces(c) { *c = templates::mark(&text, TAG_TEMPLATE, format) } else { c.push('\n'); c.push_str(&text) });
            dirty.set(true);
        });
    });
}

/// This moment, for the templates and the captures.
fn now() -> orgamnesia_core::templates::Now {
    let d = js_sys::Date::new_0();
    orgamnesia_core::templates::Now {
        year: d.get_full_year() as i32, month: d.get_month() + 1, day: d.get_date(), hour: d.get_hours(), minute: d.get_minutes(),
    }
}

/// Quick capture: the page notes go to (the day's, else `Inbox`, made if needed)
/// opened in the second pane, the editor split when it isn't, a new note at its
/// end. Again, it closes, back to the page in view.
pub fn capture(ctx: AppCtx) {
    let work = ctx.work;
    if let Some(split_here) = work.capture.get_untracked() {
        work.capture.set(None);
        // Still open as it was left (not closed by hand)
        if work.split.get_untracked().is_some() {
            if split_here { work.focus_pane(true); work.close_window(); } else { work.focus_pane(false); }
            if let Some(tab) = work.active_tab_data() { work.goto.set(Some((tab.path, Goto::Focus))); }
            return;
        }
    }
    let now = now();
    let name = orgamnesia_core::capture::page(ctx.pref_untracked(|p| p.journal), now);
    if work.active_tab_data().is_some() {
        let split_here = work.split.get_untracked().is_none();
        if split_here { ctx.split_window(orgamnesia_core::SplitKind::Vertical); }
        work.focus_pane(true);
        work.capture.set(Some(split_here));
    }
    match ctx.find_page(&name) {
        Some(file) => open_file(ctx, file, Some(Goto::Capture(now))),
        // In the default format, not asked: a capture goes on without a question
        None => create_page_then(ctx, name, None, Some(Goto::Capture(now))),
    }
}

/// Close the tab at `idx`; the one before it becomes active.
pub fn close_tab(ctx: AppCtx, idx: usize) {
    let len = ctx.work.tabs.with_untracked(|t| t.len());
    if idx >= len { return; }
    ctx.work.tabs.update(|tabs| { tabs.remove(idx); });
    ctx.work.active_tab.update(|active| *active = active_after_close(*active, idx, len));
}

/// The key of the title of the special screen `special`, its tab's name (none
/// for the terminal's own screens).
fn special_title(special: Special) -> Option<&'static str> {
    Some(match special {
        Special::Settings => "settings",
        Special::Agenda => "agenda_title",
        Special::Graph => "graph_title",
        Special::Commit => "git_commit_title",
        Special::Branches => "git_branches_title",
        Special::History => "git_history_title",
        Special::Clone => "git_clone_title",
        Special::Identity => "git_identity_title",
        Special::Update => "update_title",
        Special::Shortcuts => "shortcuts_help_title",
        Special::Video => "video_player",
        Special::Search => "shortcut_project_search",
        Special::Diff => "git_diff_title",
        Special::Trash | Special::Tag | Special::Links | Special::Preview => return None,
    })
}

/// The tab of `special`: the existing one's index, else a new one added (not shown).
fn special_tab(ctx: AppCtx, special: Special) -> usize {
    if let Some(idx) = ctx.work.tab_index(&special.path()) { return idx; }
    let name = special_title(special).map_or(special.id(), |k| t(k, ctx.lang.get_untracked())).to_string();
    ctx.work.tabs.update(|tabs| tabs.push(Tab::special(special, name)));
    ctx.work.tabs.with_untracked(|t| t.len()) - 1
}

/// Show the special screen `special` in a tab of the focused pane: its tab when
/// open, else a new one.
pub fn open_special(ctx: AppCtx, special: Special) {
    let idx = special_tab(ctx, special);
    ctx.work.active_tab.set(Some(idx));
}

/// Show the special screen `special` in the other pane, the editor split when
/// it is not: the focused one stays as it is (a commit's list, its diff beside).
pub fn open_special_beside(ctx: AppCtx, special: Special) {
    let work = ctx.work;
    if work.split.get_untracked().is_none() {
        if work.active_tab_any().is_none() { return open_special(ctx, special); }
        ctx.split_window(orgamnesia_core::SplitKind::Vertical);
    }
    special_tab(ctx, special);
    work.other_path.set(Some(special.path()));
}

/// Close the special screen `special` when it is the focused tab, else show it.
pub fn toggle_special(ctx: AppCtx, special: Special) {
    if ctx.work.active_tab_any().is_some_and(|t| t.path == special.path()) { close_special(ctx, special) } else { open_special(ctx, special) }
}

/// Close the tab of the special screen `special`, if open.
pub fn close_special(ctx: AppCtx, special: Special) {
    close_tab_of(ctx, &special.path());
}

/// Whether the special screen `special` is shown in a pane (tracked).
pub fn special_shown(ctx: AppCtx, special: Special) -> bool {
    let path = Some(special.path());
    ctx.work.pane_path(false) == path || (ctx.work.split.get().is_some() && ctx.work.pane_path(true) == path)
}

/// Close every tab.
pub fn close_all_tabs(ctx: AppCtx) {
    ctx.work.tabs.set(vec![]);
    ctx.work.active_tab.set(None);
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

/// Close the tab showing the page at `path`, if any.
pub fn close_tab_of(ctx: AppCtx, path: &str) {
    if let Some(idx) = ctx.work.tab_index(path) {
        close_tab(ctx, idx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_outside_the_pages() {
        assert_eq!(outside("https://example.com"), Some(Outside::Web("https://example.com".into())));
        assert_eq!(outside("../assets/doc_1_0.pdf"), Some(Outside::File("../assets/doc_1_0.pdf".into())));
        assert_eq!(outside("file:~/notes.txt"), Some(Outside::File("~/notes.txt".into())));
        assert_eq!(outside("file:///tmp/a.pdf"), Some(Outside::File("/tmp/a.pdf".into())));
        assert_eq!(outside("C:/Users/moi/doc.pdf"), Some(Outside::File("C:/Users/moi/doc.pdf".into())));
        assert_eq!(outside("Une page"), None);
    }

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
    fn project_names() {
        assert_eq!(project_name("/home/me/notes/"), "notes");
        assert_eq!(project_name("/home/me/notes"), "notes");
        assert_eq!(project_name("/"), "/");
    }
}
