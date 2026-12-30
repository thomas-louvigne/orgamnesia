//! The action registry, single source of truth for the interfaces and the
//! presets: every action that can be given shortcuts, its id and its label.

/// An action that can be given shortcuts: its typed value, the id stored in
/// `keybindings.json` and the i18n key of its label.
pub struct ActionDef<A: 'static> {
    pub action: A,
    pub id: &'static str,
    pub label_key: &'static str,
}

/// Application actions (handled outside the editor).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppAction {
    NewPage, Save, OpenSettings, ShowShortcuts, QuickOpen, ProjectSearch, ProjectReplace, AddTag, CloseTab, NextTab, PrevTab, PageBack, PageForward,
    SplitVertical, SplitHorizontal, CloseSplit, SingleWindow, OtherWindow, NextRegion, PrevRegion, Quit,
    GitCommit, GitPull, GitPush, GitHistory,
    /// Git: the files changed since the last commit, and what changed in each.
    GitDiff,
    /// Git: a branch compared with this one and merged in (the window's page of
    /// the branches), a merge stopped on conflicts given up.
    GitMerge, GitMergeAbort,
    /// Git: the next file in conflict opened (a page with its bar, else the
    /// choice of a side); the changes left in the stash put back, thrown away.
    GitConflictNext, GitStashPop, GitStashDrop,
    ExportPdf, ExportHtml, Graph, SwitchProject,
    /// A file picked and opened: a page of the project in its tab, another one edited alone.
    OpenFile,
    Journal,
    /// Open a page of the project picked at random (not the one shown).
    RandomPage,
    /// Only the page, full screen: no columns, tabs nor bars.
    ZenMode,
    /// Rename the page; the TODO headlines, the tags, the pages linking here, the
    /// pages not created yet (the window's frames, the terminal's panels).
    RenamePage, TodosPanel, TagsPanel, BacklinksPanel, BrokenPanel,
    /// The list of the pages (its frame).
    PagesPanel,
    /// Quick capture (see `capture`): the page notes go to, beside the one in view.
    Capture,
    /// The folders of the pages: one made, the page open moved to one, one
    /// renamed (moved), one deleted. No shortcut by default.
    NewFolder, MovePage, RenameFolder, DeleteFolder,
    /// The page chosen in the list of the pages to the trash, asked first.
    DeletePage,
    /// The page tagged `:noexport:`: org-bloom doesn't publish it. No shortcut by default.
    NoExport,
    /// The agenda of the week (org-mode's `C-c a a`).
    Agenda,
    /// The page shown as a kanban board, or as text again (see `kanban`).
    Kanban,
    /// The page of the journal before or after the day shown (today, on
    /// another page), as org-journal's `C-c C-b` / `C-c C-f`.
    JournalPrevious, JournalNext,
    /// The terminal under the editor (terminal extension), shown or hidden.
    Terminal,
    /// The S3 extension's sync, now.
    S3Sync,
    /// Every unlinked mention of the page shown made a link (no shortcut by default).
    LinkMentions,
    /// The links to pages of the project written in the style of the settings
    /// (`org_compatible`: `[[file:Dragon.org][Dragon]]`, else `[[Dragon]]`).
    ConvertLinks,
    /// The file for AI assistants written at the root of the project (see `ai`).
    PrepareForAi,
}

/// Editor actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorAction {
    Copy, Cut, Paste, SelectAll, Undo, Redo, NewHeading,
    BeginningOfLine, EndOfLine, KillLine, KillWordForward, KillWordBackward, Yank,
    KillRegion, CopyRegion, DeleteCharForward, TransposeChars, TransposeWords,
    UpcaseWord, DowncaseWord, CapitalizeWord, UpcaseRegion, DowncaseRegion,
    DeleteHorizontalSpace, JustOneSpace, DeleteIndentation, ZapToChar, FillParagraph, YankPop,
    ForwardChar, BackwardChar, NextLine, PreviousLine, ForwardWord, BackwardWord,
    BeginningOfBuffer, EndOfBuffer, ScrollDown, ScrollUp, Recenter,
    BackwardSentence, ForwardSentence, BackwardParagraph, ForwardParagraph, BackwardElement, ForwardElement,
    BackToIndentation, PreviousHeading, NextHeading, BackwardHeading, ForwardHeading, UpHeading, OpenLink, PreviewLink, SetMark, KeyboardQuit,
    Find, FindPrevious, Replace, TableNextCell, TablePrevCell, GlobalCycle,
    InsertLink, InsertDate, InsertInactiveDate, InsertFootnote, InsertImage, InsertTagLinks, RefreshLinks,
    Bold, Italic, Underline, Strikethrough, Quote, Comment, TodoNext, TodoPrev, Schedule, Deadline,
    PromoteSubtree, DemoteSubtree, MoveLineUp, MoveLineDown, SpellNext, SpellCheck,
    /// The git conflict block of the caret (else the next one) resolved: this
    /// branch's text kept, the other's, or both (`conflict`).
    ConflictOurs, ConflictTheirs, ConflictBoth,
    /// The block of lines changed at the caret put back as in the last commit (`diff::revert`).
    GitRevertBlock,
}

