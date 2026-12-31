//! What `settings.yaml` says of each setting: its description, its section,
//! those the terminal ignores (and why), the notes at the top of the files.

/// The settings that do nothing in the terminal interface (`orgamnesia -nw`),
/// and why; written as comments above them in `settings.yaml`.
pub const TUI_UNSUPPORTED: &[(&str, &str)] = &[
    ("org_bloom_path", NOT_YET), ("org_bloom_enabled", NOT_YET), ("org_bloom_zip", NOT_YET), ("org_bloom_no_external_deps", NOT_YET),
    ("language", "the terminal is in English for now"),
    ("theme", "the terminal has its own colours"), ("theme_light", "the terminal has its own colours"), ("theme_dark", "the terminal has its own colours"),
    ("ligatures", "the font is the terminal's"), ("title_sizes", "a terminal has a single size of type"), ("format_bar", LAYOUT),
        ("indent_headings", NOT_YET),     ("show_images", NO_IMAGES), ("show_video_thumbnails", NO_IMAGES), ("embed_videos", NO_IMAGES), ("video_files", NO_IMAGES),
    ("image_size_format", NO_IMAGES), ("show_excalidraw", NO_IMAGES),
    ("link_preview", MOUSE), ("link_preview_trigger", MOUSE),
    ("webkit_emoji_shortcuts", "the window's engine (WebKitGTK) only"),
    ("shortcut_tips", LAYOUT),
        ("show_brand", LAYOUT), ("show_page_title", LAYOUT), ("show_page_nav", LAYOUT), ("show_quit_button", LAYOUT),
    ("show_pages", LAYOUT), ("show_backlinks", LAYOUT), ("show_mentions", LAYOUT), ("show_tags", LAYOUT), ("show_broken_links", LAYOUT),
    ("show_tips", LAYOUT), ("show_todos", LAYOUT), ("show_project", LAYOUT), ("show_git", LAYOUT),
    ("show_settings_button", LAYOUT), ("frames_left", LAYOUT), ("frames_right", LAYOUT),
    ("show_org_bloom", LAYOUT), ("show_graph", LAYOUT),
    ("spell_enabled", NOT_YET), ("spell_language", NOT_YET), ("spell_dict_dir", NOT_YET),
    ("git_unpushed_marker", NOT_YET),
    ("check_updates", UPDATES), ("skipped_update", UPDATES),
];
const NOT_YET: &str = "not in the terminal yet";
const NO_IMAGES: &str = "no images in a terminal";
const LAYOUT: &str = "the window's layout";
const MOUSE: &str = "on mouse hover, in the window";
const UPDATES: &str = "updates go through the window";

