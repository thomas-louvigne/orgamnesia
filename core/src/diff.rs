//! A unified diff (git's) laid out side by side: the old text on the left, the
//! new on the right, the lines removed and the lines added in their place paired
//! on a row. And the lines of a text that differ from an older one.

use std::ops::Range;

/// What a row of a side-by-side diff shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    /// The same on both sides.
    Same,
    /// A line removed, and the one added in its place.
    Changed,
    /// A line removed (left only).
    Removed,
    /// A line added (right only).
    Added,
    /// Where the changes are (`@@ -1,3 +1,4 @@`), on the left.
    Hunk,
}

/// A row: the line on each side, if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub left: Option<String>,
    pub right: Option<String>,
    pub kind: RowKind,
    /// The line (from 0) of `right` in the new text; `None` too in a conflict's diff (`@@@`).
    pub line: Option<usize>,
}

/// The lines git writes before the first change of a file.
const HEADERS: &[&str] = &["diff --git", "index ", "--- ", "+++ ", "new file mode", "deleted file mode", "similarity index", "rename from", "rename to", "old mode", "new mode"];

/// The first line (from 1) in the new text of the block at `@@ -1,3 +4,5 @@`;
/// `None` for anything else (a conflict's `@@@`).
fn new_start(place: &str) -> Option<usize> {
    place.strip_prefix("@@ -")?.split_once(" +")?.1.split([',', ' ']).next()?.trim_end().parse().ok()
}

/// The rows of `diff`; git's headers left out, unless they are all it says (a
/// file only renamed).
pub fn side_by_side(diff: &str) -> Vec<Row> {
    let mut rows = vec![];
    let (mut del, mut add) = (Vec::<String>::new(), Vec::<String>::new());
    // The next line of the new text
    let mut at = Some(0);
    let step = |at: &mut Option<usize>| { let n = *at; *at = n.map(|n| n + 1); n };
    let flush = |rows: &mut Vec<Row>, del: &mut Vec<String>, add: &mut Vec<String>, at: &mut Option<usize>| {
        let n = del.len().max(add.len());
        let (mut d, mut a) = (del.drain(..), add.drain(..));
        for _ in 0..n {
            let (left, right) = (d.next(), a.next());
            let kind = match (&left, &right) {
                (Some(_), Some(_)) => RowKind::Changed,
                (Some(_), None) => RowKind::Removed,
                _ => RowKind::Added,
            };
            let line = right.as_ref().and_then(|_| step(at));
            rows.push(Row { left, right, kind, line });
        }
    };
    let mut in_hunk = false;
    for line in diff.lines() {
        if !in_hunk && HEADERS.iter().any(|h| line.starts_with(h)) { continue; }
        match line.chars().next() {
            Some('-') => del.push(line[1..].to_string()),
            Some('+') => add.push(line[1..].to_string()),
            // "\ No newline at end of file"
            Some('\\') => {}
            Some('@') => {
                in_hunk = true;
                flush(&mut rows, &mut del, &mut add, &mut at);
                at = new_start(line).map(|n| n.saturating_sub(1));
                rows.push(Row { left: Some(line.to_string()), right: None, kind: RowKind::Hunk, line: None });
            }
            // Said by git in place of the lines ("Binary files … differ")
            Some(_) if !in_hunk => rows.push(Row { left: Some(line.to_string()), right: None, kind: RowKind::Hunk, line: None }),
            _ => {
                flush(&mut rows, &mut del, &mut add, &mut at);
                let same = line.get(1..).unwrap_or_default().to_string();
                rows.push(Row { left: Some(same.clone()), right: Some(same), kind: RowKind::Same, line: step(&mut at) });
            }
        }
    }
    flush(&mut rows, &mut del, &mut add, &mut at);
    if rows.is_empty() {
        rows.extend(diff.lines().map(|l| Row { left: Some(l.to_string()), right: None, kind: RowKind::Hunk, line: None }));
    }
    rows
}

