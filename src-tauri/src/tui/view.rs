//! What the terminal interface draws: the columns of frames, the page (edited
//! or not, the screen split), the popups above it, the line at the bottom.

use orgamnesia_core::FileEntry;
use ratatui::layout::{Constraint, Layout, Margin, Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, List, ListItem, ListState, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState, Tabs, Wrap, Row, Table, TableState, calendar::Monthly};

use super::{editor::columns, *};

impl App {
    pub(super) fn draw(&mut self, f: &mut ratatui::Frame) {
        let [main, help] = Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(f.area());
        self.total = main.width;
        // The columns of frames as the window's layout puts them, the page between them
        // Zen mode: no column, only the page
        let (left_frames, right_frames) = if self.zen { (vec![], vec![]) } else { (tui_frames(self.prefs.column(false)), tui_frames(self.prefs.column(true))) };
        self.right_column = !right_frames.is_empty() && main.width >= 100;
        let right_width = if self.right_column { self.right_split.unwrap_or((main.width / 5).clamp(24, 40)).clamp(16, main.width / 3) } else { 0 };
        self.right_x = main.width - right_width;
        let left_width = if left_frames.is_empty() { 0 } else { self.split_width(main.width) };
        let [left_col, right, right_col] = Layout::horizontal([Constraint::Length(left_width), Constraint::Fill(1), Constraint::Length(right_width)]).areas(main);
        // The pages opened, as the window's tab bar, when there are several
        self.tab_bar = Rect::default();
        let right = if self.tabs.len() > 1 && !self.zen {
            let [bar, rest] = Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(right);
            let here = self.tab_here().and_then(|h| self.tabs.iter().position(|t| *t == h));
            // After the last tab, `+` makes a new page (see `click_tab`)
            let names = self.tabs.iter().map(|t| super::screens::tab_name(t)).chain(["+".to_string()]);
            f.render_widget(Tabs::new(names).select(here).highlight_style(Style::new().add_modifier(Modifier::REVERSED)), bar);
            self.tab_bar = bar;
            rest
        } else { right };
        // A popup or the quick open: on top of the page, the page pushed under it
        let lines = match &self.mode { Mode::Popup(p) => Some(p.lines.len().max(if p.calendar.is_some() { 8 } else { 1 }) as u16 + 2), Mode::Quick(_) | Mode::Commit(_) => Some(u16::MAX), _ => None };
        self.popup_area = Rect::default();
        // A special screen: the whole place of the page, as a page in its tab
        let screen = self.screen_shown().is_some();
        let right = match lines {
            Some(_) if screen => { self.popup_area = right; right }
            Some(n) => {
                let [top, rest] = Layout::vertical([Constraint::Length(n.min(right.height / 2)), Constraint::Fill(1)]).areas(right);
                self.popup_area = top;
                rest
            }
            None => right,
        };
        // The shell under the page, when shown
        let (right, shell_area) = self.shell_split(right);
        self.frame_areas.clear();
        self.list_area = Rect::default();
        for (frames, col) in [(&left_frames, left_col), (&right_frames, right_col)] {
            if col.width == 0 { continue; }
            let heights: Vec<Constraint> = frames.iter().map(|f| match f {
                _ if f.grows() => Constraint::Fill(1),
                orgamnesia_core::Frame::Tips => Constraint::Length(6),
                _ => Constraint::Length(3),
            }).collect();
            for (frame, area) in frames.iter().zip(Layout::vertical(heights).split(col).iter()) {
                self.frame_areas.push((*frame, *area));
                self.draw_frame(f, *frame, *area);
            }
        }

        let resolver = self.resolver();
        let mark_broken = self.prefs.mark_broken_links;
        let broken = |t: &str| mark_broken && links::is_page_target(t) && resolver.resolve(links::split(t).0).is_none();
        // The TODO states, when they are on or the page is a board
        let (todo, todo_on) = (self.prefs.board_todo(), self.prefs.todo_enabled);
        // The other window: on the same page, the text of the active one
        if let (Some(a), Some(o)) = (&self.editor, &mut self.other) && a.path == o.path { o.sync_from(a); }
        let (active, other) = match self.split_dir {
            Some(dir) if self.other.is_some() => {
                let halves = Layout::new(dir, [Constraint::Fill(1), Constraint::Fill(1)]).split(right);
                (halves[self.active_slot], halves[1 - self.active_slot])
            }
            _ => (right, Rect::default()),
        };
        self.page_area = active;
        self.other_area = other;
        self.height = active.height.saturating_sub(2);
        self.width = active.width.saturating_sub(2);
        let tags = self.prefs.tags();
        let (hide_stars, text_first, live) = (self.prefs.hide_leading_stars, self.prefs.link_text_first, self.prefs.live_preview);
        // Live preview: the markup shown on the line of the cursor only (`usize::MAX`: on none)
        let draw_of = |path: &str, cursor_line: usize, board: bool| Draw {
            format: orgamnesia_core::Format::of_page(path), tags, todo: (todo_on || board).then_some(&todo), broken: &broken, hide_stars,
            live: live.then_some(cursor_line), text_first,
        };
        let [changed, changed_other] = self.changed_lines();
        if let Some(o) = &mut self.other {
            let d = draw_of(&o.path, o.line_col().0, o.switch_label().is_some());
            draw_editor(f, o, other, &d, &changed_other, false);
        }
        let path = self.current_path();
        match (&mut self.editor, path) {
            (Some(e), Some(_)) => {
                let d = draw_of(&e.path, e.line_col().0, e.switch_label().is_some());
                draw_editor(f, e, active, &d, &changed, !screen);
            }
            (None, Some(path)) => {
                let text = self.project.read(&path).unwrap_or_else(|e| e.to_string());
                let board = orgamnesia_core::kanban::mark(&text, orgamnesia_core::Format::of_page(&path));
                let d = draw_of(&path, usize::MAX, board);
                let chosen = self.link.and_then(|i| highlight::links(&text, &d).into_iter().nth(i));
                let name = title_of(&path, &text);
                let mut lines = highlight::render(&text, &d, chosen.as_ref(), &Default::default());
                let slots = self.images.place(&self.project.path, &path, &text, &mut lines, active.width.saturating_sub(2));
                let page = Paragraph::new(lines).wrap(Wrap { trim: false });
                let total = page.line_count(active.width.saturating_sub(2));
                f.render_widget(page.scroll((self.scroll, 0)).block(Block::bordered().title(format!(" {name} "))), active);
                scrollbar(f, active, total, self.scroll as usize);
                // The images whose top is in view, cut at the bottom of the page
                let rows = active.height.saturating_sub(2) as usize;
                for slot in slots.iter().filter(|s| s.row >= self.scroll as usize && s.row < self.scroll as usize + rows) {
                    let y = (slot.row - self.scroll as usize) as u16;
                    let area = Rect { x: active.x + 1, y: active.y + 1 + y, width: slot.size.width, height: slot.size.height.min(rows as u16 - y) };
                    if let Some(p) = self.images.protocol(slot) { f.render_widget(ratatui_image::Image::new(p).allow_clipping(true), area); }
                }
            }
            _ => f.render_widget(Block::bordered(), active),
        }
        // After the page: the cursor the shell's when it has the keys
        self.draw_shell(f, shell_area);
        if let (Some(s), Some(e)) = (self.suggest(), &self.editor) {
            let a = self.page_area;
            let (x, y) = ((e.screen_col() + e.gutter()).saturating_sub(e.left) as u16, e.row().saturating_sub(e.top) as u16);
            let width = s.items.iter().map(|i| columns(i)).max().unwrap_or(0) as u16 + 4;
            let height = s.items.len() as u16 + 2;
            // Under the cursor, else above it; within the screen
            let below = a.y + 2 + y;
            let top = if below + height <= main.y + main.height { below } else { (a.y + 1 + y).saturating_sub(height) };
            let left = (a.x + 1 + x).min((main.x + main.width).saturating_sub(width));
            let area = Rect { x: left, y: top, width: width.min(main.width), height: height.min(main.height) };
            f.render_widget(Clear, area);
            let mut state = ListState::default().with_selected(Some(s.selected));
            f.render_stateful_widget(List::new(s.items.clone()).block(Block::bordered().border_style(Style::new().fg(ratatui::style::Color::Cyan)))
                .highlight_style(Style::new().add_modifier(Modifier::REVERSED)), area, &mut state);
        }
        // Nothing of the page under a special screen
        if screen { f.render_widget(Clear, self.popup_area); }
        if let Mode::Commit(form) = &mut self.mode { return form.draw(f, self.popup_area); }
        if let Mode::Popup(p) = &mut self.mode {
            let right = self.popup_area;
            let list = !p.targets.is_empty();
            // The line chosen kept in view
            let rows = right.height.saturating_sub(2) as usize;
            if list && rows > 0 && (p.selected < p.scroll as usize || p.selected >= p.scroll as usize + rows) {
                p.scroll = p.selected.saturating_sub(rows / 2) as u16;
            }
            let text: Vec<Line> = if p.diff && p.side { side_lines(&p.lines, right.width.saturating_sub(3) as usize / 2) } else { p.lines.iter().enumerate().map(|(i, l)| {
                let s = if list && i == p.selected { Style::new().add_modifier(Modifier::REVERSED) } else { Style::new() };
                // A diff: added lines green, removed ones red, the places of the changes cyan
                let s = match l.as_bytes().first() {
                    _ if !p.diff || l.starts_with("+++") || l.starts_with("---") => s,
                    Some(b'+') => s.fg(Color::Green),
                    Some(b'-') => s.fg(Color::Red),
                    Some(b'@') => s.fg(Color::Cyan),
                    _ => s,
                };
                Line::from(l.as_str()).style(s)
            }).collect() };
            if p.table {
                let block = Block::bordered().title(format!(" {} — {} ", p.title, p.keys.unwrap_or("↑↓ Enter, Esc closes")));
                let mut inner = block.inner(right);
                f.render_widget(block, right);
                if let Some((day, store)) = &p.calendar {
                    let [cal, rest] = Layout::horizontal([Constraint::Length(23), Constraint::Fill(1)]).areas(inner);
                    f.render_widget(Monthly::new(*day, store).show_month_header(Style::new().add_modifier(Modifier::BOLD))
                        .show_weekdays_header(Style::new().fg(Color::DarkGray)), cal);
                    inner = rest;
                }
                table(f, p, inner, list);
                scrollbar(f, right, p.lines.len(), p.scroll as usize);
                return;
            }
            let keys = p.keys.unwrap_or(if list { "↑↓ Enter, Esc closes" } else if p.diff { "↑↓, s: side by side (beta), any other key closes" } else { "↑↓, any other key closes" });
            let empty = if p.lines.is_empty() { vec![Line::from("(nothing)")] } else { text };
            let total = empty.len();
            f.render_widget(Paragraph::new(empty).scroll((p.scroll, 0))
                .block(Block::bordered().title(format!(" {} — {keys} ", p.title))), right);
            scrollbar(f, right, total, p.scroll as usize);
        }
        if let Mode::Quick(q) = &self.mode {
            let items = self.quick_list(&q.query.clone());
            let Mode::Quick(q) = &mut self.mode else { return };
            q.selected = q.selected.min(items.len().saturating_sub(1));
            let area = self.popup_area;
            let [input, rest] = Layout::vertical([Constraint::Length(3), Constraint::Fill(1)]).areas(area);
            f.render_widget(Paragraph::new(q.query.as_str()).block(Block::bordered().title(" Page or command (> commands only) ")), input);
            f.set_cursor_position(Position::new(input.x + 1 + columns(&q.query) as u16, input.y + 1));
            // The commands in the accent colour, apart from the pages
            let lines: Vec<ListItem> = items.iter().map(|i| match i {
                quick::QuickItem::Page { name, open: true, .. } => ListItem::new(format!("● {name}")),
                quick::QuickItem::Page { name, .. } => ListItem::new(format!("  {name}")),
                quick::QuickItem::Create(name) => ListItem::new(format!("+ create “{name}”")).style(Style::new().fg(Color::Green)),
                quick::QuickItem::Command { id, keys } => ListItem::new(format!("› {:<28} {keys}", id.replace('_', " "))).style(Style::new().fg(Color::Cyan)),
                quick::QuickItem::Template { name, edit: false, .. } => ListItem::new(format!("▤ template: {name}")).style(Style::new().fg(Color::Cyan)),
                quick::QuickItem::Template { name, path, .. } => ListItem::new(format!("✎ edit template: {name} ({})", orgamnesia_core::Format::of_page(path).ext())).style(Style::new().fg(Color::Cyan)),
                quick::QuickItem::NewTemplate => ListItem::new("› new template").style(Style::new().fg(Color::Cyan)),
                quick::QuickItem::SuggestedTemplates => ListItem::new("› add suggested templates").style(Style::new().fg(Color::Cyan)),
            }).collect();
            let mut state = ListState::default().with_selected(Some(q.selected));
            let total = lines.len();
            f.render_stateful_widget(List::new(lines).block(Block::bordered().title(" ↑↓ Enter · Esc "))
                .highlight_style(Style::new().add_modifier(Modifier::REVERSED)), rest, &mut state);
            scrollbar(f, rest, total, state.offset());
            return;
        }
        if let Mode::Prompt(p) = &self.mode {
            let mut input = p.input();
            if matches!(p.then, commands::Then::Passphrase(_)) { input = "•".repeat(input.chars().count()); }
            let line = format!("{}{input}", p.label);
            let hint = match (p.choices.is_empty(), p.completes()) {
                (false, _) => format!("   [{}]", p.choices.join(" | ")),
                (true, Some(_)) => "   (Tab: complete)".to_string(),
                _ => String::new(),
            };
            f.render_widget(Line::from(hint).style(Style::new().fg(ratatui::style::Color::DarkGray)),
                Rect { x: help.x + columns(&line) as u16, width: help.width.saturating_sub(columns(&line) as u16), ..help });
            f.set_cursor_position(Position::new(help.x + (columns(&p.label) + if matches!(p.then, commands::Then::Passphrase(_)) { p.field.cursor } else { p.field.screen_col() }) as u16, help.y));
            // The region of the value reversed
            let (a, b) = p.field.region().unwrap_or((0, 0));
            let part = |from: usize, to: usize| input.chars().skip(from).take(to - from).collect::<String>();
            let n = input.chars().count();
            let mut spans = answers(&p.label);
            spans.extend([Span::raw(part(0, a)),
                Span::styled(part(a, b), Style::new().add_modifier(Modifier::REVERSED)), Span::raw(part(b, n))]);
            f.render_widget(Line::from(spans).style(Style::new().add_modifier(Modifier::BOLD)), help);
            return;
        }
        if let Some(line) = self.spell_line() {
            f.render_widget(Line::from(line).style(Style::new().add_modifier(Modifier::BOLD)), help);
            return;
        }
        if let Mode::Replace(from, to) = &self.mode {
            let line = format!("Replace “{from}” with “{to}”? (y/Space: yes, n: no, !: all, other key: stop)");
            f.render_widget(Line::from(answers(&line)).style(Style::new().add_modifier(Modifier::BOLD)), help);
            return;
        }

        // A search going on: what is searched, in place of the help
        if let Some(s) = self.editor.as_ref().and_then(|e| e.search.as_ref()) {
            let failing = !s.query.is_empty() && s.current.is_none();
            let quit = self.kb.editor.get("keyboard_quit").and_then(|b| b.iter().find(|b| !b.is_empty()))
                .map(|b| format!(", {}: cancel", keys::display(b))).unwrap_or_default();
            // What is searched in the colour of its matches in the page, red without any
            let query = if failing { Style::new().fg(Color::Red) } else { highlight::MATCH };
            let line = vec![
                Span::raw(if s.wrapped { "Wrapped Search: " } else { "Search: " }),
                Span::styled(s.query.as_str(), query),
                Span::raw(format!("{}   (Enter/Esc: stop{quit})", if failing { "  [not found]" } else { "" })),
            ];
            f.render_widget(Line::from(line).style(Style::new().add_modifier(Modifier::BOLD)), help);
            return;
        }
        // Zen mode: only the way out (and a message, when there is one)
        if self.zen {
            let keys = self.shortcut("zen_mode").unwrap_or_else(|| "> zen mode".into());
            let hint = format!("{keys}: leave zen mode");
            let line = if self.status.is_empty() { hint } else { format!("{}  │  {hint}", self.status) };
            f.render_widget(Line::from(line).style(Style::new().add_modifier(Modifier::DIM)), help);
            return;
        }
        let help_line = &self.help[self.editor.is_some() as usize];
        let line = if self.status.is_empty() { help_line.clone() } else { format!("{}  │  {help_line}", self.status) };
        // The git state at the right end: branch, files to commit, commits to push and to pull
        let git = self.git.as_ref().map(git_line).unwrap_or_default();
        let [help, right] = Layout::horizontal([Constraint::Fill(1), Constraint::Length(git.chars().count() as u16)]).areas(help);
        f.render_widget(Line::from(format!("Orgamnesia TUI  {line}")).style(Style::new().add_modifier(Modifier::DIM)), help);
        let warn = self.git.as_ref().is_some_and(|g| g.conflicts > 0 || g.merging);
        f.render_widget(Line::from(git).style(if warn { Style::new().fg(ratatui::style::Color::Red) } else { Style::new().fg(ratatui::style::Color::Cyan) }), right);
    }
    /// The frame `frame` of a column drawn in `area`.
    pub(super) fn draw_frame(&mut self, f: &mut ratatui::Frame, frame: orgamnesia_core::Frame, area: Rect) {
        use orgamnesia_core::Frame;
        let focused = self.frame_focus() == Some(frame);
        let cyan = Style::new().fg(ratatui::style::Color::Cyan);
        match frame {
            Frame::Pages => {
                let count = |p: &FileEntry| self.hits.as_ref().and_then(|(_, h)| h.iter().find(|(path, _)| *path == p.path)).map(|(_, n)| format!(" ({n})"));
                let names: Vec<String> = self.rows().into_iter().map(|r| match r {
                    orgamnesia_core::tree::Row::Folder { name, depth, open, pages, .. } =>
                        format!("{}{} {name}/ ({pages})", "  ".repeat(depth), if open { "▾" } else { "▸" }),
                    orgamnesia_core::tree::Row::Page { file, name, depth } =>
                        format!("{}  {}{}", "  ".repeat(depth), orgamnesia_core::pages::listed_name(&name, &file.path, self.prefs.show_extensions), count(&file).unwrap_or_default()),
                }).collect();
                let total = names.len();
                let title = match (&self.hits, self.filter.is_empty()) {
                    (Some((q, _)), _) => format!(" “{q}” "),
                    // The way out of the file edited alone (the window's button)
                    (None, true) if self.project.single_file().is_some() => " Page alone — >create_project makes a project ".to_string(),
                    (None, true) => " Pages ".to_string(),
                    (None, false) => format!(" /{} ", self.filter),
                };
                // The list has the keys when no page is edited (nor a frame chosen)
                let keys = self.editor.is_none() && self.frame_focus().is_none();
                let list = List::new(names).block(Block::bordered().title(frame_title(frame, title)).border_style(if keys { cyan } else { Style::new() }))
                    .highlight_style(Style::new().add_modifier(Modifier::REVERSED));
                self.list_area = area;
                f.render_stateful_widget(list, area, &mut self.list);
                scrollbar(f, area, total, self.list.offset());
            }
            Frame::Project => {
                let name = crate::project::files::page_name(&self.project.path);
                f.render_widget(Paragraph::new(format!(" {name}")).block(Block::bordered().title(frame_title(frame, " Project ".into()))), area);
            }
            // One tip, wrapped; a click shows the next one
            Frame::Tips => {
                let tips = orgamnesia_core::tips::available(&self.prefs, true, "en", |id| self.shortcut(id));
                let text = if tips.is_empty() { String::new() } else { tips[self.tip % tips.len()].clone() };
                f.render_widget(Paragraph::new(text).wrap(Wrap { trim: true }).block(Block::bordered().title(frame_title(frame, " Did you know? ".into()))), area);
            }
            Frame::Git => {
                let line = self.git.as_ref().map(git_line).unwrap_or_else(|| " not under git".into());
                f.render_widget(Paragraph::new(line).block(Block::bordered().title(frame_title(frame, " Git ".into()))), area);
            }
            _ => {
                let (title, items) = self.frame_items(frame);
                let lines: Vec<Line> = items.iter().map(|(l, t)| {
                    let s = if *t == frames::Target::None { Style::new().add_modifier(Modifier::BOLD) } else { Style::new() };
                    Line::from(l.clone()).style(s)
                }).collect();
                let total = lines.len();
                let lines = if lines.is_empty() { vec![Line::from("(none)").style(Style::new().fg(ratatui::style::Color::DarkGray))] } else { lines };
                let list = List::new(lines)
                    .block(Block::bordered().title(frame_title(frame, format!(" {title} "))).border_style(if focused { cyan } else { Style::new() }))
                    .highlight_style(if focused { Style::new().add_modifier(Modifier::REVERSED) } else { Style::new() });
                let state = self.frame_state.entry(frame).or_default();
                f.render_stateful_widget(list, area, state);
                scrollbar(f, area, total, state.offset());
            }
        }
    }

