//! The S3 extension: the project's files synced both ways with a bucket (Amazon S3
//! or a service speaking its API), by `sync`, which `Service` runs when the
//! project opens, on each change on disk and every so many minutes.
//! What happens to each file is decided in `orgamnesia_core::s3::plan`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, SystemTime};

use orgamnesia_core::s3::{conflict_name, plan, Action, Entry, Stamp, Synced};
pub use orgamnesia_core::s3::{Report, S3};
use object_store::{aws::AmazonS3Builder, path::Path as Key, ObjectStore, PutMode, PutPayload, UpdateVersion};

use crate::watch::Watcher;

/// Where the state of the last sync is kept, in the project's folder.
const STATE_DIR: &str = ".s3";

/// The bucket, through `object_store`, its async calls run to their end here.
struct Client {
    store: object_store::aws::AmazonS3,
    run: tokio::runtime::Runtime,
    prefix: String,
}

impl Client {
    fn new(cfg: &S3, folder_name: &str) -> Result<Self, String> {
        let mut b = AmazonS3Builder::new().with_bucket_name(cfg.bucket.trim()).with_region(cfg.region.trim())
            .with_access_key_id(cfg.access_key.trim()).with_secret_access_key(cfg.secret_key.trim());
        // Any other service than Amazon's: by its address, the bucket in the path
        if let e @ ("http" | "https") = cfg.endpoint.trim().split(':').next().unwrap_or_default() {
            b = b.with_endpoint(cfg.endpoint.trim()).with_allow_http(e == "http");
        }
        let store = b.build().map_err(|e| e.to_string())?;
        let run = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
        Ok(Self { store, run, prefix: cfg.prefix_for(folder_name) })
    }

    /// The object's key, the name kept as is (`Key::from` would encode `#`, `%`…).
    fn key(&self, path: &str) -> Result<Key, String> { Key::parse(format!("{}{path}", self.prefix)).map_err(|e| e.to_string()) }

    /// The objects under the prefix: their ETag by path in the project.
    fn list(&self) -> Result<BTreeMap<String, String>, String> {
        use futures_util::TryStreamExt;
        let prefix = Key::parse(&self.prefix).map_err(|e| e.to_string())?;
        let objects: Vec<_> = self.run.block_on(self.store.list(Some(&prefix)).try_collect()).map_err(|e| e.to_string())?;
        Ok(objects.into_iter().filter_map(|o| {
            let path = o.location.as_ref().strip_prefix(self.prefix.as_str())?.to_string();
            Some((path, o.e_tag?))
        }).collect())
    }

    /// The object of `path`, and its ETag.
    fn get(&self, path: &str) -> Result<(Vec<u8>, String), String> {
        let key = self.key(path)?;
        self.run.block_on(async {
            let got = self.store.get(&key).await?;
            let etag = got.meta.e_tag.clone().unwrap_or_default();
            Ok((got.bytes().await?.to_vec(), etag))
        }).map_err(|e: object_store::Error| e.to_string())
    }

