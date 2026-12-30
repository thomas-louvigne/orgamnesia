//! The frames of the columns beside the page: which ones the terminal draws, a
//! click on them, the `×` closing each, and the right click adding one back. The
//! window's settings: what is closed or added here is there too.

use orgamnesia_core::Frame;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Style};

use super::{frames::{Popup, Target}, *};
use crate::config_files::File;

/// How the menu of the frames calls `frame`.
fn name(frame: Frame) -> &'static str {
    match frame {
        Frame::Project => "Project",
        Frame::Git => "Git",
        Frame::Pages => "Pages",
        Frame::Backlinks => "Backlinks",
        Frame::Mentions => "Unlinked mentions",
        Frame::Tags => "Tags",
        Frame::Todos => "To do",
        Frame::Broken => "Pages to create",
        Frame::Tips => "Did you know?",
        _ => frame.id(),
    }
}

/// The `×` at the end of the top border of a panel (see `on_close`).
pub(super) fn draw_close(f: &mut ratatui::Frame, area: Rect) {
    if area.width < 6 || area.height == 0 { return; }
    f.buffer_mut().set_string(area.right() - 3, area.y, " ×", Style::new().fg(Color::DarkGray));
}

/// Whether (`x`, `y`) is on the `×` of the panel `area`: a column of margin on each side.
fn on_close(area: Rect, x: u16, y: u16) -> bool {
    area.width >= 6 && y == area.y && x < area.right() && x + 3 >= area.right()
}

/// The frames of a column the terminal draws: the lists and the lines of the
/// window and its tips, not its buttons (brand, settings, quit, graph, org-bloom).
pub(super) fn tui_frames(frames: Vec<orgamnesia_core::Frame>) -> Vec<orgamnesia_core::Frame> {
    use orgamnesia_core::Frame;
    frames.into_iter().filter(|f| matches!(f, Frame::Project | Frame::Git | Frame::Pages | Frame::Backlinks | Frame::Mentions | Frame::Tags | Frame::Todos | Frame::Broken | Frame::Tips)).collect()
}

impl App {
    /// A click on a frame of a column (`wheel`: the wheel turned so many lines over it):
    /// the focus on it, the line clicked opened. False when (`column`, `row`) is in none.
    pub(super) fn click_frame(&mut self, column: u16, row: u16, wheel: Option<isize>) -> bool {
        use orgamnesia_core::Frame;
        let inside = |a: &Rect| column >= a.x && column < a.x + a.width && row >= a.y && row < a.y + a.height;
        let Some((frame, a)) = self.frame_areas.iter().find(|(_, a)| inside(a)).copied() else { return false };
        // The pages have their own clicks; the lines of the project and git nothing
        if frame == Frame::Pages { return false; }
        if frame == Frame::Tips { self.tip += 1; return true; }
        if !matches!(frame, Frame::Todos | Frame::Tags | Frame::Backlinks | Frame::Mentions | Frame::Broken) { return true; }
        self.focus_frame(frame);
        let (_, items) = self.frame_items(frame);
        let state = self.frame_state.entry(frame).or_default();
        if let Some(n) = wheel {
            let last = items.len().saturating_sub(1) as isize;
            state.select(Some((state.selected().unwrap_or(0) as isize + n).clamp(0, last) as usize));
            return true;
        }
        if row <= a.y || row + 1 >= a.y + a.height { return true; }
        let i = state.offset() + (row - a.y - 1) as usize;
        if let Some((_, target)) = items.get(i).cloned() && target != frames::Target::None {
            state.select(Some(i));
            self.open(target);
        }
        true
    }

    /// A click on the `×` of a frame, or of the shell's panel: closed. False elsewhere.
    pub(super) fn click_close(&mut self, x: u16, y: u16) -> bool {
        if !matches!(self.mode, Mode::Normal | Mode::Frame(_) | Mode::Shell) { return false; }
        if let Some(s) = self.shell.as_mut().filter(|s| s.shown && on_close(s.area, x, y)) {
            s.shown = false;
            self.mode = Mode::Normal;
            return true;
        }
        let Some((frame, _)) = self.frame_areas.iter().find(|(_, a)| on_close(*a, x, y)).copied() else { return false };
        self.close_frame(frame);
        true
    }

    /// A right click on a frame of a column: closing it, or adding below it one
    /// that is not shown. False elsewhere.
    pub(super) fn frame_menu(&mut self, x: u16, y: u16) -> bool {
        if !matches!(self.mode, Mode::Normal | Mode::Frame(_)) { return false; }
        let Some((here, _)) = self.frame_areas.iter().find(|(_, a)| a.contains(Position::new(x, y))).copied() else { return false };
        let mut items = vec![(" Close this frame".into(), Target::CloseFrame(here))];
        items.extend(tui_frames(self.prefs.frames_to_add()).into_iter().map(|f| (format!(" Add: {}", name(f)), Target::AddFrame(f, here))));
        if self.prefs.terminal && !self.shell.as_ref().is_some_and(|s| s.shown) { items.push((" Add: Terminal".into(), Target::Action("terminal"))); }
        self.mode = Mode::Popup(Popup::pick(name(here).into(), items));
        true
    }

    pub(super) fn close_frame(&mut self, frame: Frame) {
        self.mode = Mode::Normal;
        self.status = format!("{} closed: right click on another frame, or Settings › Frames, to add it back", name(frame));
        self.change_frames(|p| *p.frame_setting(frame) = false);
    }

    /// `frame` shown just below `after`, in its column.
    pub(super) fn add_frame(&mut self, frame: Frame, after: Frame) {
        self.mode = Mode::Normal;
        self.change_frames(|p| {
            let right = p.layout.find(after).is_some_and(|(right, _)| right);
            p.add_frame(frame, right, Some(after));
        });
    }

    /// The frames changed by `f`, here and in `settings.yaml`, read again first:
    /// the window may have changed it meanwhile.
    fn change_frames(&mut self, f: impl Fn(&mut Prefs)) {
        f(&mut self.prefs);
        let Some(dir) = self.config_dir.clone() else { return };
        let mut config = ConfigState::default();
        let mut settings = settings::load(&dir, &mut config);
        // A file the user has to correct is left as it is
        if config.problems().iter().any(|p| p.file == File::Settings) {
            self.status = "settings.yaml has a mistake: the frames are changed until you quit".into();
            return;
        }
        let mut prefs = settings.prefs();
        f(&mut prefs);
        let profile = settings.config.keybinding_profile.take();
        settings.config = prefs.to_settings(vec![]).config;
        settings.config.keybinding_profile = profile;
        if let Err(e) = config.write(&dir, &File::Settings, &settings::config_text(&settings)) { self.status = e.to_string(); }
    }
}