    /// The border of a column under the mouse at `column`, to drag: either of its
    /// two lines, of the left column (`false`) or of the right one (`true`).
    pub(super) fn border_at(&self, column: u16) -> Option<bool> {
        let border = self.split_width(self.total);
        if column + 1 == border || column == border { return Some(false); }
        (self.right_column && (column == self.right_x || column + 1 == self.right_x)).then_some(true)
    }

    /// The mouse pointer as the resize arrow (`resize`) or the usual one, with
    /// OSC 22 (kitty, foot, WezTerm, xterm; other terminals ignore it). Sent on a change only.
    pub(super) fn set_pointer(&mut self, resize: bool) {
        if self.pointer.is_none_or(|p| p == resize) { return; }
        self.pointer = Some(resize);
        use std::io::Write;
        let mut out = std::io::stdout();
        let _ = write!(out, "\x1b]22;{}\x1b\\", if resize { "ew-resize" } else { "default" }).and_then(|_| out.flush());
    }
}

/// The git state as the bottom line shows it: ` ⎇ main ●3 ↑1 ↓2`.
pub(super) fn git_line(g: &orgamnesia_core::GitStatus) -> String {
    let mut out = format!(" ⎇ {}", g.branch.as_deref().unwrap_or("(detached)"));
    if g.changes > 0 { out.push_str(&format!(" ●{}", g.changes)); }
    if g.ahead > 0 { out.push_str(&format!(" ↑{}", g.ahead)); }
    if g.behind > 0 { out.push_str(&format!(" ↓{}", g.behind)); }
    if g.conflicts > 0 { out.push_str(&format!(" ✗{} conflicts", g.conflicts)); }
    if g.merging { out.push_str(if g.rebasing { " (rebasing)" } else { " (merging)" }); }
    if g.stashes > 0 { out.push_str(&format!(" ⧉{} set aside", g.stashes)); }
    out.push(' ');
    out
}

