//! A unified diff (git's) laid out side by side: the old text on the left, the
//! new on the right, the lines removed and the lines added in their place paired
//! on a row.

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

#[cfg(test)]
mod tests {
    use super::*;

    fn row(left: Option<&str>, right: Option<&str>, kind: RowKind) -> Row {
        Row { left: left.map(String::from), right: right.map(String::from), kind }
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
