//! Operations on pages: renaming, deleting, tagging, restoring from the trash.

use orgamnesia_core::links::LinkStyle;

use super::*;

/// Rename the page at `old_path`; the backend also rewrites the links to it.
pub fn rename_page(ctx: AppCtx, old_path: String, new_name: String) {
    let new_name = new_name.trim().to_string();
    let old_name = ctx.project.files.with_untracked(|fs| {
        fs.iter().find(|f| f.path == old_path).map(|f| f.name.clone())
    });
    if new_name.is_empty() || old_name.as_deref() == Some(new_name.as_str()) {
        return;
    }
    spawn_local(async move {
        // The backend rewrites the links on disk: first write the pages with
        // unsaved changes, else their next save would bring the old links back.
        if !save_dirty_tabs(ctx).await { return; }
        match invoke::rename_page(&old_path, &new_name).await {
            Ok(nf) => {
                // `Note.md`: converted. Its text read before its editor is made again
                let format = orgamnesia_core::Format::of_page(&nf.path);
                let converted = format != orgamnesia_core::Format::of_page(&old_path);
                if converted
                    && let Some(tab) = ctx.work.tabs.with_untracked(|tabs| tabs.iter().find(|t| t.path == old_path).cloned())
                    && let Ok(content) = invoke::read_file(&nf.path).await
                {
                    // What was typed before can't be undone in the other format
                    tab.history.set_value(Default::default());
                    tab.content.set(content);
                }
                ctx.work.tabs.update(|tabs| {
                    if let Some(t) = tabs.iter_mut().find(|t| t.path == old_path) {
                        t.name = nf.name.clone();
                        t.path = nf.path.clone();
                    }
                });
                ctx.project.files.update(|files| {
                    if let Some(f) = files.iter_mut().find(|f| f.path == old_path) {
                        f.name = nf.name.clone();
                        f.path = nf.path.clone();
                    }
                    files.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.path.cmp(&b.path)));
                });
                reload_clean_tabs(ctx).await;
                ctx.bump_links();
                if converted { ctx.notify_t("renamed", &format!("{}.{}", nf.name, format.ext())); } else { ctx.notify_t("renamed", &nf.name); }
                ctx.warn_twin(&nf);
            }
            Err(e) => ctx.error("rename_error", &e),
        }
    });
}

/// Delete a page after confirmation, and close its tab if open. The page goes to
/// the project's trash: the status bar offers to undo.
pub fn delete_page(ctx: AppCtx, file: FileEntry) {
    let lang = ctx.lang.get_untracked();
    let msg = format!("{} « {} » ? {}", t("delete_confirm", lang), file.name, t("delete_confirm_trash", lang));
    ctx.ask_confirm_danger(msg, "delete_page_button", move || {
        let file = file.clone();
        spawn_local(async move {
            match invoke::delete_page(&file.path).await {
                Ok(trashed) => {
                    let was_open = ctx.work.tabs.with_untracked(|tabs| tabs.iter().any(|t| t.path == file.path));
                    ctx.project.files.update(|fs| fs.retain(|f| f.path != file.path));
                    close_tab_of(ctx, &file.path);
                    ctx.bump_links();
                    ctx.notify_undo(format!("{} {}", t("deleted", lang), file.name), move || {
                        restore_page(ctx, trashed.clone(), was_open);
                    });
                }
                Err(e) => ctx.error("delete_error", &e),
            }
        });
    });
}

/// Add the file tag `tag` (`#+FILETAGS:`) to the page `file`: in its tab when
/// open, like typing in it; else on disk.
pub fn tag_page(ctx: AppCtx, file: FileEntry, tag: &'static str) {
    let lang = ctx.lang.get_untracked();
    let FileEntry { path, name, .. } = file;
    let done = move |added: bool| if added {
        ctx.ui.status.set(Some(format!("{} :{tag}: → {name}", t("tag_added", lang))));
    } else {
        ctx.ui.status.set(Some(format!("{} :{tag}:", t("tag_exists", lang))));
    };
    if let Some(tab) = ctx.work.tabs.with_untracked(|tabs| tabs.iter().find(|t| t.path == path).cloned()) {
        match orgamnesia_core::Format::of_page(&path).add_page_tag(&tab.content.get_untracked(), tag) {
            Some(content) => {
                // Marked unsaved, then auto-saved if enabled
                tab.dirty.set(true);
                tab.content.set(content);
                done(true);
            }
            None => done(false),
        }
        return;
    }
    spawn_local(async move {
        let content = match invoke::read_file(&path).await {
            Ok(c) => c,
            Err(e) => return ctx.error("error", &e),
        };
        let Some(content) = orgamnesia_core::Format::of_page(&path).add_page_tag(&content, tag) else { return done(false) };
        match invoke::write_file(&path, &content).await {
            Ok(_) => {
                ctx.bump_links();
                done(true);
            }
            Err(e) => ctx.error("save_error", &e),
        }
    });
}