/// The editor actions the command list (`>`) offers too, in the window and the
/// terminal: those worth a name. Not the moves, nor what only makes sense chained
/// at the keyboard (mark, zap, yank-pop), nor the clipboard (the right-click menu has it).
pub const PALETTE_EDITOR_ACTIONS: &[EditorAction] = {
    use EditorAction::*;
    &[
        InsertLink, InsertDate, InsertInactiveDate, InsertFootnote, InsertImage, InsertTagLinks, RefreshLinks,
        Bold, Italic, Underline, Strikethrough, Quote, Comment,
        NewHeading, TodoNext, TodoPrev, Schedule, Deadline, PromoteSubtree, DemoteSubtree, GlobalCycle, MoveLineUp, MoveLineDown,
        Find, Replace, OpenLink, PreviewLink, SpellNext, SpellCheck, ConflictOurs, ConflictTheirs, ConflictBoth, GitRevertBlock,
        UpcaseWord, DowncaseWord, CapitalizeWord, UpcaseRegion, DowncaseRegion, FillParagraph,
        Undo, Redo, SelectAll, DeleteHorizontalSpace, JustOneSpace, DeleteIndentation,
    ]
};

impl AppAction {
    pub fn from_id(id: &str) -> Option<Self> {
        APP_ACTIONS.iter().find(|d| d.id == id).map(|d| d.action)
    }
}

impl EditorAction {
    pub fn from_id(id: &str) -> Option<Self> {
        EDITOR_ACTIONS.iter().find(|d| d.id == id).map(|d| d.action)
    }
}

/// Other names an action is looked for by in the command list, besides its
/// label and its id: the words people use for it ("split screen").
pub fn aliases(id: &str) -> &'static [&'static str] {
    match id {
        "split_vertical" | "split_horizontal" => &["split screen", "split view", "écran partagé", "écran scindé", "diviser"],
        "close_split" | "single_window" => &["unsplit", "close split screen", "fermer le split"],
        "other_window" => &["switch split", "autre volet"],
        "kanban" => &["board", "columns", "tableau", "colonnes"],
        "link_mentions" => &["unlinked mentions", "mentions non liées", "lier"],
        "no_export" => &["noexport", "org-bloom", "unpublish", "private", "publier", "privé"],
        "convert_links" => &["org-mode", "orgzly", "bloom", "file:", "wiki"],
        _ => &[],
    }
}

/// Whether the action `id`, shown as `label`, is found by `q` (folded, as
/// `names::fold` does): in its label, its id ("split vertical") or an alias.
pub fn command_matches(id: &str, label: &str, q: &str) -> bool {
    use crate::names::fold;
    q.is_empty() || fold(label).contains(q) || fold(&id.replace('_', " ")).contains(q)
        || aliases(id).iter().any(|a| fold(a).contains(q))
}

#[cfg(test)]
#[test]
fn commands_found_by_id_and_alias() {
    assert!(command_matches("split_vertical", "Séparer l'éditeur (côte à côte)", "split"));
    assert!(command_matches("split_vertical", "Séparer l'éditeur (côte à côte)", "split screen"));
    assert!(command_matches("split_horizontal", "x", "ecran partage"));
    assert!(command_matches("bold", "Gras", "gras"));
    assert!(!command_matches("bold", "Gras", "split"));
}

