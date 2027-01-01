//! What an editor pane knows of its page: the page text, the view of it the
//! textarea holds (tables and images drawn, folds hidden), the caret and mark.

use leptos::prelude::*;
use wasm_bindgen::{prelude::Closure, JsCast};
use wasm_bindgen_futures::spawn_local;

use super::{
    dom::{after_tick, caret, center, get_pos, number_digits, reveal, set_cursor, set_selection, table_lines, text_columns, Textarea, CHAR_WIDTH, LINE_HEIGHT},
    images::{image_src, image_url, load_size, ImageSizes},
};
use crate::{images, state::{AppCtx, Tab}, tables};
use orgamnesia_core::TodoKeywords;

/// The signals of an editor pane, shared by its event handlers.
#[derive(Clone, Copy)]
pub struct Pane {
    pub ctx: AppCtx,
    pub area: NodeRef<leptos::html::Textarea>,
    /// Text of the page, and whether it is unsaved.
    pub content: RwSignal<String>,
    pub dirty: RwSignal<bool>,
    history: StoredValue<crate::history::History>,
    /// None: find bar closed; Some(with_replace).
    pub find: RwSignal<Option<bool>>,
    /// Page position of the caret.
    pub focus_pos: RwSignal<Option<usize>>,
    /// The last jump put in the middle of the view: its page range and the scroll it gave.
    centered: StoredValue<Option<(usize, usize, i32)>>,
    /// Folded parts of the page (Tab on a headline), as page ranges: see `folding`.
    pub folds: RwSignal<Vec<(usize, usize)>>,
    /// The view the textarea holds: what its text is read with. Until the textarea
    /// gets a new view, an edit is still read with the one it shows.
    pub shown: StoredValue<tables::View>,
    /// Caret in the textarea after the last move.
    last_caret: StoredValue<usize>,
    /// The last key, `[` on a selection, made a link of it: a second `[` adds nothing.
    pub linked: StoredValue<bool>,
    /// Emacs mark (char index) and the caret ("point"); the region is what lies between.
    pub mark: RwSignal<Option<usize>>,
    pub point: RwSignal<usize>,
    /// Text is selected in the textarea.
    pub selecting: RwSignal<bool>,
    /// TODO keywords of the page (its `#+TODO:` lines, else the settings'); None when off.
    pub todo_keywords: Memo<Option<TodoKeywords>>,
    /// Page ranges of the words the spelling dictionary doesn't know (see `spell`).
    pub misspelled: RwSignal<Vec<(usize, usize)>>,
    /// The correction of the whole page going on (see `spell::check`).
    pub checking: RwSignal<Option<super::spell::Check>>,
    /// The page is a configuration file of the "preference" project (JSON).
    pub config: bool,
    /// Its format (org-mode, Markdown), from its extension.
    pub format: Option<orgamnesia_core::Format>,
    /// Its text in the last commit, when it is in it (git extension; see `changed`).
    pub committed: RwSignal<Option<String>>,
    /// Its path, where the links it holds are written from.
    pub path: StoredValue<String>,
}

fn mark_columns(ctx: AppCtx, config: bool) -> usize {
    if !config && ctx.pref(|p| p.mark_broken_links) { 2 } else { 0 }
}

/// Style giving what is above the page the left edge of its text (see `text_columns`):
/// nothing without line numbers, the CSS then has it.
pub fn text_edge(ctx: AppCtx, content: &str, config: bool) -> String {
    if !ctx.pref(|p| p.show_line_numbers) { return String::new(); }
    let columns = number_digits(content) + mark_columns(ctx, config) + 2;
    format!("--text-x: {:.1}px", 10.0 + columns as f64 * CHAR_WIDTH)
}

impl Pane {
    /// The text of the page `name` (this pane's page when empty), its TODO keywords
    /// and its format: from its tab when open, else read from the disk.
    pub async fn named_page_text(self, name: &str) -> Option<(String, Option<TodoKeywords>, orgamnesia_core::Format)> {
        let ctx = self.ctx;
        if name.is_empty() {
            return Some((self.content.get_untracked(), self.todo_keywords.get_untracked(), self.fmt()));
        }
        let file = ctx.find_page(name)?;
        let open = ctx.work.tabs.with_untracked(|tabs| tabs.iter().find(|t| t.path == file.path).map(|t| t.content));
        let text = match open {
            Some(content) => content.get_untracked(),
            None => crate::actions::read_page(&file.path).await.ok()?,
        };
        let format = orgamnesia_core::Format::of_page(&file.path);
        let keywords = ctx.pref_untracked(|p| p.page_todo(&text, format)).map(|d| TodoKeywords::for_page(&text, &d));
        Some((text, keywords, format))
    }

