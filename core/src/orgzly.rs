//! `.orgzlyignore`, in the project's folder: the files Orgzly (the Android app
//! reading org-mode files) leaves aside when it syncs the folder, written as a
//! `.gitignore`. The app puts there what are not notes: the page templates and
//! the trash (setting `orgzly_ignore`).

/// The name of the file, in the project's folder.
pub const FILE: &str = ".orgzlyignore";

/// The text of `.orgzlyignore` (`existing`, empty when there is none) with a
/// line for each of the folders `folders` (`templates`, `.trash`) it lacks, the
/// user's lines kept; `None` when none lacks.
pub fn with_folders(existing: &str, folders: &[&str]) -> Option<String> {
    let has = |f: &str| existing.lines().map(str::trim).any(|l| l.trim_matches('/') == f);
    let missing: Vec<String> = folders.iter().map(|f| f.trim_matches('/')).filter(|f| !f.is_empty() && !has(f))
        .map(|f| format!("{f}/\n")).collect();
    if missing.is_empty() { return None; }
    let mut text = existing.to_string();
    if !text.is_empty() && !text.ends_with('\n') { text.push('\n'); }
    if text.is_empty() { text.push_str("# Not notes, left aside by Orgzly (written by Orgamnesia)\n"); }
    text.extend(missing);
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_the_folders_it_lacks() {
        let new = with_folders("", &["templates", ".trash"]).unwrap();
        assert!(new.ends_with("templates/\n.trash/\n"));
        assert_eq!(with_folders(&new, &["templates", ".trash"]), None);
        // The user's lines kept, a folder written without its slash known
        assert_eq!(with_folders("*.bak\n/modeles", &["modeles", ".trash"]).unwrap(), "*.bak\n/modeles\n.trash/\n");
        assert_eq!(with_folders("x\n", &["Meta/Templates/"]).unwrap(), "x\nMeta/Templates/\n");
    }
}