pub const APP_ACTIONS: &[ActionDef<AppAction>] = &[
    ActionDef { action: AppAction::NewPage, id: "new_page",      label_key: "shortcut_new_page" },
    ActionDef { action: AppAction::Save, id: "save",          label_key: "shortcut_save" },
    ActionDef { action: AppAction::OpenSettings, id: "open_settings", label_key: "shortcut_settings" },
    ActionDef { action: AppAction::ShowShortcuts, id: "show_shortcuts", label_key: "shortcut_show_shortcuts" },
    ActionDef { action: AppAction::QuickOpen, id: "quick_open",    label_key: "shortcut_quick_open" },
    ActionDef { action: AppAction::ProjectSearch, id: "project_search",   label_key: "shortcut_project_search" },
    ActionDef { action: AppAction::ProjectReplace, id: "project_replace", label_key: "shortcut_project_replace" },
    ActionDef { action: AppAction::AddTag, id: "add_tag",                 label_key: "shortcut_add_tag" },
    ActionDef { action: AppAction::CloseTab, id: "close_tab",     label_key: "shortcut_close_tab" },
    ActionDef { action: AppAction::NextTab, id: "next_tab",      label_key: "shortcut_next_tab" },
    ActionDef { action: AppAction::PrevTab, id: "prev_tab",      label_key: "shortcut_prev_tab" },
    ActionDef { action: AppAction::PageBack, id: "page_back",     label_key: "shortcut_page_back" },
    ActionDef { action: AppAction::PageForward, id: "page_forward", label_key: "shortcut_page_forward" },
    ActionDef { action: AppAction::SplitVertical, id: "split_vertical",   label_key: "shortcut_split_vertical" },
    ActionDef { action: AppAction::SplitHorizontal, id: "split_horizontal", label_key: "shortcut_split_horizontal" },
    ActionDef { action: AppAction::CloseSplit, id: "close_split",      label_key: "shortcut_close_split" },
    ActionDef { action: AppAction::SingleWindow, id: "single_window",    label_key: "shortcut_single_window" },
    ActionDef { action: AppAction::OtherWindow, id: "other_window",     label_key: "shortcut_other_window" },
    ActionDef { action: AppAction::NextRegion, id: "next_region",      label_key: "shortcut_next_region" },
    ActionDef { action: AppAction::PrevRegion, id: "prev_region",      label_key: "shortcut_prev_region" },
    ActionDef { action: AppAction::Quit, id: "quit",             label_key: "shortcut_quit" },
    ActionDef { action: AppAction::GitCommit, id: "git_commit",  label_key: "shortcut_git_commit" },
    ActionDef { action: AppAction::GitPull, id: "git_pull",      label_key: "shortcut_git_pull" },
    ActionDef { action: AppAction::GitPush, id: "git_push",      label_key: "shortcut_git_push" },
    ActionDef { action: AppAction::GitHistory, id: "git_history", label_key: "shortcut_git_history" },
    ActionDef { action: AppAction::GitDiff, id: "git_diff", label_key: "shortcut_git_diff" },
    ActionDef { action: AppAction::GitMerge, id: "git_merge", label_key: "shortcut_git_merge" },
    ActionDef { action: AppAction::GitMergeAbort, id: "git_merge_abort", label_key: "shortcut_git_merge_abort" },
    ActionDef { action: AppAction::GitConflictNext, id: "git_conflict_next", label_key: "shortcut_git_conflict_next" },
    ActionDef { action: AppAction::GitStashPop, id: "git_stash_pop", label_key: "shortcut_git_stash_pop" },
    ActionDef { action: AppAction::GitStashDrop, id: "git_stash_drop", label_key: "shortcut_git_stash_drop" },
    ActionDef { action: AppAction::ExportPdf, id: "export_pdf",  label_key: "shortcut_export_pdf" },
    ActionDef { action: AppAction::ExportHtml, id: "export_html", label_key: "shortcut_export_html" },
    ActionDef { action: AppAction::Graph, id: "graph", label_key: "shortcut_graph" },
    ActionDef { action: AppAction::SwitchProject, id: "switch_project", label_key: "shortcut_switch_project" },
    ActionDef { action: AppAction::OpenFile, id: "open_file", label_key: "shortcut_open_file" },
    ActionDef { action: AppAction::Journal, id: "journal", label_key: "shortcut_journal" },
    ActionDef { action: AppAction::RandomPage, id: "random_page", label_key: "shortcut_random_page" },
    ActionDef { action: AppAction::Capture, id: "capture", label_key: "shortcut_capture" },
    ActionDef { action: AppAction::NewFolder, id: "new_folder", label_key: "shortcut_new_folder" },
    ActionDef { action: AppAction::MovePage, id: "move_page", label_key: "shortcut_move_page" },
    ActionDef { action: AppAction::RenameFolder, id: "rename_folder", label_key: "shortcut_rename_folder" },
    ActionDef { action: AppAction::DeleteFolder, id: "delete_folder", label_key: "shortcut_delete_folder" },
    ActionDef { action: AppAction::DeletePage, id: "delete_page", label_key: "shortcut_delete_page" },
    ActionDef { action: AppAction::NoExport, id: "no_export", label_key: "shortcut_no_export" },
    ActionDef { action: AppAction::ZenMode, id: "zen_mode", label_key: "shortcut_zen_mode" },
    ActionDef { action: AppAction::RenamePage, id: "rename_page", label_key: "shortcut_rename_page" },
    ActionDef { action: AppAction::TodosPanel, id: "panel_todos", label_key: "shortcut_panel_todos" },
    ActionDef { action: AppAction::TagsPanel, id: "panel_tags", label_key: "shortcut_panel_tags" },
    ActionDef { action: AppAction::BacklinksPanel, id: "panel_backlinks", label_key: "shortcut_panel_backlinks" },
    ActionDef { action: AppAction::BrokenPanel, id: "panel_broken", label_key: "shortcut_panel_broken" },
    ActionDef { action: AppAction::Agenda, id: "agenda", label_key: "shortcut_agenda" },
    ActionDef { action: AppAction::Kanban, id: "kanban", label_key: "shortcut_kanban" },
    ActionDef { action: AppAction::JournalPrevious, id: "journal_previous", label_key: "shortcut_journal_previous" },
    ActionDef { action: AppAction::JournalNext, id: "journal_next", label_key: "shortcut_journal_next" },
    ActionDef { action: AppAction::PagesPanel, id: "panel_pages", label_key: "shortcut_panel_pages" },
    ActionDef { action: AppAction::Terminal, id: "terminal", label_key: "shortcut_terminal" },
    ActionDef { action: AppAction::S3Sync, id: "s3_sync", label_key: "shortcut_s3_sync" },
    ActionDef { action: AppAction::LinkMentions, id: "link_mentions", label_key: "shortcut_link_mentions" },
    ActionDef { action: AppAction::ConvertLinks, id: "convert_links", label_key: "shortcut_convert_links" },
    ActionDef { action: AppAction::PrepareForAi, id: "prepare_for_ai", label_key: "shortcut_prepare_for_ai" },
];