/// For each line of `diff`, its line (from 0) in the new text: `None` for those
/// not in it (removed, headers).
pub fn new_lines(diff: &str) -> Vec<Option<usize>> {
    let mut at = None;
    diff.lines().map(|l| {
        if l.starts_with("@@") { at = new_start(l).map(|n| n.saturating_sub(1)); return None; }
        if l.starts_with(['-', '\\']) { return None; }
        let n = at?;
        at = Some(n + 1);
        Some(n)
    }).collect()
}

/// Where the line `line` (from 0) of `old` is now in `new`; changed since, the
/// start of what took its place.
pub fn carried(old: &str, new: &str, line: usize) -> usize {
    let mut now = line;
    for b in blocks(old, new).iter().take_while(|b| b.old.start <= line) {
        if b.old.contains(&line) { return b.new.start; }
        now = b.new.end + (line - b.old.end);
    }
    now
}

/// One block of a file's diff, on its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    /// Its first line changed in the new text (from 1).
    pub line: usize,
    /// Its lines, as in the diff, without its place.
    pub lines: String,
    /// The diff of this block alone, for `git apply`.
    pub patch: String,
}

/// The blocks of `diff` (one file's); none when the file is not on both sides
/// (added, deleted) or has no lines (binary, only renamed). A renamed file keeps
/// its new name in them.
pub fn hunks(diff: &str) -> Vec<Hunk> {
    let mut lines = diff.split_inclusive('\n').peekable();
    let mut head = String::new();
    while let Some(l) = lines.next_if(|l| !l.starts_with("@@")) {
        if l.starts_with("--- /dev/null") { return vec![]; }
        let Some(name) = l.strip_prefix("+++ ") else { continue };
        // The same file on both sides; its name between quotes when git escapes it
        let old = if name.starts_with('"') { name.replacen("\"b/", "\"a/", 1) } else { name.replacen("b/", "a/", 1) };
        if !name.starts_with("/dev/null") { head = format!("--- {old}+++ {name}"); }
    }
    let mut hunks = vec![];
    if head.is_empty() { return hunks; }
    while let Some(place) = lines.next() {
        // A conflict's is not a block to apply
        let Some(start) = new_start(place) else { return vec![] };
        let mut body = String::new();
        while let Some(l) = lines.next_if(|l| !l.starts_with("@@")) { body.push_str(l); }
        let same = body.lines().take_while(|l| !l.starts_with(['-', '+'])).count();
        hunks.push(Hunk { line: start + same, patch: format!("{head}{place}{body}"), lines: body });
    }
    hunks
}

/// shortcut: beyond this many lines added and removed, every line between the
/// first and the last change counts as changed; raise it if such pages are common.
const MAX_EDITS: usize = 1000;

/// The lines of `new` (from 0) added or changed since `old`, by the shortest edit
/// between them (Myers). Lines only removed leave none.
pub fn changed_lines(old: &str, new: &str) -> Vec<usize> {
    edits(old, new).1
}

/// Lines of an older text and those in their place in the new one, as ranges of
/// lines (from 0); either one empty: lines only added, or only removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub old: Range<usize>,
    pub new: Range<usize>,
}

/// The blocks that differ between `old` and `new`, in order.
pub fn blocks(old: &str, new: &str) -> Vec<Block> {
    let (removed, added) = edits(old, new);
    let (mut removed, mut added) = (removed.into_iter().peekable(), added.into_iter().peekable());
    let (mut i, mut j) = (0, 0);
    let mut blocks = vec![];
    loop {
        // The lines both have before the next difference
        let same = match (removed.peek(), added.peek()) {
            (None, None) => return blocks,
            (Some(r), None) => r - i,
            (None, Some(a)) => a - j,
            (Some(r), Some(a)) => (r - i).min(a - j),
        };
        (i, j) = (i + same, j + same);
        let start = (i, j);
        while removed.next_if_eq(&i).is_some() { i += 1; }
        while added.next_if_eq(&j).is_some() { j += 1; }
        blocks.push(Block { old: start.0..i, new: start.1..j });
    }
}

/// The block the line `line` of the new text is in, else the lines removed just
/// before or after it.
pub fn block_at(blocks: &[Block], line: usize) -> Option<&Block> {
    blocks.iter().find(|b| b.new.contains(&line))
        .or_else(|| blocks.iter().find(|b| b.new.is_empty() && (b.new.start == line || b.new.start == line + 1)))
}