/// The title of a frame in its colour, bold: each frame known at a glance.
pub(super) fn frame_title(frame: orgamnesia_core::Frame, title: String) -> Line<'static> {
    use orgamnesia_core::Frame;
    use ratatui::style::Color;
    let color = match frame {
        Frame::Pages => Color::Cyan,
        Frame::Project => Color::Magenta,
        Frame::Git => Color::Green,
        Frame::Backlinks => Color::Blue,
        Frame::Mentions => Color::LightBlue,
        Frame::Tags => Color::Indexed(141),
        Frame::Todos => Color::Red,
        Frame::Broken => Color::Yellow,
        _ => Color::Reset,
    };
    Line::from(title).style(Style::new().fg(color).add_modifier(Modifier::BOLD))
}

/// The frames of a column the terminal draws: the lists and the lines of the
/// window and its tips, not its buttons (brand, settings, quit, graph, org-bloom).
pub(super) fn tui_frames(frames: Vec<orgamnesia_core::Frame>) -> Vec<orgamnesia_core::Frame> {
    use orgamnesia_core::Frame;
    frames.into_iter().filter(|f| matches!(f, Frame::Project | Frame::Git | Frame::Pages | Frame::Backlinks | Frame::Mentions | Frame::Tags | Frame::Todos | Frame::Broken | Frame::Tips)).collect()
}

