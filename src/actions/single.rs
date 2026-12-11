//! Single-file editing: a page given on the command line outside any project,
//! edited alone (the only page listed, not remembered as a project); a project
//! made for it on demand, with the other pages of its folder or not.

use super::*;

/// Edit `file` alone, then offer to make a project for it.
pub async fn open_file_alone(ctx: AppCtx, file: String) {
    match invoke::open_file_alone(&file).await {
        Ok(files) => {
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
