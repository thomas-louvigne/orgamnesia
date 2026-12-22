//! The conflict blocks git leaves in a page after a merge (`<<<<<<<`, `=======`,
//! `>>>>>>>`, and diff3's `|||||||` with the common base): finding them, and
//! resolving one by keeping a side, or both.

/// What a conflict block is replaced with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    /// The text of this branch (above `=======`).
    Ours,
    /// The text of the branch merged in (below `=======`).
    Theirs,
    /// Both, this branch's first.
    Both,
}

/// A conflict block, by char positions in the page: `start..end` the whole of it,
/// its markers included (and the newline ending it), `ours` and `theirs` the
/// text of each side (their lines with their newlines).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub start: usize,
    pub end: usize,
    pub ours: (usize, usize),
    pub theirs: (usize, usize),
}

/// A line git writes around a conflict (the highlighting shows it), the
/// indentation drawn under a headline (`motion::INDENT`) left aside.
pub fn is_marker(line: &str) -> bool {
    let line = line.trim_start_matches(crate::motion::INDENT);
    ["<<<<<<<", ">>>>>>>", "|||||||"].iter().any(|m| line.starts_with(m)) || line.trim_end() == "======="
}

/// The conflict blocks of a page, in order; a block left half-written is none.
pub fn blocks(chars: &[char]) -> Vec<Block> {
    let mut out = vec![];
    // The block being read: where it starts, its side "ours" (from, to), "theirs" from
    let (mut start, mut ours, mut ours_to, mut theirs) = (None::<usize>, 0, None::<usize>, None::<usize>);
    let mut a = 0;
    while a < chars.len() {
        let b = chars[a..].iter().position(|&c| c == '\n').map_or(chars.len(), |i| a + i);
        let next = (b + 1).min(chars.len());
        let line: String = chars[a..b].iter().collect();
        if line.starts_with("<<<<<<<") {
            (start, ours, ours_to, theirs) = (Some(a), next, None, None);
        } else if let Some(s) = start {
            if line.starts_with("|||||||") && ours_to.is_none() {
                ours_to = Some(a);
            } else if line.trim_end() == "=======" && theirs.is_none() {
                ours_to.get_or_insert(a);
                theirs = Some(next);
            } else if line.starts_with(">>>>>>>") && let (Some(to), Some(t)) = (ours_to, theirs) {
                out.push(Block { start: s, end: next, ours: (ours, to), theirs: (t, a) });
                start = None;
            }
        }
        a = b + 1;
    }
    out
}

/// How many conflict blocks the page holds.
pub fn count(text: &str) -> usize {
    blocks(&text.chars().collect::<Vec<_>>()).len()
}

/// The block at `pos` (else the next one, else the first) resolved: the range it
/// covers and its text in place. `None` when the page holds none.
pub fn resolve(chars: &[char], pos: usize, keep: Keep) -> Option<(usize, usize, String)> {
    let all = blocks(chars);
    let b = all.iter().find(|b| pos < b.end).or(all.first())?;
    let side = |(x, y): (usize, usize)| chars[x..y].iter().collect::<String>();
    let mut with = match keep {
        Keep::Ours => side(b.ours),
        Keep::Theirs => side(b.theirs),
        Keep::Both => side(b.ours) + &side(b.theirs),
    };
    // The last line of the page had no newline: neither has what replaces it
    if b.end == chars.len() && chars.last() != Some(&'\n') && with.ends_with('\n') { with.pop(); }
    Some((b.start, b.end, with))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "* Notes\n<<<<<<< HEAD\nmine\n=======\ntheirs\nmore\n>>>>>>> notes\nend\n";

    fn apply(text: &str, pos: usize, keep: Keep) -> Option<String> {
        let chars: Vec<char> = text.chars().collect();
        let (a, b, with) = resolve(&chars, pos, keep)?;
        Some(chars[..a].iter().collect::<String>() + &with + &chars[b..].iter().collect::<String>())
    }

    #[test]
    fn keeps_a_side_or_both() {
        assert_eq!(count(PAGE), 1);
        assert_eq!(apply(PAGE, 0, Keep::Ours).unwrap(), "* Notes\nmine\nend\n");
        assert_eq!(apply(PAGE, 0, Keep::Theirs).unwrap(), "* Notes\ntheirs\nmore\nend\n");
        assert_eq!(apply(PAGE, 0, Keep::Both).unwrap(), "* Notes\nmine\ntheirs\nmore\nend\n");
    }

    #[test]
    fn the_block_of_the_caret_else_the_next_else_the_first() {
        let two = format!("{PAGE}<<<<<<< HEAD\nA\n=======\nB\n>>>>>>> x\n");
        let second = two.find("A\n").unwrap();
        assert_eq!(apply(&two, second, Keep::Theirs).unwrap(), format!("{PAGE}B\n"));
        // After the first block, before the second: the second
        let between = two.find("end").unwrap();
        assert_eq!(apply(&two, between, Keep::Ours).unwrap(), format!("{PAGE}A\n"));
        // After the last: back to the first
        let after = two.chars().count();
        assert!(apply(&two, after, Keep::Ours).unwrap().starts_with("* Notes\nmine\nend\n<<<<<<<"));
    }

    #[test]
    fn diff3_base_left_out_and_no_last_newline() {
        let page = "<<<<<<< HEAD\nmine\n||||||| base\nold\n=======\ntheirs\n>>>>>>> b";
        assert_eq!(apply(page, 0, Keep::Ours).unwrap(), "mine");
        assert_eq!(apply(page, 0, Keep::Both).unwrap(), "mine\ntheirs");
    }

    #[test]
    fn half_written_blocks_are_none() {
        assert_eq!(count("<<<<<<< HEAD\nmine\n=======\n"), 0);
        assert_eq!(count("=======\n>>>>>>> x\n"), 0);
        assert!(apply("* no conflict\n", 0, Keep::Ours).is_none());
        assert!(is_marker("<<<<<<< HEAD") && is_marker("=======") && !is_marker("========"));
    }
}