/// What the title of a window shows of the page `path`: the title written in
/// it (`#+TITLE:`, Markdown's `title:`), as the window's title bar, else its name.
pub(super) fn title_of(path: &str, text: &str) -> String {
    orgamnesia_core::Format::of_page(path).title(text).unwrap_or_else(|| crate::project::files::page_name(path))
}

/// The editor `e` in `area`, with the cursor when it is the active window. A
/// file of the settings is drawn as YAML. The numbers of the lines `changed` are marked.
pub(super) fn draw_editor(f: &mut ratatui::Frame, e: &mut Editor, area: Rect, d: &Draw, changed: &[usize], active: bool) {
    if e.board.is_some() { return super::kanban::draw(f, e, area, d.todo, d.tags, active); }
    let gutter = e.gutter();
    let (height, width) = (area.height.saturating_sub(2) as usize, (area.width.saturating_sub(2) as usize).saturating_sub(gutter));
    e.follow_cursor(height, width);
    let found = highlight::Found { all: e.matches(), current: e.search.as_ref().and_then(|s| s.current), region: e.region() };
    let text = e.text();
    let lines = if e.page { highlight::render(&text, d, None, &found) } else { highlight::render_yaml(&text, &found) };
    // The lines hidden by folds left out, the folded headlines ending with …
    let dim = Style::new().fg(ratatui::style::Color::DarkGray);
    let shown = e.lines_shown();
    // A line changed under a fold marks its headline
    let marked: std::collections::HashSet<usize> = changed.iter().filter_map(|&n| (0..=n).rev().find(|&l| shown.get(l).is_some_and(|s| !s.0))).collect();
    let lines: Vec<Line> = lines.into_iter().zip(shown).enumerate()
        .filter(|(_, (_, (hidden, _)))| !hidden)
        .map(|(n, (mut l, (_, folded)))| {
            if folded { l.spans.push(Span::styled(" …", dim)); }
            if gutter > 0 {
                l.spans.insert(0, Span::styled(format!("{:>w$}", n + 1, w = gutter - 1), dim));
                l.spans.insert(1, if marked.contains(&n) { Span::styled("▎", Style::new().fg(Color::Green)) } else { " ".into() });
            }
            l
        })
        .collect();
    let total = lines.len();
    if active {
        let (x, y) = (e.screen_col() - e.left + gutter, e.row() - e.top);
        f.set_cursor_position(Position::new(area.x + 1 + x as u16, area.y + 1 + y as u16));
    }
    let name = if e.page { title_of(&e.path, &text) } else { crate::project::files::page_name(&e.path) };
    let title = format!(" {name}{} ", if e.dirty { " ●" } else { "" });
    let border = if active { Style::new() } else { Style::new().fg(ratatui::style::Color::DarkGray) };
    f.render_widget(Paragraph::new(lines).scroll((e.top as u16, e.left as u16)).block(Block::bordered().title(title).title(Line::from(e.switch_label().unwrap_or_default()).right_aligned()).border_style(border)), area);
    scrollbar(f, area, total, e.top);
}