/// What each setting of `settings.yaml` does, written as a comment above it.
/// Every setting has one (see the test `every_setting_is_described`).
pub const DESCRIPTIONS: &[(&str, &str)] = &[
    ("language", "Language of the interface: fr, en, de or es."),
    ("default_format", "Format of the new pages: org (.org) or markdown (.md). When two pages share a name,\n[[Name]] leads to the one in this format."),
    ("single_format", "true: only the pages in the default format are read, the others are ignored."),
    ("ask_format", "true: the format (org or markdown) of each new page is asked."),
    ("restore_session", "On start, open again the pages and split windows open when the app was quit."),
    ("check_updates", "Look for a new version of the app when it starts."),
    ("skipped_update", "A new version you chose to skip: not offered again. Set by the app."),
    ("org_compatible", "Compatible with org-mode (Emacs, Orgzly, Bloom), beta: links to pages written\nas org-mode does (see org_id_links), only org-mode pages read and written (the Markdown ones stay on the\ndisk, out of the app; default_format, ask_format and single_format set aside), and only what org-mode reads is read: no #tags, no dashes in\n:tags:, no [[Page|text]], [[Page#Heading]] or [text](Page.md) in org pages, image sizes as\n#+ATTR_ORG:, includes as #+INCLUDE:. The settings of these stay as they are, for when it is off. The command\n\"Convert the links of the project\" rewrites the links already written."),
    ("org_id_links", "With org_compatible, links written [[id:…][Page]], an :ID: property added to the pages and\nheadlines they lead to: the only links Emacs, Orgzly and Bloom all follow. false:\n[[file:Folder/Page.org][Page]], nothing added to the pages (Orgzly follows few of them)."),
    ("orgzly_ignore", "Write in .orgzlyignore, in the project's folder, the folders that are not notes (the templates'\nand the trash .trash/), for Orgzly to leave them aside. Your own lines in it are kept."),
    ("org_links", "In org pages, also read as links: [[Page|text]] (pipe), [[Page#Heading]] (hash),\n[text](Page.md) (markdown)."),
    ("md_links", "The same in Markdown pages."),
    ("include_format", "How an include (the text of another page or section, which org-bloom writes in place) is\nwritten in org pages, once a page is chosen after ![[ on a line of its own: org\n(#+INCLUDE: \"Page.org::*Heading\") or obsidian (![[Page#Heading]], always the one of Markdown pages).\nBoth are read."),
    ("case_insensitive_links", "Links ignore case and accents: [[elodie]] leads to the page Élodie."),
    ("update_links_on_rename", "When a page is renamed (or moved), the links to it in the other pages follow."),
    ("click_follows_links", "A plain click on a link follows it. false: Ctrl+click follows it, a click places the cursor."),
    ("hashtag_links", "A word after a hash (#idea) is a tag, and a link to the page of that name."),
    ("hashtag_dashes", "Tags may hold dashes: #my-tag."),
    ("org_tag_links", "Org tags (:tag: on headlines, #+FILETAGS:, :tag: in the text) are links to the page of\nthat name."),
    ("org_tag_dashes", "Org tags may hold dashes: :my-tag: (org-mode itself does not allow them)."),
    ("mark_broken_links", "A mark in the margin of the lines holding a link to a page or file that does not exist."),
    ("link_preview", "A preview of the page a link leads to, shown over the link."),
    ("link_preview_trigger", "When the preview shows: ctrl (mouse over the link, Ctrl held) or hover (mouse resting on it)."),
    ("embed_videos", "A click on a video's thumbnail plays it in the app instead of the browser."),
    ("video_files", "A line holding only a link to a video file (.webm, .mp4, .ogv) shows its first frame;\na click plays it in the app."),
    ("autosave", "Save the page at every change (window and terminal). false: only with the save shortcut,\nor when leaving the page."),
    ("electric_mode", "Typing a bracket or a quote with text selected puts the selection inside."),
    ("electric_emphasis", "With electric_mode: typing * / or _ with text selected makes it bold, italic or underlined."),
    ("find_match_case", "The search in the page starts case and accent sensitive."),
    ("indent_headings", "The text under a headline indented to its title (on screen only: the file is unchanged)."),
    ("tab_folds", "Tab on a headline folds or unfolds it, as in org-mode."),
    ("todo_enabled", "TODO keywords on headlines (* TODO Title), stepped through with a shortcut."),
    ("todo_keywords", "The TODO keywords, in order; those after | mean done. Example: TODO DOING | DONE."),
    ("assignee_property", "The people of a task (org-mode) written in its :ASSIGNEE: property (alice bob), not as @name after its title. Both are read."),
    ("delete_empty_pages", "On quit, the pages with no text (only spaces or *) go to the trash."),
    ("delete_title_only_pages", "On quit, the pages holding only their title heading go to the trash."),
    ("trash_auto_empty", "When a project opens, its trash is emptied of the old pages (the two settings below)."),
    ("trash_keep_days", "Days a deleted page stays in the trash. 0: no limit."),
    ("trash_max_bytes", "Size of the trash in bytes beyond which its oldest pages go for good. 0: no limit."),
    ("templates_folder", "Folder of the page templates, in the project: templates, _meta/Templates…"),
    ("show_page_title", "The page's title (its #+TITLE:, else its name) in large type above the editor."),
    ("show_page_nav", "Back and forward arrows around the page title."),
    ("format_bar", "The formatting bar (bold, italic, link, lists…): off, always (under the page title) or\nhover (only while the mouse is on the title)."),
    ("show_line_numbers", "Line numbers in the margin."),
    ("show_extensions", "The extension of the files (.org, .md) in the list of the pages."),
    ("show_images", "Images drawn in the page (a line holding only a link to an image)."),
    ("image_size_format", "How an image's size is written: org (#+ATTR_ORG: :width 300 on the line above),\nlogseq ({:width 300} after the link) or obsidian (![[photo.png|300]], in Markdown pages;\norg in org-mode pages)."),
    ("show_excalidraw", "Excalidraw drawings (.excalidraw.svg, .excalidraw.png) drawn like images."),
    ("show_video_thumbnails", "A line holding only a video link (YouTube, Vimeo, Dailymotion, Twitch, PeerTube) shows\nits thumbnail."),
    ("hide_leading_stars", "Only the last star of a headline shown (  * Title), as Emacs' org-hide-leading-stars."),
    ("live_preview", "The markup (* / [[ ]] # …) fades away but on the cursor's line: the text reads as rendered."),
    ("title_sizes", "Headlines in larger type, the first level the largest (the window only)."),
    ("ligatures", "The font's ligatures in the editor: -> drawn as an arrow, != as ≠…"),
    ("link_text_first", "A link's text in bold, its target dimmed."),
    ("frames_left", "Frames of the column left of the editor, top to bottom. Names: brand, project, git, pages,\nsettings, backlinks, mentions, tags, todos, broken, quit, org_bloom, graph, tips."),
    ("frames_right", "Frames of the column right of the editor (same names)."),
    ("show_brand", "The app's name and logo."),
    ("show_project", "The name of the open project, with the menu of the projects."),
    ("show_git", "The git state of the project (with the git extension on)."),
    ("show_pages", "The frame listing the pages."),
    ("show_backlinks", "The frame of the pages linking to the open one."),
    ("show_mentions", "The frame of the unlinked mentions: where other pages name the open one without a link."),
    ("show_tags", "The frame of the tags."),
    ("show_broken_links", "The frame of the links to pages not created yet."),
    ("show_todos", "The frame of the project's headlines with a TODO keyword."),
    ("show_org_bloom", "The button building the site (with the org-bloom extension on)."),
    ("show_graph", "The graph button (with the graph extension on)."),
    ("show_tips", "The “Did you know?” frame."),
    ("show_quit_button", "The quit button."),
    ("show_settings_button", "The button opening the settings."),
    ("theme", "How the theme is chosen: auto (follow the system: theme_light while it is light,\ntheme_dark while it is dark), light (always theme_light), dark (always theme_dark)."),
    ("theme_light", "The light theme: light, catppuccin-latte, gruvbox-light, rose-pine-dawn, solarized, tokyo-day,\npaper, or the name of one of yours (themes/<name>.css)."),
    ("theme_dark", "The dark theme: dark, catppuccin, gruvbox, rose-pine, solarized-dark, tokyo-night, dracula,\nfjord, or the name of one of yours (themes/<name>.css)."),
    ("keybinding_profile", "The shortcuts in use: classic, emacs, or the name of one of yours (keybindings/<name>.yaml)."),
    ("emacs_mark", "Ctrl+Space starts a selection that follows the cursor, as Emacs' mark."),
    ("webkit_emoji_shortcuts", "The window's engine (WebKitGTK) opens its emoji picker on its own shortcuts.\nfalse: the app blocks them."),
    ("shortcut_tips", "An action that has a shortcut, used without it (a button, a menu, the quick open), recalls the shortcut (a few times)."),
    ("spell_enabled", "Spelling: the words the dictionary does not know underlined in red."),
    ("spell_language", "Dictionary used: fr_FR, en_US… Empty: the one of the interface language."),
    ("spell_dict_dir", "A folder of Hunspell dictionaries (.aff + .dic) looked in before the system's."),
    ("org_bloom_enabled", "org-bloom extension: a button builds a website from the project."),
    ("org_bloom_path", "Command running org-bloom. Empty: org-bloom."),
    ("org_bloom_zip", "org-bloom also zips the site, into <output_dir>.zip."),
    ("org_bloom_no_external_deps", "org-bloom builds without the project's hand-made web folders (--no-external-deps)."),
    ("git_status_enabled", "Git extension: the git state of the project shown under its name."),
    ("git_ssh_key", "Private SSH key used to pull and push. Empty: your usual SSH setup."),
    ("git_fetch_minutes", "Fetch the remote every so many minutes and when the project opens, so that the commits\nto pull are counted. 0: never."),
    ("git_pull_rebase", "When your history and the remote's diverged, a pull replays your commits on the remote's\n(--rebase); when that meets a conflict, or with false, the remote branch is merged in,\nstopping on the conflicts, resolved in the pages."),
    ("git_unpushed_marker", "The pages that differ from the remote marked in the list of the pages."),
    ("git_changed_lines", "The lines changed since the last commit marked beside their number (needs show_line_numbers)."),
    ("git_commit_push", "The commit window's main button also pushes."),
    ("git_commit_template", "The commit message proposed; {date}, {time}, {count} and {files} are replaced.\nEmpty: a summary and the list of the files."),
    ("git_auto_sync_minutes", "Every so many minutes: commit the changes, pull, then push. 0: never."),
    ("git_sync_on_quit", "The same sync (commit, pull, push) when the app quits."),
    ("graph_enabled", "Graph extension: the pages and their links drawn in 3D."),
    ("journal_enabled", "Journal extension: a shortcut opens the page of the day, named by its date (2026-11-24)."),
    ("terminal_enabled", "Terminal extension: the user's shell under the editor, shown or hidden by its shortcut (F12)."),
    ("terminal_folder", "Terminal extension: the folder the shell starts in, relative to the project (empty: the project's root)."),
    ("terminal_shell", "Terminal extension: the shell started, as bash or /usr/bin/fish (empty: the user's, $SHELL)."),
    ("s3_enabled", "S3 extension (beta): the project's files kept in a bucket (Amazon S3, MinIO, R2, Scaleway…), synced\nwhen the project opens, on each change and every s3_sync_minutes."),
    ("s3_endpoint", "Address of the S3 service, as https://s3.fr-par.scw.cloud. Empty: Amazon S3."),
    ("s3_region", "Region of the bucket (us-east-1, eu-west-3, fr-par…)."),
    ("s3_bucket", "Name of the bucket."),
    ("s3_prefix", "Folder of the project in the bucket. Empty: the name of the project's folder."),
    ("s3_access_key", "Access key of the S3 account."),
    ("s3_secret_key", "Secret key of the S3 account (written as is in this file)."),
    ("s3_sync_minutes", "Also synced every so many minutes, for the changes made elsewhere. 0: only on the changes here."),
    ("journal_folder", "Folder of the journal's pages, next to pages/ (an existing posts/ or daily/ is taken instead)."),
];

