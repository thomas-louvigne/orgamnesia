//! The shell under the page (terminal extension), as the window's terminal: the
//! user's shell in a pseudo-terminal (`backend/src/terminal.rs`), what it writes
//! read by vt100 and drawn in a panel under the page. The `terminal` action shows
//! it with the keys (all of them the shell's, but that one), then hides it; the
//! shell keeps running while hidden, and is started again after an `exit`.

use std::num::NonZeroU16;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::Block;

use super::*;
use crate::terminal::Terminal;

pub(super) struct Shell {
    term: Terminal,
    screen: Arc<Mutex<vt100::Parser>>,
    /// Set by the shell's thread: something new to draw; the shell gone.
    news: Arc<AtomicBool>,
    gone: Arc<AtomicBool>,
    pub(super) shown: bool,
    /// Where the panel is drawn (for the mouse).
    pub(super) area: Rect,
    /// Its height once its top border was dragged; being dragged.
    rows: Option<u16>,
    dragged: bool,
}

fn nonzero(n: u16) -> NonZeroU16 {
    NonZeroU16::new(n).unwrap_or(NonZeroU16::MIN)
}

impl Shell {
    /// `shell` (empty: the user's) started in `dir`, `cols` × `rows`.
    pub(super) fn start(shell: &str, dir: &Path, cols: u16, rows: u16) -> std::io::Result<Self> {
        let screen = Arc::new(Mutex::new(vt100::Parser::new(nonzero(rows), nonzero(cols), 1000)));
        let (news, gone) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicBool::new(false)));
        let (s, n, g) = (screen.clone(), news.clone(), gone.clone());
        let term = Terminal::start(shell, dir, cols, rows,
            move |bytes| { if let Ok(mut p) = s.lock() { p.process(bytes); } n.store(true, Ordering::Relaxed); },
            move || g.store(true, Ordering::Relaxed))?;
        Ok(Self { term, screen, news, gone, shown: true, area: Rect::default(), rows: None, dragged: false })
    }

    /// What the screen of the shell shows, as text.
    #[cfg(all(test, unix))]
    pub(super) fn contents(&self) -> String {
        self.screen.lock().map(|p| p.screen().contents()).unwrap_or_default()
    }
}

impl App {
    /// The terminal's action: the shell shown with the keys, else hidden; first
    /// started, when the extension is on.
    pub(super) fn toggle_shell(&mut self) {
        if !self.prefs.terminal {
            self.status = "the terminal extension is off (Settings › Extensions)".into();
            return;
        }
        match &mut self.shell {
            Some(s) if s.shown && matches!(self.mode, Mode::Shell) => { s.shown = false; self.mode = Mode::Normal; }
            Some(s) => { s.shown = true; self.mode = Mode::Shell; }
            None => {
                // Its size until the panel is drawn
                let (cols, rows) = (self.page_area.width.max(42) - 2, (self.page_area.height * 2 / 5).max(7) - 2);
                match Shell::start(&self.prefs.terminal_shell, &self.prefs.terminal_dir(Path::new(&self.project.path)), cols, rows) {
                    Ok(s) => { self.shell = Some(s); self.mode = Mode::Shell; }
                    Err(e) => self.status = format!("cannot start the shell: {e}"),
                }
            }
        }
    }

    /// Whether the shell wrote something to draw since last asked; once it is
    /// gone (`exit`), its panel closed.
    pub(super) fn shell_news(&mut self) -> bool {
        let Some(s) = &self.shell else { return false };
        if s.gone.load(Ordering::Relaxed) {
            self.shell = None;
            if matches!(self.mode, Mode::Shell) { self.mode = Mode::Normal; }
            return true;
        }
        s.news.swap(false, Ordering::Relaxed)
    }

    /// A key in the shell: its bytes written to it; the terminal's shortcut hides it.
    pub(super) fn shell_key(&mut self, key: KeyEvent) {
        if keys::bound(&self.kb, &key, "terminal") { return self.toggle_shell(); }
        let Some(s) = &mut self.shell else { self.mode = Mode::Normal; return };
        let app_cursor = s.screen.lock().is_ok_and(|p| p.screen().application_cursor());
        let _ = s.term.write(&key_bytes(&key, app_cursor));
    }

    /// Text pasted in the shell (marked as such when it asked for it).
    pub(super) fn shell_paste(&mut self, text: &str) {
        let Some(s) = &mut self.shell else { return };
        let text = text.replace('\n', "\r");
        let text = if s.screen.lock().is_ok_and(|p| p.screen().bracketed_paste()) { format!("\x1b[200~{text}\x1b[201~") } else { text };
        let _ = s.term.write(text.as_bytes());
    }

    /// `area` cut for the shell's panel under it, when shown: (the rest, the panel).
    pub(super) fn shell_split(&self, area: Rect) -> (Rect, Rect) {
        let Some(s) = self.shell.as_ref().filter(|s| s.shown) else { return (area, Rect::default()) };
        // The page keeps 5 lines
        let sizes = match s.rows {
            Some(rows) => [Constraint::Fill(1), Constraint::Length(rows.min(area.height.saturating_sub(5)).max(3))],
            None => [Constraint::Fill(3), Constraint::Fill(2)],
        };
        let [rest, panel] = Layout::vertical(sizes).areas(area);
        (rest, panel)
    }

    /// The mouse pressed on the top border of the panel: whether it drags it from now.
    pub(super) fn grab_shell(&mut self, column: u16, row: u16) -> bool {
        let Some(s) = self.shell.as_mut().filter(|s| s.shown && s.area.y == row && s.area.contains(Position::new(column, row))) else { return false };
        s.dragged = true;
        self.mode = Mode::Shell;
        true
    }

