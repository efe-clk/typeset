//! `typeset check --external` against a small local server.

use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use typeset_site::external::ExternalOptions;
use typeset_site::{LoadOptions, Site, SiteOptions};

/// Serves a few answers; returns its address and the requests it got
/// (`HEAD /ok`, ...).
fn server() -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let requests = Arc::new(Mutex::new(Vec::new()));
    let seen = requests.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let seen = seen.clone();
            std::thread::spawn(move || {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                // Skip the headers.
                let mut header = String::new();
                while reader.read_line(&mut header).is_ok_and(|n| n > 2) {
                    header.clear();
                }
                let mut parts = line.split_whitespace();
                let (method, path) = (parts.next().unwrap(), parts.next().unwrap());
                seen.lock().unwrap().push(format!("{method} {path}"));
                let status = match (method, path) {
                    (_, "/ok") => "200 OK",
                    ("HEAD", "/no-head") => "405 Method Not Allowed",
                    (_, "/no-head") => "200 OK",
                    (_, "/moved") => "301 Moved Permanently\r\nLocation: /ok",
                    (_, "/robots") => "403 Forbidden",
                    _ => "404 Not Found",
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
            });
        }
    });
    (address, requests)
}

#[test]
fn broken_external_links_are_warnings_and_working_ones_are_remembered() {
    let (address, requests) = server();
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("site.toml"),
        "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com\"\n",
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("content")).unwrap();
    let link = |path: &str| format!("#link(\"http://{address}{path}\")[Link]\n");
    fs::write(
        dir.path().join("content/index.typ"),
        ["/ok", "/no-head", "/moved", "/robots", "/gone#part"]
            .map(link)
            .concat()
            + "#link(\"http://127.0.0.1:1/\")[Nobody]\n",
    )
    .unwrap();
    fs::write(dir.path().join("content/other.typ"), link("/gone")).unwrap();

    let options = SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        offline: true,
        now: Some(0),
        cache: true,
        ..SiteOptions::default()
    };
    let site = Site::load(dir.path(), &options).unwrap();
    let build = site.build();
    assert!(build.succeeded(), "{:#?}", build.errors);
    let check = || {
        let options = ExternalOptions {
            timeout: Duration::from_secs(5),
            parallel: 4,
        };
        site.check_external(&build.external_links, &options)
            .into_iter()
            .map(|warning| warning.message)
            .collect::<Vec<_>>()
    };

    let warnings = check();
    assert_eq!(warnings.len(), 2, "{warnings:#?}");
    assert_eq!(
        warnings[1],
        format!("external link `http://{address}/gone` answered 404 Not Found, on /, /other/")
    );
    assert!(
        warnings[0].starts_with("external link `http://127.0.0.1:1/` could not be reached ("),
        "{}",
        warnings[0]
    );
    let first: BTreeMap<String, usize> =
        requests
            .lock()
            .unwrap()
            .iter()
            .fold(BTreeMap::new(), |mut counts, request| {
                *counts.entry(request.clone()).or_default() += 1;
                counts
            });
    assert_eq!(first.get("HEAD /no-head"), Some(&1));
    assert_eq!(first.get("GET /no-head"), Some(&1));
    assert_eq!(first.get("GET /ok"), None);

    // Working links are not asked again; broken and unknown ones are.
    requests.lock().unwrap().clear();
    assert_eq!(check(), warnings);
    let mut second = requests.lock().unwrap().clone();
    second.sort();
    assert_eq!(
        second,
        ["GET /gone", "GET /robots", "HEAD /gone", "HEAD /robots"]
    );
}