/// The settings by the tab of the settings window showing them, in its order:
/// how `settings.yaml` is written, each tab as a comment above its settings.
pub const SECTIONS: &[(&str, &[&str])] = &[
    ("General", &["language", "default_format", "single_format", "ask_format", "restore_session", "check_updates", "skipped_update"]),
    ("Links", &["org_compatible", "org_id_links", "org_links", "md_links", "include_format", "case_insensitive_links", "update_links_on_rename", "click_follows_links", "hashtag_links", "hashtag_dashes",
        "org_tag_links", "org_tag_dashes", "mark_broken_links", "link_preview", "link_preview_trigger", "embed_videos", "video_files"]),
    ("Editing", &["autosave", "electric_mode", "electric_emphasis", "find_match_case", "indent_headings", "tab_folds",
        "todo_enabled", "todo_keywords", "assignee_property", "delete_empty_pages", "delete_title_only_pages", "trash_auto_empty", "trash_keep_days", "trash_max_bytes"]),
    ("Templates", &["templates_folder", "orgzly_ignore"]),
    ("Display", &["show_page_title", "show_page_nav", "format_bar", "show_line_numbers", "show_extensions", "show_images", "image_size_format", "show_excalidraw",
        "show_video_thumbnails", "hide_leading_stars", "live_preview", "title_sizes", "ligatures", "link_text_first"]),
    ("Frames", &["frames_left", "frames_right", "show_brand", "show_project", "show_git", "show_pages", "show_backlinks", "show_mentions", "show_tags",
        "show_broken_links", "show_todos", "show_org_bloom", "show_graph", "show_tips", "show_quit_button", "show_settings_button"]),
    ("Themes", &["theme", "theme_light", "theme_dark"]),
    ("Shortcuts", &["keybinding_profile", "emacs_mark", "webkit_emoji_shortcuts", "shortcut_tips"]),
    ("Spelling", &["spell_enabled", "spell_language", "spell_dict_dir"]),
    ("Extensions", &["org_bloom_enabled", "org_bloom_path", "org_bloom_zip", "org_bloom_no_external_deps", "git_status_enabled",
        "git_ssh_key", "git_fetch_minutes", "git_pull_rebase", "git_unpushed_marker", "git_changed_lines", "git_commit_push", "git_commit_template",
        "git_auto_sync_minutes", "git_sync_on_quit", "graph_enabled", "journal_enabled", "journal_folder", "terminal_enabled",
        "terminal_folder", "terminal_shell", "s3_enabled", "s3_endpoint", "s3_region", "s3_bucket", "s3_prefix",
        "s3_access_key", "s3_secret_key", "s3_sync_minutes"]),
];

