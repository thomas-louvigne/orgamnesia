//! The frames of the columns in the settings: which are shown, and in what order.

use super::*;

impl Prefs {
    /// Whether `frame` is shown: its own setting, and the feature it belongs to.
    pub fn frame_shown(&self, frame: Frame) -> bool {
        self.frame_on(frame) && self.frame_available(frame)
    }

    /// Whether the feature `frame` belongs to is on.
    fn frame_available(&self, frame: Frame) -> bool {
        match frame {
            Frame::Git => self.git_ext,
            Frame::Todos => self.todo_enabled,
            Frame::OrgBloom => self.org_bloom,
            Frame::Graph => self.graph,
            _ => true,
        }
    }

    /// The frames closed that could be shown (not those of a feature turned off).
    pub fn frames_to_add(&self) -> Vec<Frame> {
        Frame::ALL.into_iter().filter(|f| !self.frame_on(*f) && self.frame_available(*f)).collect()
    }

    /// Show `frame` in a column (true: the right one), just below `after`, else at its end.
    pub fn add_frame(&mut self, frame: Frame, right: bool, after: Option<Frame>) {
        *self.frame_setting(frame) = true;
        self.layout.place(frame, right, after);
    }

    /// Follow what changed of the frames from `was` to `now`: settings being
    /// edited while a frame is closed or added beside them.
    pub fn follow_frames(&mut self, was: &Prefs, now: &Prefs) {
        for f in Frame::ALL {
            if was.frame_on(f) != now.frame_on(f) { *self.frame_setting(f) = now.frame_on(f); }
        }
        if was.layout != now.layout { self.layout = now.layout.clone(); }
    }

    /// The setting of `frame` alone (not the feature it belongs to).
    pub fn frame_on(&self, frame: Frame) -> bool {
        match frame {
            Frame::Brand => self.show_brand,
            Frame::Project => self.show_project,
            Frame::Git => self.show_git,
            Frame::Pages => self.show_pages,
            Frame::Settings => self.show_settings_button,
            Frame::Backlinks => self.show_backlinks,
            Frame::Mentions => self.show_mentions,
            Frame::Tags => self.show_tags,
            Frame::Todos => self.show_todos,
            Frame::Broken => self.show_broken_links,
            Frame::Tips => self.show_tips,
            Frame::Quit => self.show_quit_button,
            Frame::OrgBloom => self.show_org_bloom,
            Frame::Graph => self.show_graph,
        }
    }

    /// The setting of `frame`, to change it.
    pub fn frame_setting(&mut self, frame: Frame) -> &mut bool {
        match frame {
            Frame::Brand => &mut self.show_brand,
            Frame::Project => &mut self.show_project,
            Frame::Git => &mut self.show_git,
            Frame::Pages => &mut self.show_pages,
            Frame::Settings => &mut self.show_settings_button,
            Frame::Backlinks => &mut self.show_backlinks,
            Frame::Mentions => &mut self.show_mentions,
            Frame::Tags => &mut self.show_tags,
            Frame::Todos => &mut self.show_todos,
            Frame::Broken => &mut self.show_broken_links,
            Frame::Tips => &mut self.show_tips,
            Frame::Quit => &mut self.show_quit_button,
            Frame::OrgBloom => &mut self.show_org_bloom,
            Frame::Graph => &mut self.show_graph,
        }
    }

    /// The frames shown in a column (true: the right one), top to bottom.
    pub fn column(&self, right: bool) -> Vec<Frame> {
        self.layout.column(right).iter().copied().filter(|f| self.frame_shown(*f)).collect()
    }
}