    pub fn new(ctx: AppCtx, tab: &Tab) -> Self {
        let content = tab.content;
        let format = orgamnesia_core::Format::of_page(&tab.path);
        Self {
            ctx,
            area: NodeRef::new(),
            content,
            dirty: tab.dirty,
            history: tab.history,
            find: RwSignal::new(None),
            focus_pos: RwSignal::new(tab.place.with_value(|p| p.0)),
            centered: StoredValue::new(None),
            folds: RwSignal::new(Vec::new()),
            shown: StoredValue::new(tables::View::default()),
            last_caret: StoredValue::new(0),
            linked: StoredValue::new(false),
            mark: RwSignal::new(None),
            point: RwSignal::new(0),
            selecting: RwSignal::new(false),
            todo_keywords: Memo::new(move |_| {
                content.with(|c| ctx.pref(|p| p.page_todo(c, format)).map(|d| TodoKeywords::for_page(c, &d)))
            }),
            misspelled: RwSignal::new(Vec::new()),
            checking: RwSignal::new(None),
            config: crate::preferences::config_file(&tab.path).is_some(),
            format: orgamnesia_core::Format::of_path(&tab.path),
            committed: RwSignal::new(None),
            path: StoredValue::new(tab.path.clone()),
        }
    }

    /// The format of the page (org-mode for a file of neither).
    pub fn fmt(self) -> orgamnesia_core::Format {
        self.format.unwrap_or_default()
    }

    /// Region to act on: mark..point when a mark is set (and enabled), else the native selection.
    pub fn region_of(self, el: &Textarea) -> (usize, usize) {
        if self.ctx.pref_untracked(|p| p.emacs_mark) && let Some(m) = self.mark.get_untracked() {
            let p = caret(el);
            return (m.min(p), m.max(p));
        }
        get_pos(el)
    }

    /// Columns kept beside the line numbers for the mark of a broken link.
    pub fn mark_columns(self) -> usize {
        mark_columns(self.ctx, self.config)
    }

    /// Columns of the line numbers: their digits, and the mark of a broken link.
    pub fn gutter(self, content: &str) -> usize {
        number_digits(content) + self.mark_columns()
    }

    /// Page position of the textarea position `pos`.
    pub fn page_pos(self, el: &Textarea, pos: usize) -> usize {
        let text = el.value();
        self.shown.with_value(|v| v.content_pos(&text, pos))
    }

    /// Textarea position of the page position `pos`.
    pub fn view_pos(self, pos: usize) -> usize {
        self.shown.with_value(|v| v.view_pos(pos))
    }

    /// Page text between two positions of the textarea.
    pub fn page_text(self, el: &Textarea, a: usize, b: usize) -> String {
        let text = el.value();
        let (a, b) = self.shown.with_value(|v| (v.content_pos(&text, a), v.content_pos(&text, b)));
        self.content.with_untracked(|c| c.chars().skip(a).take(b.saturating_sub(a)).collect())
    }

    /// Select the page range `start..end`, its table shown as text and its headline
    /// unfolded first. With `centered`, its line goes to the middle of the view; else
    /// the view only moves when it is out of sight.
    pub fn select_page_range(self, start: usize, end: usize, centered: bool) {
        self.focus_pos.set(Some(start));
        self.folds.update(|f| f.retain(|&(a, b)| !(a < start && start <= b)));
        after_tick(move || {
            let Some(el) = self.area.try_get_untracked().flatten() else { return };
            let Some((a, b)) = self.shown.try_with_value(|v| (v.view_pos(start), v.view_pos(end))) else { return };
            let _ = el.focus();
            set_selection(&el, a, b);
            let chars: Vec<char> = el.value().chars().collect();
            if centered {
                center(&el, &chars, a);
                self.centered.set_value(Some((start, end, el.scroll_top())));
            } else {
                reveal(&el, &chars, a);
            }
        });
    }

    /// Put the keyboard in the editor, the cursor staying where it is.
    pub fn focus(self) {
        after_tick(move || {
            if let Some(el) = self.area.try_get_untracked().flatten() { let _ = el.focus(); }
        });
    }

    /// The textarea was edited: the page follows.
    pub fn commit(self, el: &Textarea) {
        let text = el.value();
        let (page, pos, folded) = self.shown.with_value(|v| (
            v.to_content(&text),
            v.content_pos(&text, caret(el)),
            (!v.folds.is_empty()).then(|| v.fold_ranges(&text)),
        ));
        // The folds move with the text
        if let Some(f) = folded { self.folds.set(f); }
        self.record(&page);
        self.focus_pos.set(Some(pos));
        self.content.set(page);
        self.dirty.set(true);
    }