    /// The top border dragged to `row`, if it is held.
    pub(super) fn drag_shell(&mut self, row: u16) {
        if let Some(s) = self.shell.as_mut().filter(|s| s.dragged) { s.rows = Some(s.area.bottom().saturating_sub(row)); }
    }

    pub(super) fn release_shell(&mut self) {
        if let Some(s) = &mut self.shell { s.dragged = false; }
    }

    /// The shell in its panel `area`, its size given to it when it changed.
    pub(super) fn draw_shell(&mut self, f: &mut ratatui::Frame, area: Rect) {
        let focused = matches!(self.mode, Mode::Shell);
        let Some(s) = self.shell.as_mut().filter(|s| s.shown) else { return };
        s.area = area;
        let style = if focused { Style::new().fg(Color::Cyan) } else { Style::new() };
        let block = Block::bordered().title(" Terminal ").border_style(style);
        let inner = block.inner(area);
        f.render_widget(block, area);
        super::side::draw_close(f, area);
        let Ok(mut parser) = s.screen.lock() else { return };
        let (rows, cols) = parser.screen().size();
        if (rows.get(), cols.get()) != (inner.height.max(1), inner.width.max(1)) {
            parser.set_size(nonzero(inner.height), nonzero(inner.width));
            let _ = s.term.resize(inner.width, inner.height);
        }
        let screen = parser.screen();
        let buf = f.buffer_mut();
        for row in 0..inner.height {
            for col in 0..inner.width {
                let Some(cell) = screen.cell(row, col).filter(|c| !c.is_wide_continuation()) else { continue };
                let mut style = Style::new().fg(color(cell.fgcolor())).bg(color(cell.bgcolor()));
                for (on, m) in [(cell.bold(), Modifier::BOLD), (cell.dim(), Modifier::DIM), (cell.italic(), Modifier::ITALIC),
                                (cell.underline(), Modifier::UNDERLINED), (cell.inverse(), Modifier::REVERSED)] {
                    if on { style = style.add_modifier(m); }
                }
                let text = if cell.has_contents() { cell.contents() } else { " " };
                buf[(inner.x + col, inner.y + row)].set_symbol(text).set_style(style);
            }
        }
        if focused && !screen.hide_cursor() {
            let (row, col) = screen.cursor_position();
            f.set_cursor_position(Position::new(inner.x + col, inner.y + row));
        }
    }
}

fn color(c: vt100::Color) -> Color {
    match c {
        vt100::Color::Default => Color::Reset,
        vt100::Color::Idx(i) => Color::Indexed(i),
        vt100::Color::Rgb(r, g, b) => Color::Rgb(r, g, b),
    }
}

/// What a terminal sends for `key` (xterm's sequences); the arrows as the
/// shell asked (`app_cursor`: full-screen programs).
pub(super) fn key_bytes(key: &KeyEvent, app_cursor: bool) -> Vec<u8> {
    let (ctrl, alt, shift) = (key.modifiers.contains(KeyModifiers::CONTROL), key.modifiers.contains(KeyModifiers::ALT), key.modifiers.contains(KeyModifiers::SHIFT));
    // xterm's modifier parameter: 1 + Shift 1, Alt 2, Ctrl 4
    let m = 1 + shift as u8 + 2 * alt as u8 + 4 * ctrl as u8;
    let cursor = |c: char| match (m, app_cursor) {
        (1, true) => format!("\x1bO{c}"),
        (1, false) => format!("\x1b[{c}"),
        _ => format!("\x1b[1;{m}{c}"),
    }.into_bytes();
    let tilde = |n: u8| if m == 1 { format!("\x1b[{n}~") } else { format!("\x1b[{n};{m}~") }.into_bytes();
    let mut bytes = match key.code {
        KeyCode::Char(c) if ctrl && c.is_ascii_alphabetic() => vec![c.to_ascii_lowercase() as u8 & 0x1f],
        KeyCode::Char(' ' | '@' | '2') if ctrl => vec![0],
        KeyCode::Char(c @ ('[' | '\\' | ']' | '^' | '_')) if ctrl => vec![c as u8 & 0x1f],
        KeyCode::Char(c) => c.to_string().into_bytes(),
        KeyCode::Enter => vec![b'\r'],
        KeyCode::Backspace if ctrl => vec![0x08],
        KeyCode::Backspace => vec![0x7f],
        KeyCode::Tab => vec![b'\t'],
        KeyCode::BackTab => b"\x1b[Z".to_vec(),
        KeyCode::Esc => vec![0x1b],
        KeyCode::Up => cursor('A'),
        KeyCode::Down => cursor('B'),
        KeyCode::Right => cursor('C'),
        KeyCode::Left => cursor('D'),
        KeyCode::Home => cursor('H'),
        KeyCode::End => cursor('F'),
        KeyCode::Insert => tilde(2),
        KeyCode::Delete => tilde(3),
        KeyCode::PageUp => tilde(5),
        KeyCode::PageDown => tilde(6),
        KeyCode::F(n @ 1..=4) => format!("\x1bO{}", (b'P' + n - 1) as char).into_bytes(),
        KeyCode::F(n @ 5..=12) => tilde([15, 17, 18, 19, 20, 21, 23, 24][n as usize - 5]),
        _ => vec![],
    };
    // Alt as Meta: Esc before the key
    if alt && matches!(key.code, KeyCode::Char(_) | KeyCode::Backspace | KeyCode::Enter) { bytes.insert(0, 0x1b); }
    bytes
}