/// A scrollbar on the right border of the bordered `area` showing `total` lines
/// from the line `top`; nothing when they all fit.
/// A question in pieces, the answers `y` and `n` of its last brackets
/// (`(y/n)`, `(y/Space: yes, n: no…)`) in green and red.
pub(super) fn answers(question: &str) -> Vec<Span<'static>> {
    let chars: Vec<char> = question.chars().collect();
    let from = chars.iter().rposition(|&c| c == '(').unwrap_or(chars.len());
    let alone = |i: usize| (i == 0 || !chars[i - 1].is_alphanumeric()) && chars.get(i + 1).is_none_or(|c| !c.is_alphanumeric());
    let mut spans = vec![];
    let mut start = 0;
    for i in from..chars.len() {
        let colour = match chars[i] { 'y' if alone(i) => Color::Green, 'n' if alone(i) => Color::Red, _ => continue };
        spans.push(Span::raw(chars[start..i].iter().collect::<String>()));
        spans.push(Span::styled(chars[i].to_string(), Style::new().fg(colour)));
        start = i + 1;
    }
    spans.push(Span::raw(chars[start..].iter().collect::<String>()));
    spans
}

/// The lines of the popup `p` as a table: cells cut at the tabs, each column
/// as wide as its widest cell, the last one the rest.
fn table(f: &mut ratatui::Frame, p: &frames::Popup, area: Rect, list: bool) {
    let rows: Vec<Vec<&str>> = p.lines.iter().map(|l| l.split('\t').collect()).collect();
    let n = rows.iter().map(Vec::len).max().unwrap_or(1);
    let widths: Vec<Constraint> = (0..n).map(|c| if c + 1 == n { Constraint::Fill(1) } else {
        Constraint::Length(rows.iter().filter_map(|r| r.get(c)).map(|s| columns(s)).max().unwrap_or(0) as u16)
    }).collect();
    let mut state = TableState::default().with_offset(p.scroll as usize).with_selected(list.then_some(p.selected));
    let rows = rows.into_iter().enumerate().map(|(i, r)| Row::new(r).style(p.styles.get(i).copied().unwrap_or_default()));
    f.render_stateful_widget(Table::new(rows, widths)
        .row_highlight_style(Style::new().add_modifier(Modifier::REVERSED)), area, &mut state);
}