    /// The page changed without the textarea: it gets the new view.
    pub fn set_page(self, page: String, caret: usize) {
        self.record(&page);
        self.focus_pos.set(Some(caret));
        self.content.set(page);
        self.dirty.set(true);
    }

    /// The page is about to become `page`: a step of its undo history.
    fn record(self, page: &str) {
        let now = js_sys::Date::now();
        self.content.with_untracked(|old| self.history.update_value(|h| h.record(old, page, now)));
    }

    /// Undo (`redo` false) or redo the last step of the page; false when there is none.
    pub fn undo(self, redo: bool) -> bool {
        let current = self.content.get_untracked();
        let Some((page, caret)) = self.history.try_update_value(|h| if redo { h.redo(&current) } else { h.undo(&current) }).flatten() else {
            return false;
        };
        // Folds would no longer hold the same text
        self.folds.set(Vec::new());
        self.focus_pos.set(Some(caret));
        self.content.set(page);
        self.dirty.set(true);
        true
    }

    /// Whether text is selected, said when it changes.
    pub fn track_selection(self, el: &Textarea) {
        let selecting = el.selection_start().ok() != el.selection_end().ok();
        if self.selecting.try_get_untracked().is_some_and(|s| s != selecting) { self.selecting.set(selecting); }
    }

    /// The caret moved: the table it enters is shown as text, the one it leaves drawn.
    pub fn track_caret(self, el: &Textarea) {
        let text = el.value();
        // Also runs a tick after a key press, when the pane may be closed (C-x 1)
        let Some(run) = self.shown.try_with_value(|v| v.indent_run(&text, caret(el))) else { return };
        // The caret doesn't stay in the indentation of a line: it goes after it, or
        // to the end of the line above when it came back from the start of the text
        let (start, end) = get_pos(el);
        if start == end && let Some((a, b)) = run && start < b {
            let back = self.last_caret.get_value() == b && start + 1 == b && a > 0;
            set_cursor(el, if back { a - 1 } else { b });
        }
        // Nor right after the fold character ending a folded headline: it goes before
        // it, or to the next line when it came from before it
        let p = caret(el);
        let chars: Vec<char> = text.chars().collect();
        if start == end && p > 0 && chars.get(p - 1).is_some_and(|&c| tables::fold_index(c).is_some()) {
            if self.last_caret.get_value() == p - 1 && p < chars.len() {
                let next = p + 1;
                let after = self.shown.with_value(|v| v.indent_run(&text, next)).map_or(next, |(_, b)| b);
                set_cursor(el, after);
            } else {
                set_cursor(el, p - 1);
            }
        }
        self.track_selection(el);
        self.last_caret.set_value(caret(el));
        let pos = self.page_pos(el, caret(el));
        if self.focus_pos.get_untracked() != Some(pos) { self.focus_pos.set(Some(pos)); }
    }
}

/// The page seen where its tab was left (its caret is put back by `drawn_view`,
/// from `focus_pos`), then the place kept as the caret moves.
pub fn keep_place(pane: Pane, tab: &Tab) {
    let place = tab.place;
    let (left, scroll) = place.get_value();
    Effect::new(move |_| {
        if pane.area.get().is_none() || left.is_none() { return; }
        after_tick(move || {
            let Some(el) = pane.area.try_get_untracked().flatten() else { return };
            // Sent somewhere else meanwhile (a link, a search)
            if pane.focus_pos.try_get_untracked().flatten() != left { return; }
            el.set_scroll_top(scroll);
            // Folds are not kept: the caret may be further down
            reveal(&el, &el.value().chars().collect::<Vec<_>>(), caret(&el));
        });
    });
    Effect::new(move |_| if let Some(pos) = pane.focus_pos.get() { place.update_value(|p| p.0 = Some(pos)); });
}

/// Auto-save: re-runs on every content change while the tab is dirty.
/// A single write loop runs at a time, so writes never reach the disk out of order.
pub fn autosave(ctx: AppCtx, tab: Tab) {
    let saving = RwSignal::new(false);
    Effect::new(move |_| {
        tab.content.track();
        if !ctx.pref(|p| p.autosave) || !tab.dirty.get_untracked() || saving.get_untracked() {
            return;
        }
        saving.set(true);
        let tab = tab.clone();
        spawn_local(async move {
            crate::actions::write_tab(ctx, &tab).await;
            saving.try_set(false);
        });
    });
}

