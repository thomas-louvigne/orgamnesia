//! Single-file editing: a page given on the command line (or opened with
//! Ctrl+O) outside any project, edited alone (the only page listed, not remembered as a project); a project
//! made for it on demand, with the other pages of its folder or not.

use super::*;

/// A file picked (from the project's folder) and opened: a page of the project in
/// its tab; another one edited alone, the project left (after a confirmation
/// when pages are unsaved).
pub fn pick_and_open_file(ctx: AppCtx) {
    spawn_local(async move {
        let start = ctx.project.vault_path.get_untracked();
        let file = match invoke::pick_page(start.as_deref()).await {
            Ok(Some(file)) => file,
            Ok(None) => return,
            Err(e) => return ctx.error("error", &e),
        };
        if ctx.project.files.with_untracked(|fs| fs.iter().any(|f| f.path == file)) { return open_path(ctx, &file); }
        let alone = move || { let file = file.clone(); spawn_local(open_file_alone(ctx, file)) };
        if ctx.project.preference.get_untracked() {
            preferences::leave(ctx, alone);
        } else if ctx.work.has_unsaved_tabs() {
            ctx.ask_confirm_danger(t("discard_confirm", ctx.lang.get_untracked()).to_string(), "discard", alone);
        } else {
            alone();
        }
    });
}

/// Edit `file` alone, then offer to make a project for it.
pub async fn open_file_alone(ctx: AppCtx, file: String) {
    match invoke::open_file_alone(&file).await {
        Ok(files) => {
            // The tabs were the project's
            ctx.work.tabs.set(vec![]);
            ctx.work.active_tab.set(None);
            // The path as the backend knows it (made canonical)
            let path = files.first().map_or(file, |f| f.path.clone());
            ctx.project.single_file.set(Some(path.clone()));
            ctx.project.vault_path.set(path.rsplit_once('/').map(|(dir, _)| dir.to_string()));
            ctx.project.files.set(files);
            open_path(ctx, &path);
            let lang = ctx.lang.get_untracked();
            let start = move || spawn_local(create_project_for_file(ctx));
            ctx.ask_choice(t("single_file_offer", lang).to_string(), "single_file_keep", || {}, "create_project", start);
        }
        Err(e) => ctx.error("open_project_error", &e),
    }
}

/// Open the page at `path` among the project's pages, if it is one.
pub fn open_path(ctx: AppCtx, path: &str) {
    if let Some(file) = ctx.project.files.with_untracked(|fs| fs.iter().find(|f| f.path == path).cloned()) {
        open_file(ctx, file, None);
    }
}

/// A project for the file edited alone: its folder picked (or made), then the
/// other pages of the file's folder moved there too, or only the file copied.
pub async fn create_project_for_file(ctx: AppCtx) {
    let Some(file) = ctx.project.single_file.get_untracked() else { return };
    let lang = ctx.lang.get_untracked();
    let folder = match invoke::pick_folder(Some(t("create_project", lang))).await {
        Ok(Some(folder)) => folder,
        Ok(None) => return,
        Err(e) => return ctx.error("open_project_error", &e),
    };
    if !save_dirty_tabs(ctx).await { return; }
    let dir = file.rsplit_once('/').map_or("", |(d, _)| d).to_string();
    let make = move |all: bool| {
        let (file, folder) = (file.clone(), folder.clone());
        move || {
            let (file, folder) = (file.clone(), folder.clone());
            spawn_local(async move {
                match invoke::make_project(&file, &folder, all).await {
                    Ok(page) => {
                        load_project(ctx, folder).await;
                        open_path(ctx, &page);
                    }
                    Err(e) => ctx.error("error", &e),
                }
            });
        }
    };
    ctx.ask_choice(format!("{}\n\n{dir}", t("move_pages_offer", lang)), "copy_this_page", make(false), "move_all_pages", make(true));
}