/// Every editor action, whatever the profile: a profile simply leaves the ones
/// it doesn't use unbound.
pub const EDITOR_ACTIONS: &[ActionDef<EditorAction>] = &[
    ActionDef { action: EditorAction::Copy, id: "copy",                label_key: "shortcut_copy" },
    ActionDef { action: EditorAction::Cut, id: "cut",                 label_key: "shortcut_cut" },
    ActionDef { action: EditorAction::Paste, id: "paste",               label_key: "shortcut_paste" },
    ActionDef { action: EditorAction::SelectAll, id: "select_all",          label_key: "shortcut_select_all" },
    ActionDef { action: EditorAction::Undo, id: "undo",                label_key: "shortcut_undo_edit" },
    ActionDef { action: EditorAction::Redo, id: "redo",                label_key: "shortcut_redo" },
    ActionDef { action: EditorAction::NewHeading, id: "new_heading",         label_key: "shortcut_new_heading" },
    ActionDef { action: EditorAction::BeginningOfLine, id: "beginning_of_line",   label_key: "shortcut_bol" },
    ActionDef { action: EditorAction::EndOfLine, id: "end_of_line",         label_key: "shortcut_eol" },
    ActionDef { action: EditorAction::KillLine, id: "kill_line",           label_key: "shortcut_kill_line" },
    ActionDef { action: EditorAction::KillWordForward, id: "kill_word_forward",   label_key: "shortcut_kill_word_fwd" },
    ActionDef { action: EditorAction::KillWordBackward, id: "kill_word_backward",  label_key: "shortcut_kill_word_bwd" },
    ActionDef { action: EditorAction::Yank, id: "yank",                label_key: "shortcut_yank" },
    ActionDef { action: EditorAction::KillRegion, id: "kill_region",         label_key: "shortcut_kill_region" },
    ActionDef { action: EditorAction::CopyRegion, id: "copy_region",         label_key: "shortcut_copy_region" },
    ActionDef { action: EditorAction::DeleteCharForward, id: "delete_char_forward", label_key: "shortcut_del_char_fwd" },
    ActionDef { action: EditorAction::TransposeChars, id: "transpose_chars",   label_key: "shortcut_transpose_chars" },
    ActionDef { action: EditorAction::TransposeWords, id: "transpose_words",   label_key: "shortcut_transpose_words" },
    ActionDef { action: EditorAction::UpcaseWord, id: "upcase_word",           label_key: "shortcut_upcase_word" },
    ActionDef { action: EditorAction::DowncaseWord, id: "downcase_word",       label_key: "shortcut_downcase_word" },
    ActionDef { action: EditorAction::CapitalizeWord, id: "capitalize_word",   label_key: "shortcut_capitalize_word" },
    ActionDef { action: EditorAction::UpcaseRegion, id: "upcase_region",       label_key: "shortcut_upcase_region" },
    ActionDef { action: EditorAction::DowncaseRegion, id: "downcase_region",   label_key: "shortcut_downcase_region" },
    ActionDef { action: EditorAction::DeleteHorizontalSpace, id: "delete_horizontal_space", label_key: "shortcut_delete_horizontal_space" },
    ActionDef { action: EditorAction::JustOneSpace, id: "just_one_space",      label_key: "shortcut_just_one_space" },
    ActionDef { action: EditorAction::DeleteIndentation, id: "delete_indentation", label_key: "shortcut_delete_indentation" },
    ActionDef { action: EditorAction::ZapToChar, id: "zap_to_char",            label_key: "shortcut_zap_to_char" },
    ActionDef { action: EditorAction::FillParagraph, id: "fill_paragraph",     label_key: "shortcut_fill_paragraph" },
    ActionDef { action: EditorAction::YankPop, id: "yank_pop",                 label_key: "shortcut_yank_pop" },
    ActionDef { action: EditorAction::ForwardChar, id: "forward_char",        label_key: "shortcut_forward_char" },
    ActionDef { action: EditorAction::BackwardChar, id: "backward_char",       label_key: "shortcut_backward_char" },
    ActionDef { action: EditorAction::NextLine, id: "next_line",           label_key: "shortcut_next_line" },
    ActionDef { action: EditorAction::PreviousLine, id: "previous_line",       label_key: "shortcut_previous_line" },
    ActionDef { action: EditorAction::ForwardWord, id: "forward_word",        label_key: "shortcut_forward_word" },
    ActionDef { action: EditorAction::BackwardWord, id: "backward_word",       label_key: "shortcut_backward_word" },
    ActionDef { action: EditorAction::BeginningOfBuffer, id: "beginning_of_buffer", label_key: "shortcut_bob" },
    ActionDef { action: EditorAction::EndOfBuffer, id: "end_of_buffer",       label_key: "shortcut_eob" },
    ActionDef { action: EditorAction::ScrollDown, id: "scroll_down",         label_key: "shortcut_scroll_down" },
    ActionDef { action: EditorAction::ScrollUp, id: "scroll_up",           label_key: "shortcut_scroll_up" },
    ActionDef { action: EditorAction::Recenter, id: "recenter",            label_key: "shortcut_recenter" },
    ActionDef { action: EditorAction::BackwardSentence, id: "backward_sentence",   label_key: "shortcut_backward_sentence" },
    ActionDef { action: EditorAction::ForwardSentence, id: "forward_sentence",    label_key: "shortcut_forward_sentence" },
    ActionDef { action: EditorAction::BackwardParagraph, id: "backward_paragraph",  label_key: "shortcut_backward_paragraph" },
    ActionDef { action: EditorAction::ForwardParagraph, id: "forward_paragraph",   label_key: "shortcut_forward_paragraph" },
    ActionDef { action: EditorAction::BackToIndentation, id: "back_to_indentation", label_key: "shortcut_back_to_indentation" },
    ActionDef { action: EditorAction::PreviousHeading, id: "previous_heading",    label_key: "shortcut_previous_heading" },
    ActionDef { action: EditorAction::NextHeading, id: "next_heading",        label_key: "shortcut_next_heading" },
    ActionDef { action: EditorAction::BackwardHeading, id: "backward_heading", label_key: "shortcut_backward_heading" },
    ActionDef { action: EditorAction::ForwardHeading, id: "forward_heading",   label_key: "shortcut_forward_heading" },
    ActionDef { action: EditorAction::BackwardElement, id: "backward_element", label_key: "shortcut_backward_element" },
    ActionDef { action: EditorAction::ForwardElement, id: "forward_element",   label_key: "shortcut_forward_element" },
    ActionDef { action: EditorAction::UpHeading, id: "up_heading",             label_key: "shortcut_up_heading" },
    ActionDef { action: EditorAction::OpenLink, id: "open_link",           label_key: "shortcut_open_link" },
    ActionDef { action: EditorAction::PreviewLink, id: "preview_link",     label_key: "shortcut_preview_link" },
    ActionDef { action: EditorAction::SetMark, id: "set_mark",            label_key: "shortcut_set_mark" },
    ActionDef { action: EditorAction::KeyboardQuit, id: "keyboard_quit",       label_key: "shortcut_keyboard_quit" },
    ActionDef { action: EditorAction::Find, id: "find",                label_key: "shortcut_find" },
    ActionDef { action: EditorAction::FindPrevious, id: "find_previous",       label_key: "shortcut_find_previous" },
    ActionDef { action: EditorAction::Replace, id: "replace",             label_key: "shortcut_replace" },
    ActionDef { action: EditorAction::TableNextCell, id: "table_next_cell",     label_key: "shortcut_table_next_cell" },
    ActionDef { action: EditorAction::TablePrevCell, id: "table_prev_cell",     label_key: "shortcut_table_prev_cell" },
    ActionDef { action: EditorAction::GlobalCycle, id: "global_cycle",         label_key: "shortcut_global_cycle" },
    ActionDef { action: EditorAction::InsertLink, id: "insert_link",           label_key: "shortcut_insert_link" },
    ActionDef { action: EditorAction::InsertDate, id: "insert_date",           label_key: "shortcut_insert_date" },
    ActionDef { action: EditorAction::InsertInactiveDate, id: "insert_inactive_date", label_key: "shortcut_insert_inactive_date" },
    ActionDef { action: EditorAction::InsertFootnote, id: "insert_footnote", label_key: "shortcut_insert_footnote" },
    ActionDef { action: EditorAction::InsertImage, id: "insert_image", label_key: "image_insert" },
    ActionDef { action: EditorAction::InsertTagLinks, id: "insert_tag_links", label_key: "shortcut_insert_tag_links" },
    ActionDef { action: EditorAction::RefreshLinks, id: "refresh_links", label_key: "shortcut_refresh_links" },
    ActionDef { action: EditorAction::Bold, id: "bold",                label_key: "shortcut_bold" },
    ActionDef { action: EditorAction::Italic, id: "italic",              label_key: "shortcut_italic" },
    ActionDef { action: EditorAction::Underline, id: "underline",           label_key: "shortcut_underline" },
    ActionDef { action: EditorAction::Strikethrough, id: "strikethrough",       label_key: "shortcut_strikethrough" },
    ActionDef { action: EditorAction::Quote, id: "quote",               label_key: "shortcut_quote" },
    ActionDef { action: EditorAction::Comment, id: "comment",           label_key: "shortcut_comment" },
    ActionDef { action: EditorAction::TodoNext, id: "todo_next",           label_key: "shortcut_todo_next" },
    ActionDef { action: EditorAction::TodoPrev, id: "todo_prev",           label_key: "shortcut_todo_prev" },
    ActionDef { action: EditorAction::Schedule, id: "schedule",            label_key: "shortcut_schedule" },
    ActionDef { action: EditorAction::Deadline, id: "deadline",            label_key: "shortcut_deadline" },
    ActionDef { action: EditorAction::PromoteSubtree, id: "promote_subtree", label_key: "shortcut_promote_subtree" },
    ActionDef { action: EditorAction::DemoteSubtree, id: "demote_subtree",   label_key: "shortcut_demote_subtree" },
    ActionDef { action: EditorAction::MoveLineUp, id: "move_line_up",       label_key: "shortcut_move_line_up" },
    ActionDef { action: EditorAction::MoveLineDown, id: "move_line_down",   label_key: "shortcut_move_line_down" },
    ActionDef { action: EditorAction::SpellNext, id: "spell_next",       label_key: "shortcut_spell_next" },
    ActionDef { action: EditorAction::SpellCheck, id: "spell_check",     label_key: "shortcut_spell_check" },
    ActionDef { action: EditorAction::ConflictOurs, id: "conflict_ours",     label_key: "shortcut_conflict_ours" },
    ActionDef { action: EditorAction::ConflictTheirs, id: "conflict_theirs", label_key: "shortcut_conflict_theirs" },
    ActionDef { action: EditorAction::ConflictBoth, id: "conflict_both",     label_key: "shortcut_conflict_both" },
    ActionDef { action: EditorAction::GitRevertBlock, id: "git_revert_block", label_key: "shortcut_git_revert_block" },
];

/// Preset ids available in the UI (VI intentionally left as a future addition).
pub const EDITOR_PRESETS: &[&str] = &["classic", "emacs"];

pub fn is_builtin(id: &str) -> bool {
    EDITOR_PRESETS.contains(&id)
}
