//! The characters as they are seen: an emoji (`❤️`, `👩‍💻`, `🇫🇷`) or an accented
//! letter may be several chars, drawn, crossed and deleted as one.

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use super::*;

/// The columns `s` takes on screen, as ratatui draws it (control characters are not drawn).
pub fn columns(s: &str) -> usize {
    s.graphemes(true).filter(|g| !g.contains(char::is_control)).map(|g| g.width()).sum()
}

impl Editor {
    /// The clusters of the line `start` begins: where each starts and ends, its columns.
    fn clusters(&self, start: usize) -> Vec<(usize, usize, usize)> {
        let line: String = self.text[start..line_end(&self.text, start)].iter().collect();
        let mut at = start;
        line.graphemes(true).map(|g| {
            let from = at;
            at += g.chars().count();
            (from, at, columns(g))
        }).collect()
    }

    /// The cluster `pos` is inside of (not at its edges), if so.
    pub(super) fn cluster_around(&self, pos: usize) -> Option<(usize, usize)> {
        self.clusters(line_start(&self.text, pos)).into_iter().map(|(a, b, _)| (a, b)).find(|&(a, b)| a < pos && pos < b)
    }

    /// The cursor, moved from `before` into a cluster, taken to its edge that way.
    pub(super) fn leave_cluster(&mut self, before: usize) {
        if let Some((a, b)) = self.cluster_around(self.cursor) { self.cursor = if self.cursor > before { b } else { a }; }
    }

    /// The position at the column `col` of the line `start` begins (past its end: its end).
    pub(super) fn at_column(&self, start: usize, col: usize) -> usize {
        let mut x = 0;
        self.clusters(start).into_iter().find(|&(_, _, w)| {
            // On a wide character: before it
            let hit = col < x + w.max(1);
            x += w;
            hit
        }).map_or(line_end(&self.text, start), |(a, _, _)| a)
    }
}