/// The extensions, in the section `Extensions`: each by its first setting, its
/// name written as a comment above it to set them apart.
pub const EXTENSIONS: &[(&str, &str)] = &[
    ("org_bloom_enabled", "org-bloom"), ("git_status_enabled", "Git"), ("graph_enabled", "Graph"),
    ("journal_enabled", "Journal"), ("terminal_enabled", "Terminal"),
    ("s3_enabled", "S3"),
];

/// What the app writes at the top of `settings.yaml`.
pub(super) const SETTINGS_NOTE: &str = "\
# Orgamnesia settings. Each setting is explained in the comment above it; a setting
# missing from this file (or null) takes its default value.
# Saved, a change applies at once in the window, at the next start in the terminal.
# The app writes this file again when a setting changes in the settings window:
# the comments you added are then lost.
# “# window only: …” after a setting: it does nothing in the terminal version
# (orgamnesia -nw), for the reason given.
";

/// What the app writes at the top of a keybinding profile: the shortcuts the
/// terminal interface can't do, and why.
pub const PROFILE_NOTE: &str = "\
# Terminal version (orgamnesia -nw): these shortcuts work in the window only.
# - export_pdf, export_html: the export needs the window's renderer (HTML, printing).
# - Ctrl+Shift+…, Ctrl+Tab, Ctrl+Shift+Tab: some terminals keep them (kitty: its tabs,
#   copy and paste…), the app never gets them; give these actions another key too.
# - Ctrl+, Ctrl+/ Ctrl+Enter: only terminals with kitty's keyboard protocol (kitty, foot,
#   WezTerm, Ghostty…) tell them from other keys.
";
