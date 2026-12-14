//! The S3 extension in the terminal: its sync started with the project (see
//! `watch_disk`), what it did told in the status line when it failed (once for
//! the same error), made conflict copies, or was asked for (`s3_sync`).

use std::sync::mpsc;

use super::App;
use crate::s3::{Report, Service};

pub(super) struct S3Sync {
    service: Service,
    outcomes: mpsc::Receiver<Result<Report, String>>,
    /// The sync asked for: its outcome is told even when nothing changed.
    asked: bool,
    last_error: String,
}

impl App {
    /// The sync of the open project started (the last one's stopped), when the
    /// extension is on and set up, and the project is no page edited alone.
    pub(super) fn start_s3(&mut self) {
        self.s3 = None;
        if !self.prefs.s3.ready() || self.project.single_file().is_some() { return; }
        let (tx, outcomes) = mpsc::channel();
        let service = Service::start(self.project.path.clone().into(), self.prefs.s3.clone(), move |r| { let _ = tx.send(r); });
        self.s3 = Some(S3Sync { service, outcomes, asked: false, last_error: String::new() });
    }

    /// Sync now.
    pub(super) fn s3_now(&mut self) {
        match &mut self.s3 {
            Some(s) => { s.asked = true; s.service.now(); self.status = "S3: syncing…".into(); }
            None => self.status = "S3: the extension is off or not set up (s3_* in settings.yaml)".into(),
        }
    }

    /// What the syncs did since the last look.
    pub(super) fn s3_outcomes(&mut self) {
        let Some(s) = &mut self.s3 else { return };
        while let Ok(r) = s.outcomes.try_recv() {
            let asked = std::mem::take(&mut s.asked);
            match r {
                Err(e) if asked || s.last_error != e => { self.status = format!("S3 sync failed: {e}"); s.last_error = e; }
                Err(_) => {}
                Ok(r) => {
                    s.last_error.clear();
                    if !r.conflicts.is_empty() {
                        self.status = format!("S3: changed on both sides, the other version kept as {}", r.conflicts.join(", "));
                    } else if asked {
                        self.status = format!("S3: synced ({} sent, {} received, {} deleted)", r.sent, r.received, r.deleted);
                    }
                }
            }
        }
    }
}