/// The edit (char range, text put there) giving `block` of `page` its lines of `old` back.
pub fn revert(old: &str, page: &str, block: &Block) -> (usize, usize, String) {
    let eol = if page.contains("\r\n") { "\r\n" } else { "\n" };
    let lines: Vec<&str> = page.split_inclusive('\n').collect();
    let chars = |l: &[&str]| l.iter().map(|l| l.chars().count()).sum::<usize>();
    let a = chars(&lines[..block.new.start]);
    let b = a + chars(&lines[block.new.clone()]);
    let mut with: String = old.lines().skip(block.old.start).take(block.old.len()).flat_map(|l| [l, eol]).collect();
    // The end of the text: its last line ended, or not, as it was
    if block.new.end == lines.len() && !with.is_empty() {
        if !old.ends_with('\n') { with.truncate(with.len() - eol.len()); }
        if block.new.start > 0 && !lines[block.new.start - 1].ends_with('\n') { with.insert_str(0, eol); }
    }
    (a, b, with)
}

/// The lines (from 0) of `old` removed, and those of `new` added.
fn edits(old: &str, new: &str) -> (Vec<usize>, Vec<usize>) {
    let (a, b): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    let start = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let (a, b) = (&a[start..], &b[start..]);
    let end = a.iter().rev().zip(b.iter().rev()).take_while(|(x, y)| x == y).count();
    let (a, b) = (&a[..a.len() - end], &b[..b.len() - end]);
    let max = (a.len() + b.len()).min(MAX_EDITS);
    // The furthest line of `a` reached on each diagonal `k` (line of `a` - line of `b`), at `k + mid`
    let mid = max + 1;
    let mut far = vec![0usize; 2 * mid + 1];
    // For each number of edits, whether each of its diagonals was reached by an added line, and from where
    let mut steps: Vec<Vec<(bool, usize)>> = vec![];
    for d in 0..=max {
        let mut step = Vec::with_capacity(d + 1);
        for i in (mid - d..=mid + d).step_by(2) {
            let added = i == mid - d || (i != mid + d && far[i - 1] < far[i + 1]);
            let from = if added { far[i + 1] } else { far[i - 1] };
            step.push((added, from));
            let mut x = if added { from } else { from + 1 };
            let mut y = x + mid - i;
            while x < a.len() && y < b.len() && a[x] == b[y] { (x, y) = (x + 1, y + 1); }
            far[i] = x;
            if x < a.len() || y < b.len() { continue; }
            // Both ends reached: the way back, from edit to edit
            steps.push(step);
            let (mut removed, mut lines) = (vec![], vec![]);
            let mut i = i;
            for d in (1..=d).rev() {
                let (added, from) = steps[d][(i + d - mid) / 2];
                i = if added { i + 1 } else { i - 1 };
                if added { lines.push(start + from + mid - i); } else { removed.push(start + from); }
            }
            removed.reverse();
            lines.reverse();
            return (removed, lines);
        }
        steps.push(step);
    }
    ((start..start + a.len()).collect(), (start..start + b.len()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(left: Option<&str>, right: Option<&str>, kind: RowKind, line: Option<usize>) -> Row {
        Row { left: left.map(String::from), right: right.map(String::from), kind, line }
    }

    #[test]
    fn lines_changed_since_an_older_text() {
        assert!(changed_lines("a\nb\n", "a\nb\n").is_empty());
        assert!(changed_lines("a\r\nb\r\n", "a\nb").is_empty());
        assert_eq!(changed_lines("", "a\nb"), vec![0, 1]);
        // Changed, added, and the same lines in between left alone
        assert_eq!(changed_lines("a\nb\nc\nd\ne", "a\nB\nc\nd\nd2\ne\nf"), vec![1, 4, 6]);
        // Removed: nothing left to mark
        assert!(changed_lines("a\nb\nc", "a\nc").is_empty());
        assert!(changed_lines("a", "").is_empty());
        assert_eq!(changed_lines("x\na\nb\nc", "a\nb\nc\ny"), vec![3]);
        // Too many changes to look for the shortest: all that lies between them
        let many = |s: &str| (0..900).map(|i| format!("{s}{i}\nsame\n")).collect::<String>();
        assert_eq!(changed_lines(&many("a"), &many("b")).len(), 1799);
    }

    /// The lines left aside are in the older text, in order, and as many as can be.
    #[test]
    fn as_few_lines_changed_as_can_be() {
        let texts: Vec<Vec<&str>> = (0..243usize).map(|n| (0..5).map(|i| ["a", "b", "c"][n / 3usize.pow(i) % 3]).collect()).collect();
        for old in texts.iter().step_by(7) {
            for new in &texts {
                let mut common = [[0usize; 6]; 6];
                for i in 0..5 { for j in 0..5 {
                    common[i + 1][j + 1] = if old[i] == new[j] { common[i][j] + 1 } else { common[i][j + 1].max(common[i + 1][j]) };
                } }
                let changed = changed_lines(&old.join("\n"), &new.join("\n"));
                assert_eq!(new.len() - changed.len(), common[5][5], "{old:?} {new:?}");
                let mut rest = old.iter();
                assert!((0..5).filter(|n| !changed.contains(n)).all(|n| rest.any(|l| *l == new[n])), "{old:?} {new:?}");
            }
        }
    }

    /// `page` with the block of the line `line` reverted.
    fn reverted(old: &str, page: &str, line: usize) -> Option<String> {
        let (a, b, with) = revert(old, page, block_at(&blocks(old, page), line)?);
        let page: Vec<char> = page.chars().collect();
        Some(page[..a].iter().copied().chain(with.chars()).chain(page[b..].iter().copied()).collect())
    }

    #[test]
    fn one_block_reverted_the_others_kept() {
        let (old, page) = ("un\ndeux\ntrois\nquatre\n", "é\ndeux\ntrois\nplus\nquatre\n");
        assert_eq!(blocks(old, page), vec![Block { old: 0..1, new: 0..1 }, Block { old: 3..3, new: 3..4 }]);
        assert_eq!(reverted(old, page, 0).unwrap(), "un\ndeux\ntrois\nplus\nquatre\n");
        assert_eq!(reverted(old, page, 3).unwrap(), "é\ndeux\ntrois\nquatre\n");
        assert_eq!(reverted(old, page, 1), None);
        // Lines removed, back from the line before as from the one after
        for line in [0, 1] { assert_eq!(reverted("a\nb\nc", "a\nc", line).unwrap(), "a\nb\nc"); }
        // At the end of the text, ended by a line break or not
        assert_eq!(reverted("a\nb", "a", 0).unwrap(), "a\nb");
        assert_eq!(reverted("a\nb\n", "a\nB", 1).unwrap(), "a\nb\n");
        assert_eq!(reverted("a", "", 0).unwrap(), "a");
        // The line breaks of the page
        assert_eq!(reverted("a\nb\n", "a\r\nB\r\n", 1).unwrap(), "a\r\nb\r\n");
    }

    /// Every block reverted, one after the other: the older text again.
    #[test]
    fn all_blocks_reverted_give_the_older_text() {
        let texts: Vec<String> = (0..243usize).map(|n| (0..5).map(|i| ["a\n", "b\n", ""][n / 3usize.pow(i) % 3]).collect()).collect();
        for old in texts.iter().step_by(5) {
            for new in &texts {
                let mut page = new.clone();
                while let Some(b) = blocks(old, &page).pop() {
                    let (x, y, with) = revert(old, &page, &b);
                    page.replace_range(x..y, &with);
                }
                assert_eq!(&page, old, "{new:?}");
            }
        }
    }

    #[test]
    fn pairs_removed_and_added_lines() {
        let diff = "diff --git a/a.org b/a.org\nindex 1..2 100644\n--- a/a.org\n+++ b/a.org\n@@ -1,3 +5,3 @@\n * a\n-un\n-deux\n+one\n trois\n+quatre\n\\ No newline at end of file\n";
        assert_eq!(side_by_side(diff), vec![
            row(Some("@@ -1,3 +5,3 @@"), None, RowKind::Hunk, None),
            row(Some("* a"), Some("* a"), RowKind::Same, Some(4)),
            row(Some("un"), Some("one"), RowKind::Changed, Some(5)),
            row(Some("deux"), None, RowKind::Removed, None),
            row(Some("trois"), Some("trois"), RowKind::Same, Some(6)),
            row(None, Some("quatre"), RowKind::Added, Some(7)),
        ]);
    }

    #[test]
    fn the_lines_of_a_diff_in_the_new_text() {
        let diff = "--- a/a.org\n+++ b/a.org\n@@ -1,3 +5,3 @@\n * a\n-un\n+one\n trois\n\\ No newline at end of file\n";
        assert_eq!(new_lines(diff), vec![None, None, None, Some(4), None, Some(5), Some(6), None]);
    }

    #[test]
    fn a_line_of_an_older_text_found_now() {
        let (old, new) = ("a\nb\nc\nd", "x\na\nB\nc\nd");
        assert_eq!((0..4).map(|l| carried(old, new, l)).collect::<Vec<_>>(), vec![1, 2, 3, 4]);
        // Removed since: what follows it
        assert_eq!(carried("a\nb\nc", "a\nc", 1), 1);
        assert_eq!(carried("a\nb\nc", "a\nc", 2), 1);
    }

    #[test]
    fn a_diff_cut_in_blocks() {
        let head = "diff --git a/b.org b/b.org\nindex 1..2 100644\n";
        let (one, two) = ("@@ -1,2 +1,2 @@\n un\n--- x\n+++ y\n", "@@ -9 +9,2 @@ * T\n neuf\n+@@ dix\n");
        let got = hunks(&format!("{head}--- a/b.org\n+++ b/b.org\n{one}{two}"));
        assert_eq!(got.iter().map(|h| h.line).collect::<Vec<_>>(), vec![2, 10]);
        assert_eq!(got[1].patch, format!("--- a/b.org\n+++ b/b.org\n{two}"));
        assert_eq!(got[0].lines, " un\n--- x\n+++ y\n");
        // Renamed: under its new name
        let renamed = hunks(&format!("rename from x\n--- \"a/\\303.org\"\n+++ \"b/\\304.org\"\n{one}"));
        assert!(renamed[0].patch.starts_with("--- \"a/\\304.org\"\n+++ \"b/\\304.org\"\n@@ "));
        // Added, deleted, binary, in conflict
        for d in [format!("--- /dev/null\n+++ b/b.org\n{one}"), format!("--- a/b.org\n+++ /dev/null\n{one}"), "+x\n".into(),
            "Binary files a/i.png and b/i.png differ\n".into(), "--- a/b.org\n+++ b/b.org\n@@@ -1 -1 +1 @@@\n++x\n".into()] {
            assert!(hunks(&d).is_empty(), "{d}");
        }
    }

    #[test]
    fn a_diff_without_lines_says_what_git_does() {
        let binary = "diff --git a/i.png b/i.png\nindex 1..2 100644\nBinary files a/i.png and b/i.png differ\n";
        assert_eq!(side_by_side(binary), vec![row(Some("Binary files a/i.png and b/i.png differ"), None, RowKind::Hunk, None)]);
        let renamed = "diff --git a/a.org b/b.org\nsimilarity index 100%\nrename from a.org\nrename to b.org\n";
        assert_eq!(side_by_side(renamed).len(), 4);
        assert!(side_by_side("").is_empty());
    }

    #[test]
    fn a_line_like_a_header_inside_a_change_stays() {
        let diff = "@@ -1 +1 @@\n--- a rule\n+++ b\n";
        assert_eq!(side_by_side(diff)[1], row(Some("-- a rule"), Some("++ b"), RowKind::Changed, Some(0)));
        // A new file shown whole: only added lines
        assert_eq!(side_by_side("+x\n+y\n").iter().map(|r| r.line).collect::<Vec<_>>(), vec![Some(0), Some(1)]);
        // A conflict's: its lines are not known
        assert!(side_by_side("@@@ -1 -1 +1 @@@\n++x\n").iter().all(|r| r.line.is_none()));
    }
}