/// Bring the blocks of links of the page `path` (`#+BEGIN: links`, made by the
/// template `Tag`) up to date: the pages pointing to it, or what their tag search
/// (`:tags "a+b"`) finds. In its tab when it is open (then saved as typing is),
/// else on disk.
pub fn refresh_links(ctx: AppCtx, path: String) {
    use orgamnesia_core::templates;
    let lang = ctx.lang.get_untracked();
    let say = move |key: &'static str| ctx.ui.status.set(Some(t(key, lang).to_string()));
    spawn_local(async move {
        let format = orgamnesia_core::Format::of_page(&path);
        let tab = ctx.work.tabs.with_untracked(|tabs| tabs.iter().find(|t| t.path == path).cloned());
        let content = match &tab {
            Some(tab) => tab.content.get_untracked(),
            None => match invoke::read_file(&path).await { Ok(c) => c, Err(e) => return ctx.error("error", &e) },
        };
        if !templates::has_links(&content, format) { return say("links_no_block"); }
        let new = match links_filled(ctx, &path, &content, format).await {
            Ok(Some(new)) => new,
            Ok(None) => return say("links_up_to_date"),
            Err(e) => return ctx.error("error", &e),
        };
        match tab {
            Some(tab) => { tab.dirty.set(true); tab.content.set(new); say("links_refreshed"); }
            None => match invoke::write_file(&path, &new).await {
                Ok(_) => { ctx.bump_links(); say("links_refreshed"); }
                Err(e) => ctx.error("save_error", &e),
            },
        }
    });
}

/// `text`, of the page `path`, with its blocks of links listing what they list
/// now; `None` when they are up to date (or there are none). An error asking the
/// backend leaves them as they are.
pub async fn links_filled(ctx: AppCtx, path: &str, text: &str, format: orgamnesia_core::Format) -> Result<Option<String>, String> {
    use orgamnesia_core::templates;
    let mut found: Vec<(Option<String>, Vec<String>)> = Vec::new();
    for query in templates::link_blocks(text, format) {
        if found.iter().any(|(q, _)| *q == query) { continue; }
        let list = match &query {
            None => invoke::get_backlinks(path).await?,
            Some(q) => invoke::get_tag_links(path, q).await?,
        };
        // Written as the settings say (`id:` in org-mode's style)
        let list = ctx.with_link_writer(path, |w| w.targets(&list));
        found.push((query, list));
    }
    Ok(templates::refresh_links(text, format, |query| {
        found.iter().find(|(q, _)| q.as_deref() == query).map(|(_, list)| list.clone()).unwrap_or_default()
    }))
}

/// Bring back the page deleted to `trashed`; reopen it when it was open.
/// Bring back a page from the trash, its tab not opened again (a folder's pages).
pub fn restore_page_quietly(ctx: AppCtx, trashed: String) {
    restore_page(ctx, trashed, false);
}

fn restore_page(ctx: AppCtx, trashed: String, reopen: bool) {
    spawn_local(async move {
        match invoke::restore_page(&trashed).await {
            Ok(file) => {
                let name = file.name.clone();
                ctx.project.files.update(|fs| {
                    fs.push(file);
                    fs.sort_by(|a, b| a.name.cmp(&b.name));
                });
                ctx.bump_links();
                if reopen { open_page_named(ctx, &name, None); }
                ctx.notify_t("restored", &name);
            }
            Err(e) => ctx.error("restore_error", &e),
        }
    });
}

/// The file for AI assistants written at the root of the project, under the name chosen.
pub fn prepare_for_ai(ctx: AppCtx) {
    let write = move |name: &'static str| move || spawn_local(async move {
        match invoke::prepare_for_ai(name).await {
            Ok(()) => ctx.notify_t("ai_file_written", name),
            Err(e) => ctx.error("error", &e),
        }
    });
    let [claude, agents] = orgamnesia_core::ai::FILES;
    ctx.ask_choice(t("ai_file_ask", ctx.lang.get_untracked()).to_string(), "ai_file_agents", write(agents), "ai_file_claude", write(claude));
}

/// The links to pages of every org-mode page of the project written in the style
/// of the settings (see `links::restyle`), once confirmed: `[[id:…][Dragon]]` or
/// `[[file:Dragon.org][Dragon]]` with `org_compatible`, else `[[Dragon]]`. The pages edited are saved first, then read again.
pub fn convert_links(ctx: AppCtx) {
    let lang = ctx.lang.get_untracked();
    let question = t(match ctx.pref_untracked(|p| p.link_style()) {
        LinkStyle::Id => "convert_links_to_id",
        LinkStyle::File => "convert_links_to_file",
        LinkStyle::Wiki => "convert_links_to_wiki",
    }, lang).to_string();
    ctx.ask_confirm(question, move || spawn_local(async move {
        if !save_dirty_tabs(ctx).await { return; }
        let done = invoke::convert_links().await;
        // Even when it stopped on a page: what was written before is shown
        if let Ok(files) = invoke::list_pages().await { ctx.project.files.set(files); }
        reload_clean_tabs(ctx).await;
        ctx.bump_links();
        match done {
            Ok(n) => ctx.notify_t("links_converted", &n.to_string()),
            Err(e) => ctx.error("save_error", &e),
        }
    }));
}
