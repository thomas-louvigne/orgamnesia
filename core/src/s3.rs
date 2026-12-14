//! The S3 extension: the project's files kept in a bucket (Amazon S3, MinIO, R2,
//! Scaleway…), both ways. Its settings, and what a sync does with each file,
//! decided from the files here, the objects there and the state of the last sync.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// The settings of the extension (`s3_*` in `settings.yaml`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct S3 {
    pub enabled: bool,
    /// The service's address (`https://s3.fr-par.scw.cloud`); empty: Amazon's, for the region.
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    /// Where the project goes in the bucket; empty: the name of its folder.
    pub prefix: String,
    pub access_key: String,
    pub secret_key: String,
    /// Synced every so many minutes, besides on each change (0: only on changes).
    pub minutes: u64,
}

impl S3 {
    /// Everything needed to reach the bucket is set.
    pub fn ready(&self) -> bool {
        self.enabled && !self.bucket.trim().is_empty() && !self.access_key.trim().is_empty() && !self.secret_key.trim().is_empty()
    }

    /// The prefix of the project `folder_name` in the bucket, ending with `/`.
    pub fn prefix_for(&self, folder_name: &str) -> String {
        let p = self.prefix.trim().trim_matches('/');
        format!("{}/", if p.is_empty() { folder_name } else { p })
    }
}

/// A file here when it was last synced: modification time (ms) and size.
pub type Stamp = (u64, u64);

/// What the last sync left, by path in the project (`pages/Note.org`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Synced {
    /// The bucket and prefix synced with: another one starts again from nothing.
    #[serde(default)]
    pub target: String,
    pub files: BTreeMap<String, Entry>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// The object's ETag in the bucket.
    pub etag: String,
    /// The file's stamp here.
    pub stamp: Stamp,
}

/// What a sync did.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub sent: usize,
    pub received: usize,
    pub deleted: usize,
    /// The copies made of the files changed on both sides (paths in the project).
    pub conflicts: Vec<String>,
}

impl Report {
    pub fn is_empty(&self) -> bool { *self == Report::default() }
}

/// What a sync does with a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Sent, over the object whose ETag is given (none: only if there is no object).
    Upload(Option<String>),
    Download,
    /// The object removed (its ETag), the file being deleted here.
    DeleteRemote(String),
    /// The file sent to the trash, the object being deleted there.
    TrashLocal,
    /// Changed on both sides: the object written next to the file as a copy, then the file sent.
    Conflict,
    /// New on both sides: the object read, kept as is when it says the same, else a conflict.
    Compare,
    /// Gone on both sides.
    Forget,
}

/// What a sync does with each file, from the files here (their stamps), the objects
/// there (their ETags) and the last sync. A file changed here and deleted there comes
/// back, one changed there and deleted here too: no text is lost.
pub fn plan(last: &Synced, here: &BTreeMap<String, Stamp>, there: &BTreeMap<String, String>) -> Vec<(String, Action)> {
    let paths: BTreeSet<&String> = last.files.keys().chain(here.keys()).chain(there.keys()).collect();
    paths.into_iter().filter_map(|path| {
        let (h, t) = (here.get(path), there.get(path));
        let action = match last.files.get(path) {
            None => match (h, t) {
                (Some(_), None) => Action::Upload(None),
                (None, Some(_)) => Action::Download,
                (Some(_), Some(_)) => Action::Compare,
                (None, None) => return None,
            },
            Some(e) => {
                let h = h.map(|s| *s != e.stamp);
                let t = t.map(|etag| *etag != e.etag);
                match (h, t) {
                    (Some(false), Some(false)) => return None,
                    (Some(true), Some(false)) => Action::Upload(Some(e.etag.clone())),
                    (Some(false), Some(true)) | (None, Some(true)) => Action::Download,
                    (Some(true), Some(true)) => Action::Conflict,
                    (None, Some(false)) => Action::DeleteRemote(e.etag.clone()),
                    (Some(false), None) => Action::TrashLocal,
                    (Some(true), None) => Action::Upload(None),
                    (None, None) => Action::Forget,
                }
            }
        };
        Some((path.clone(), action))
    }).collect()
}

/// The name of the copy of `path` in conflict, from the bucket, made at `when`:
/// `pages/Note.org` → `pages/Note (S3 2026-12-14 10-32).org`.
pub fn conflict_name(path: &str, when: &str) -> String {
    let (dir, name) = path.rsplit_once('/').map_or(("", path), |(d, n)| (d, n));
    let (stem, ext) = match name.split_once('.') {
        Some((s, e)) if !s.is_empty() => (s, format!(".{e}")),
        _ => (name, String::new()),
    };
    let copy = format!("{stem} (S3 {when}){ext}");
    if dir.is_empty() { copy } else { format!("{dir}/{copy}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn last(files: &[(&str, &str, u64)]) -> Synced {
        Synced { target: String::new(), files: files.iter().map(|(p, e, s)| (p.to_string(), Entry { etag: e.to_string(), stamp: (*s, 1) })).collect() }
    }

    #[test]
    fn each_case_of_a_file() {
        let last = last(&[("same", "a", 1), ("edited", "a", 1), ("pulled", "a", 1), ("both", "a", 1), ("deleted", "a", 1),
            ("deleted_edited_there", "a", 1), ("gone_there", "a", 1), ("gone_there_edited", "a", 1), ("gone", "a", 1)]);
        let here: BTreeMap<_, _> = [("same", 1), ("edited", 2), ("pulled", 1), ("both", 2), ("gone_there", 1), ("gone_there_edited", 2), ("new", 1), ("new_both", 1)]
            .iter().map(|(p, s)| (p.to_string(), (*s, 1))).collect();
        let there: BTreeMap<_, _> = [("same", "a"), ("edited", "a"), ("pulled", "b"), ("both", "b"), ("deleted", "a"), ("deleted_edited_there", "b"), ("new_there", "x"), ("new_both", "y")]
            .iter().map(|(p, e)| (p.to_string(), e.to_string())).collect();
        let plan: BTreeMap<_, _> = plan(&last, &here, &there).into_iter().collect();
        let get = |p: &str| plan.get(p).cloned();
        assert_eq!(get("same"), None);
        assert_eq!(get("edited"), Some(Action::Upload(Some("a".into()))));
        assert_eq!(get("pulled"), Some(Action::Download));
        assert_eq!(get("both"), Some(Action::Conflict));
        assert_eq!(get("deleted"), Some(Action::DeleteRemote("a".into())));
        assert_eq!(get("deleted_edited_there"), Some(Action::Download));
        assert_eq!(get("gone_there"), Some(Action::TrashLocal));
        assert_eq!(get("gone_there_edited"), Some(Action::Upload(None)));
        assert_eq!(get("gone"), Some(Action::Forget));
        assert_eq!(get("new"), Some(Action::Upload(None)));
        assert_eq!(get("new_there"), Some(Action::Download));
        assert_eq!(get("new_both"), Some(Action::Compare));
        assert_eq!(plan.len(), 11);
    }

    #[test]
    fn names() {
        assert_eq!(conflict_name("pages/Note.org", "2026-12-14 10-32"), "pages/Note (S3 2026-12-14 10-32).org");
        assert_eq!(conflict_name("a.excalidraw.svg", "d"), "a (S3 d).excalidraw.svg");
        assert_eq!(conflict_name("x/Makefile", "d"), "x/Makefile (S3 d)");
        let s = S3 { prefix: " /notes/ ".into(), ..S3::default() };
        assert_eq!(s.prefix_for("vault"), "notes/");
        assert_eq!(S3::default().prefix_for("vault"), "vault/");
    }
}
