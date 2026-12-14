//! The S3 extension's action and what its sync tells, in the status line.

use super::*;

#[test]
fn s3_sync_said_in_the_status_line() {
    let (dir, mut app) = app_on("s3", &[("Note", "* Note\n")]);
    app.run_action("s3_sync");
    assert!(app.status.contains("off or not set up"), "{}", app.status);
    // Set up, on a service that answers nothing: the failure is told
    app.prefs.s3 = orgamnesia_core::s3::S3 { enabled: true, endpoint: "http://127.0.0.1:1".into(), region: "x".into(),
        bucket: "b".into(), access_key: "k".into(), secret_key: "s".into(), ..Default::default() };
    app.start_s3();
    let start = std::time::Instant::now();
    while !app.status.starts_with("S3 sync failed") {
        assert!(start.elapsed().as_secs() < 60, "no outcome: {}", app.status);
        std::thread::sleep(std::time::Duration::from_millis(50));
        app.s3_outcomes();
    }
    std::fs::remove_dir_all(dir).unwrap();
}