fn scrollbar(f: &mut ratatui::Frame, area: Rect, total: usize, top: usize) {
    let rows = area.height.saturating_sub(2) as usize;
    if total <= rows { return; }
    let mut state = ScrollbarState::new(total - rows + 1).position(top).viewport_content_length(rows);
    let bar = Scrollbar::new(ScrollbarOrientation::VerticalRight).begin_symbol(None).end_symbol(None).track_symbol(Some("│"));
    f.render_stateful_widget(bar, area.inner(Margin { vertical: 1, horizontal: 0 }), &mut state);
}

/// A diff side by side, each side `width` columns: the old text on the left, the new on the right.
fn side_lines(lines: &[String], width: usize) -> Vec<Line<'static>> {
    use orgamnesia_core::diff::{side_by_side, RowKind};
    let cut = |s: Option<String>| {
        let mut s = s.unwrap_or_default();
        while columns(&s) > width { s.pop(); }
        let blank = " ".repeat(width - columns(&s));
        s + &blank
    };
    side_by_side(&lines.join("\n")).into_iter().map(|r| {
        let (left, right) = match r.kind {
            RowKind::Hunk => return Line::from(r.left.unwrap_or_default()).style(Style::new().fg(Color::Cyan)),
            RowKind::Same => (Style::new(), Style::new()),
            RowKind::Changed => (Style::new().fg(Color::Red), Style::new().fg(Color::Green)),
            RowKind::Removed => (Style::new().fg(Color::Red), Style::new()),
            RowKind::Added => (Style::new(), Style::new().fg(Color::Green)),
        };
        Line::from(vec![Span::styled(cut(r.left), left), Span::raw(" │ "), Span::styled(cut(r.right), right)])
    }).collect()
}
