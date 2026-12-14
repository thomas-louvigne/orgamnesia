//! The sync against a small S3 server in memory (list, get, conditional put,
//! delete), between two folders standing for two machines.

use super::*;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

type Store = Arc<Mutex<HashMap<String, (Vec<u8>, u32)>>>;

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap());
            i += 3;
        } else {
            out.push(if b[i] == b'+' { b' ' } else { b[i] });
            i += 1;
        }
    }
    String::from_utf8(out).unwrap()
}

/// A server (path style, as for MinIO) for the bucket `b`, on a free port: its address and its objects.
fn server() -> (String, Store) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let store: Store = Arc::default();
    let objects = store.clone();
    std::thread::spawn(move || for stream in listener.incoming().flatten() {
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let mut parts = line.split_whitespace();
        let (method, target) = (parts.next().unwrap_or("").to_string(), parts.next().unwrap_or("").to_string());
        let mut headers = HashMap::new();
        loop {
            let mut h = String::new();
            reader.read_line(&mut h).unwrap();
            if h.trim().is_empty() { break; }
            if let Some((k, v)) = h.split_once(':') { headers.insert(k.trim().to_lowercase(), v.trim().to_string()); }
        }
        let mut body = vec![0; headers.get("content-length").map_or(0, |l| l.parse().unwrap())];
        reader.read_exact(&mut body).unwrap();
        let (path, query) = target.split_once('?').unwrap_or((&target, ""));
        let key = decode(path.trim_start_matches("/b").trim_start_matches('/'));
        let mut o = objects.lock().unwrap();
        let etag = |k: &str, o: &HashMap<String, (Vec<u8>, u32)>| o.get(k).map(|(_, n)| format!("\"{n}\""));
        let (status, head, out): (u16, String, Vec<u8>) = match method.as_str() {
            "GET" if key.is_empty() => {
                let prefix = query.split('&').find_map(|q| q.strip_prefix("prefix=")).map(decode).unwrap_or_default();
                let items: String = o.iter().filter(|(k, _)| k.starts_with(&prefix))
                    .map(|(k, (_, n))| format!("<Contents><Key>{k}</Key><ETag>\"{n}\"</ETag><Size>1</Size><LastModified>2026-12-14T10:00:00.000Z</LastModified></Contents>")).collect();
                (200, String::new(), format!("<ListBucketResult xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\"><IsTruncated>false</IsTruncated>{items}</ListBucketResult>").into_bytes())
            }
            "GET" => match o.get(&key) {
                Some((bytes, _)) => (200, format!("ETag: {}\r\nLast-Modified: Mon, 14 Dec 2026 10:00:00 GMT\r\n", etag(&key, &o).unwrap()), bytes.clone()),
                None => (404, String::new(), b"<Error><Message>NoSuchKey</Message></Error>".to_vec()),
            },
            "PUT" => {
                let now = etag(&key, &o);
                let refused = match (headers.get("if-match"), headers.get("if-none-match")) {
                    (Some(m), _) => now.as_deref() != Some(m.as_str()),
                    (_, Some(_)) => now.is_some(),
                    _ => false,
                };
                if refused { (412, String::new(), Vec::new()) } else {
                    let n = o.values().map(|(_, n)| *n).max().unwrap_or(0) + 1;
                    o.insert(key.clone(), (body, n));
                    (200, format!("ETag: \"{n}\"\r\n"), Vec::new())
                }
            }
            "DELETE" => { o.remove(&key); (204, String::new(), Vec::new()) }
            _ => (400, String::new(), Vec::new()),
        };
        drop(o);
        let mut s = stream;
        let _ = write!(s, "HTTP/1.1 {status} X\r\n{head}Content-Length: {}\r\nConnection: close\r\n\r\n", out.len());
        let _ = s.write_all(&out);
    });
    (url, store)
}

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("orgamnesia-s3-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("pages")).unwrap();
    d
}

fn read(d: &Path, p: &str) -> String { std::fs::read_to_string(d.join(p)).unwrap_or_default() }

#[test]
fn two_machines() {
    let (url, store) = server();
    let cfg = S3 { enabled: true, endpoint: url, region: "x".into(), bucket: "b".into(), prefix: "p".into(),
        access_key: "k".into(), secret_key: "s".into(), minutes: 0 };
    let (a, b) = (folder("a"), folder("b"));
    std::fs::write(a.join("pages/My note.org"), "* A\n").unwrap();
    std::fs::write(a.join("pages/Old.org"), "* Old\n").unwrap();
    std::fs::write(a.join("pages/C# 100%.org"), "* C#\n").unwrap();
    std::fs::create_dir_all(a.join(".git")).unwrap();
    std::fs::write(a.join(".git/HEAD"), "x").unwrap();
    assert_eq!(sync(&a, &cfg).unwrap().sent, 3, "the hidden folders are not sent");
    assert!(store.lock().unwrap().contains_key("p/pages/My note.org"));
    assert!(store.lock().unwrap().contains_key("p/pages/C# 100%.org"), "the names kept as they are");
    assert_eq!(sync(&b, &cfg).unwrap().received, 3);
    assert_eq!(read(&b, "pages/My note.org"), "* A\n");
    assert!(sync(&b, &cfg).unwrap().is_empty(), "nothing more to do");

    // Edited and deleted on a, seen on b; the page deleted goes to b's trash
    std::fs::write(a.join("pages/My note.org"), "* A, edited\n").unwrap();
    std::fs::remove_file(a.join("pages/Old.org")).unwrap();
    let r = sync(&a, &cfg).unwrap();
    assert_eq!((r.sent, r.deleted), (1, 1));
    let r = sync(&b, &cfg).unwrap();
    assert_eq!((r.received, r.deleted), (1, 1));
    assert_eq!(read(&b, "pages/My note.org"), "* A, edited\n");
    assert!(!b.join("pages/Old.org").exists() && b.join(".trash").exists());

    // Edited on both: b keeps its text, a copy holds a's, both end on each side
    std::fs::write(a.join("pages/My note.org"), "* from a\n").unwrap();
    sync(&a, &cfg).unwrap();
    std::fs::write(b.join("pages/My note.org"), "* from b, longer\n").unwrap();
    let r = sync(&b, &cfg).unwrap();
    assert_eq!(r.conflicts.len(), 1);
    let copy = &r.conflicts[0];
    assert_eq!(read(&b, copy), "* from a\n");
    assert_eq!(read(&b, "pages/My note.org"), "* from b, longer\n");
    sync(&b, &cfg).unwrap();
    sync(&a, &cfg).unwrap();
    assert_eq!(read(&a, "pages/My note.org"), "* from b, longer\n");
    assert_eq!(read(&a, copy), "* from a\n");

    // The bucket emptied: nothing deleted here
    store.lock().unwrap().clear();
    assert!(sync(&a, &cfg).is_err());
    assert!(a.join("pages/My note.org").exists());
    for d in [a, b] { std::fs::remove_dir_all(d).unwrap(); }
}
