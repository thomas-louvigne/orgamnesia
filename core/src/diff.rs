//! A unified diff (git's) laid out side by side: the old text on the left, the
//! new on the right, the lines removed and the lines added in their place paired
//! on a row. And the lines of a text that differ from an older one.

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
}

/// The lines git writes before the first change of a file.
const HEADERS: &[&str] = &["diff --git", "index ", "--- ", "+++ ", "new file mode", "deleted file mode", "similarity index", "rename from", "rename to", "old mode", "new mode"];

/// The rows of `diff`; git's headers left out.
pub fn side_by_side(diff: &str) -> Vec<Row> {
    let mut rows = vec![];
    let (mut del, mut add) = (Vec::<String>::new(), Vec::<String>::new());
    let flush = |rows: &mut Vec<Row>, del: &mut Vec<String>, add: &mut Vec<String>| {
        let n = del.len().max(add.len());
        let (mut d, mut a) = (del.drain(..), add.drain(..));
        for _ in 0..n {
            let (left, right) = (d.next(), a.next());
            let kind = match (&left, &right) {
                (Some(_), Some(_)) => RowKind::Changed,
                (Some(_), None) => RowKind::Removed,
                _ => RowKind::Added,
            };
            rows.push(Row { left, right, kind });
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
                flush(&mut rows, &mut del, &mut add);
                rows.push(Row { left: Some(line.to_string()), right: None, kind: RowKind::Hunk });
            }
            _ => {
                flush(&mut rows, &mut del, &mut add);
                let same = line.get(1..).unwrap_or_default().to_string();
                rows.push(Row { left: Some(same.clone()), right: Some(same), kind: RowKind::Same });
            }
        }
    }
    flush(&mut rows, &mut del, &mut add);
    rows
}

/// shortcut: beyond this many lines added and removed, every line between the
/// first and the last change counts as changed; raise it if such pages are common.
const MAX_EDITS: usize = 1000;

/// The lines of `new` (from 0) added or changed since `old`, by the shortest edit
/// between them (Myers). Lines only removed leave none.
pub fn changed_lines(old: &str, new: &str) -> Vec<usize> {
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
            let mut lines = vec![];
            let mut i = i;
            for d in (1..=d).rev() {
                let (added, from) = steps[d][(i + d - mid) / 2];
                i = if added { i + 1 } else { i - 1 };
                if added { lines.push(start + from + mid - i); }
            }
            lines.reverse();
            return lines;
        }
        steps.push(step);
    }
    (start..start + b.len()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(left: Option<&str>, right: Option<&str>, kind: RowKind) -> Row {
        Row { left: left.map(String::from), right: right.map(String::from), kind }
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

    #[test]
    fn pairs_removed_and_added_lines() {
        let diff = "diff --git a/a.org b/a.org\nindex 1..2 100644\n--- a/a.org\n+++ b/a.org\n@@ -1,3 +1,3 @@\n * a\n-un\n-deux\n+one\n trois\n+quatre\n\\ No newline at end of file\n";
        assert_eq!(side_by_side(diff), vec![
            row(Some("@@ -1,3 +1,3 @@"), None, RowKind::Hunk),
            row(Some("* a"), Some("* a"), RowKind::Same),
            row(Some("un"), Some("one"), RowKind::Changed),
            row(Some("deux"), None, RowKind::Removed),
            row(Some("trois"), Some("trois"), RowKind::Same),
            row(None, Some("quatre"), RowKind::Added),
        ]);
    }

    #[test]
    fn a_line_like_a_header_inside_a_change_stays() {
        let diff = "@@ -1 +1 @@\n--- a rule\n+++ b\n";
        assert_eq!(side_by_side(diff)[1], row(Some("-- a rule"), Some("++ b"), RowKind::Changed));
        // A new file shown whole: only added lines
        assert_eq!(side_by_side("+x\n+y\n").len(), 2);
    }
}