/// The view of the page the textarea shows: tables and images drawn, but the
/// table the caret is in (and all of them while finding), folds hidden. Kept in
/// the textarea, the caret where it was in the page.
pub fn drawn_view(pane: Pane, page_path: String, sizes: RwSignal<ImageSizes>) -> Memo<tables::View> {
    let ctx = pane.ctx;
    let area = pane.area;
    // Width of the textarea, which decides how high a drawn table is
    let width = RwSignal::new(0i32);
    let heights = StoredValue::new(std::collections::HashMap::<(String, i32, Option<usize>), usize>::new());
    // Images of the page whose size is being loaded
    let loading = StoredValue::new(std::collections::HashSet::<String>::new());
    Effect::new(move |_| if let Some(el) = area.get() {
        width.set(el.client_width());
        // Then whenever it changes: the window, a split, a column dragged
        let of = el.clone();
        let fit = Closure::<dyn FnMut()>::new(move || {
            let w = of.client_width();
            if width.try_get_untracked().is_some_and(|old| old != w) { width.set(w); }
        });
        if let Ok(observer) = web_sys::ResizeObserver::new(fit.into_js_value().unchecked_ref()) { observer.observe(&el); }
    });
    let view = Memo::new(move |_| {
        let w = width.get();
        let content = pane.content.get();
        // While searching, tables are shown as text (matches may be in them)
        let collapse = w > 0 && pane.find.get().is_none();
        let indent = ctx.pref(|p| p.indent_headings);
        let digits = ctx.pref(|p| p.show_line_numbers).then(|| pane.gutter(&content));
        let el = area.get_untracked();
        let columns = text_columns(w.max(0), digits);
        let show_images = ctx.pref(|p| p.show_images);
        let show_videos = ctx.pref(|p| p.show_video_thumbnails);
        let excalidraw = ctx.pref(|p| p.show_excalidraw);
        let video_files = ctx.pref(|p| p.video_files);
        let _format = crate::motion::FormatGuard::set(pane.fmt());
        let draw = crate::highlight::Draw::new(pane.fmt(), ctx.tags());
        tables::View::build(&content, pane.focus_pos.get(), columns, |raw| {
            let key = (raw.to_string(), w, digits);
            if let Some(n) = heights.with_value(|h| h.get(&key).copied()) { return n; }
            let n = el.as_ref().and_then(|el| table_lines(el, raw, w, digits, &draw)).unwrap_or_else(|| raw.split('\n').count());
            heights.update_value(|h| { h.insert(key, n); });
            n
        }, |image, attr, before| {
            let video = images::video(&image.target);
            if !(if video.is_some() { show_videos } else { show_images }) { return None; }
            if !excalidraw && images::is_excalidraw(&image.target) { return None; }
            if !video_files && images::is_video_file(&image.target) { return None; }
            let src = match &video {
                Some(v) => v.thumbnail(),
                None => image_src(&page_path, &image.target),
            };
            // Shown as text until its size is known, and when it can't be loaded
            let Some(natural) = sizes.with(|s| s.get(&src).copied()) else {
                if loading.with_value(|l| !l.contains(&src)) {
                    loading.update_value(|l| { l.insert(src.clone()); });
                    load_size(&src, sizes);
                }
                return None;
            };
            let max = (columns.saturating_sub(before) as f64 * CHAR_WIDTH).max(16.0);
            let (width, height) = images::display_size(natural?, attr, image, max);
            let lines = ((height + 4.0) / LINE_HEIGHT).ceil() as usize;
            Some((tables::Shown {
                src: image_url(&src), width, height,
                // A video file of the project is played as one from a site
                video: (video.is_some() || images::is_video_file(&image.target)).then(|| image.target.clone()),
                logseq_macro: image.logseq_macro,
            }, lines))
        }, collapse, indent, &pane.folds.get())
    });
    // Logseq's `{{video url}}`: said once for the page, while it holds one
    let warned = StoredValue::new(false);
    Effect::new(move |_| {
        let any = view.with(|v| v.tables.iter().any(|t| t.image.as_ref().is_some_and(|i| i.logseq_macro)));
        if any && !warned.get_value() { ctx.notify_t("video_macro_warning", ""); }
        warned.set_value(any);
    });
    Effect::new(move |_| {
        let v = view.get();
        let Some(el) = area.get() else { return };
        if el.value() != v.text {
            let scroll = el.scroll_top();
            el.set_value(&v.text);
            if let Some(p) = pane.focus_pos.get_untracked() { set_cursor(&el, v.view_pos(p)); }
            el.set_scroll_top(scroll);
            // An image loaded above the place just jumped to moves it: back in the
            // middle, unless the view or the caret went elsewhere meanwhile
            if let Some((start, end, at)) = pane.centered.get_value()
                && at == scroll && pane.focus_pos.get_untracked().is_some_and(|p| (start..=end).contains(&p))
            {
                center(&el, &v.text.chars().collect::<Vec<_>>(), v.view_pos(start));
                pane.centered.set_value(Some((start, end, el.scroll_top())));
            }
        }
        pane.shown.set_value(v);
    });
    view
}