    /// Send `bytes` as `path`, over the object of ETag `over` (none: only if there is
    /// none); its new ETag, or `None` when the object changed meanwhile.
    fn put(&self, path: &str, bytes: Vec<u8>, over: Option<&str>) -> Result<Option<String>, String> {
        let mode = match over {
            Some(e) => PutMode::Update(UpdateVersion { e_tag: Some(e.to_string()), version: None }),
            None => PutMode::Create,
        };
        match self.run.block_on(self.store.put_opts(&self.key(path)?, PutPayload::from(bytes), mode.into())) {
            Ok(r) => Ok(Some(r.e_tag.unwrap_or_default())),
            Err(object_store::Error::Precondition { .. } | object_store::Error::AlreadyExists { .. }) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    fn delete(&self, path: &str) -> Result<(), String> {
        self.run.block_on(self.store.delete(&self.key(path)?)).map_err(|e| e.to_string())
    }
}

/// A path whose part starts with `.` (`.git`, `.trash`, the state of the sync, the
/// files being written): never synced.
fn hidden(rel: &Path) -> bool {
    rel.components().any(|c| c.as_os_str().to_string_lossy().starts_with('.'))
}

fn stamp(path: &Path) -> Option<Stamp> {
    let m = std::fs::metadata(path).ok()?;
    let ms = m.modified().ok()?.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    Some((ms, m.len()))
}

/// The files of the project, by path in it, `/` between the folders.
fn files_here(dir: &Path) -> BTreeMap<String, Stamp> {
    let mut found = BTreeMap::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let path = e.path();
            let Ok(rel) = path.strip_prefix(dir) else { continue };
            if hidden(rel) { continue; }
            match e.file_type() {
                Ok(t) if t.is_dir() => todo.push(path),
                Ok(_) => if let Some(s) = stamp(&path) {
                    found.insert(rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"), s);
                },
                Err(_) => {}
            }
        }
    }
    found
}

fn state_path(dir: &Path) -> PathBuf { dir.join(STATE_DIR).join("state.json") }

fn load(dir: &Path) -> Synced {
    std::fs::read_to_string(state_path(dir)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn save(dir: &Path, synced: &Synced) -> Result<(), String> {
    let state = dir.join(STATE_DIR);
    std::fs::create_dir_all(&state).map_err(|e| e.to_string())?;
    // Kept out of git, like the trash
    let ignore = state.join(".gitignore");
    if !ignore.exists() { std::fs::write(ignore, "*\n").map_err(|e| e.to_string())?; }
    let text = serde_json::to_string(synced).map_err(|e| e.to_string())?;
    crate::write_atomic(state_path(dir), text).map_err(|e| e.to_string())
}

/// Sync the project of folder `dir` with the bucket of `cfg`, both ways.
pub fn sync(dir: &Path, cfg: &S3) -> Result<Report, String> {
    let folder_name = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let client = Client::new(cfg, &folder_name)?;
    let target = format!("{} {} {}", cfg.endpoint.trim(), cfg.bucket.trim(), client.prefix);
    let mut last = load(dir);
    if last.target != target { last = Synced { target, files: BTreeMap::new() }; }
    let there = client.list()?;
    // A bucket found empty after a sync is more likely a mistake than every page deleted elsewhere
    if there.is_empty() && !last.files.is_empty() {
        return Err(format!("S3: nothing in {}{}; no page deleted here. To send them again, delete {}",
            cfg.bucket.trim(), format_args!("/{}", client.prefix), state_path(dir).display()));
    }
    let here = files_here(dir);
    let mut report = Report::default();
    let mut errors = Vec::new();
    for (path, action) in plan(&last, &here, &there) {
        if let Err(e) = apply(dir, &client, &mut last, &mut report, &path, action, here.get(&path).copied()) {
            errors.push(format!("{path}: {e}"));
        }
    }
    save(dir, &last)?;
    match errors.first() { Some(e) => Err(e.clone()), None => Ok(report) }
}

fn apply(dir: &Path, client: &Client, last: &mut Synced, report: &mut Report, path: &str, action: Action, seen: Option<Stamp>) -> Result<(), String> {
    let file = dir.join(path);
    // Changed since the files were listed: left to the next sync
    let unchanged = || stamp(&file) == seen;
    let send = |last: &mut Synced, report: &mut Report, over: Option<&str>| -> Result<(), String> {
        let Some(s) = stamp(&file) else { return Ok(()) };
        let bytes = std::fs::read(&file).map_err(|e| e.to_string())?;
        if let Some(etag) = client.put(path, bytes, over)? {
            last.files.insert(path.to_string(), Entry { etag, stamp: s });
            report.sent += 1;
        }
        Ok(())
    };
    let write = |to: &Path, bytes: &[u8]| -> Result<Option<Stamp>, String> {
        if let Some(d) = to.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
        crate::write_atomic(to, bytes).map_err(|e| e.to_string())?;
        Ok(stamp(to))
    };
    match action {
        Action::Upload(over) => send(last, report, over.as_deref())?,
        Action::Download => {
            let (bytes, etag) = client.get(path)?;
            if !unchanged() { return Ok(()); }
            if let Some(s) = write(&file, &bytes)? { last.files.insert(path.to_string(), Entry { etag, stamp: s }); }
            report.received += 1;
        }
        Action::DeleteRemote(_) => {
            client.delete(path)?;
            last.files.remove(path);
            report.deleted += 1;
        }
        Action::TrashLocal => {
            if !unchanged() { return Ok(()); }
            crate::project::files::to_trash(&crate::slash(dir), &crate::slash(&file)).map_err(|e| e.to_string())?;
            last.files.remove(path);
            report.deleted += 1;
        }
        Action::Forget => { last.files.remove(path); }
        Action::Conflict | Action::Compare => {
            let (bytes, etag) = client.get(path)?;
            if std::fs::read(&file).ok().as_deref() == Some(&bytes[..]) {
                if let Some(s) = stamp(&file) { last.files.insert(path.to_string(), Entry { etag, stamp: s }); }
                return Ok(());
            }
            let copy = conflict_name(path, &jiff::Zoned::now().strftime("%Y-%m-%d %H-%M").to_string());
            write(&dir.join(&copy), &bytes)?;
            report.conflicts.push(copy);
            // The copy is sent by the next sync, the change on disk starting one
            send(last, report, Some(&etag))?;
        }
    }
    Ok(())
}

/// The sync running for an open project: when it opens, on each change of its
/// files, every `minutes` and on `now`; stopped when dropped.
pub struct Service {
    tx: mpsc::Sender<()>,
    _watcher: Option<Watcher>,
}

impl Service {
    /// `done` gets the outcome of each sync.
    pub fn start(dir: PathBuf, cfg: S3, done: impl Fn(Result<Report, String>) + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel();
        let on_change = tx.clone();
        let root = dir.clone();
        let watcher = crate::watch::start(&dir, move |events| {
            if events.iter().any(|e| e.path.strip_prefix(&root).is_ok_and(|rel| !hidden(rel))) { let _ = on_change.send(()); }
        }).ok();
        std::thread::spawn(move || {
            loop {
                done(sync(&dir, &cfg));
                let next = match cfg.minutes {
                    0 => rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected),
                    m => rx.recv_timeout(Duration::from_secs(m * 60)),
                };
                match next {
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                    // The changes come in bursts (a save, the sync's own writes): one sync for them
                    _ => { std::thread::sleep(Duration::from_millis(500)); while rx.try_recv().is_ok() {} }
                }
            }
        });
        Self { tx, _watcher: watcher }
    }

    /// Sync now.
    pub fn now(&self) { let _ = self.tx.send(()); }
}

#[cfg(test)]
mod tests;
