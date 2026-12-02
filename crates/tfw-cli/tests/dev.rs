//! `tfw dev` end to end: serving, live reload and keeping the last good
//! version.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// The server; killed when dropped.
struct Server {
    child: Child,
    address: String,
    lines: mpsc::Receiver<String>,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Server {
    fn start(root: &Path) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_tfw"))
            .args(["dev", "--offline", "--drafts", "--port", "0", "--root"])
            .arg(root)
            .env("NO_COLOR", "1")
            .env_remove("TFW_ENV")
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let stderr = child.stderr.take().unwrap();
        let (send, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines() {
                let Ok(line) = line else { break };
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        let mut server = Self {
            child,
            address: String::new(),
            lines,
        };
        let line = server.wait_for("serving the site at");
        let url = line.split_whitespace().nth(4).unwrap();
        server.address = url
            .trim_start_matches("http://")
            .trim_end_matches('/')
            .to_owned();
        server
    }

    /// Waits for a line of output containing `text`.
    fn wait_for(&self, text: &str) -> String {
        let deadline = Instant::now() + Duration::from_secs(60);
        while let Some(left) = deadline.checked_duration_since(Instant::now()) {
            match self.lines.recv_timeout(left) {
                Ok(line) if line.contains(text) => return line,
                Ok(_) => {}
                Err(_) => break,
            }
        }
        panic!("no output containing `{text}`");
    }

    /// `GET path`: the status code and body.
    fn get(&self, path: &str) -> (u16, String) {
        let mut stream = TcpStream::connect(&self.address).unwrap();
        write!(
            stream,
            "GET {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n",
            self.address
        )
        .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        let status = response[9..12].parse().unwrap();
        let body = response
            .split_once("\r\n\r\n")
            .map(|(_, body)| body.to_owned())
            .unwrap_or_default();
        (status, body)
    }

    /// Subscribes to the live reload events.
    fn events(&self) -> TcpStream {
        let mut stream = TcpStream::connect(&self.address).unwrap();
        write!(
            stream,
            "GET /__tfw/events HTTP/1.1\r\nHost: {}\r\n\r\n",
            self.address
        )
        .unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(30)))
            .unwrap();
        stream
    }
}

#[test]
fn serves_reloads_and_keeps_the_last_good_version() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("site.toml"),
        "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/blog/\"\n",
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("content/news")).unwrap();
    fs::write(dir.path().join("content/index.typ"), "First version").unwrap();
    fs::write(dir.path().join("content/news/a.typ"), "A").unwrap();
    let draft = "#metadata((draft: true))<frontmatter>\nDraft";
    fs::write(dir.path().join("content/draft.typ"), draft).unwrap();

    let server = Server::start(dir.path());
    let (status, home) = server.get("/");
    assert_eq!(status, 200);
    assert!(home.contains("<p>First version</p>"), "{home}");
    // Served at the server's own address, with the reload script.
    assert!(home.contains("<a href=\"/\">T</a>"), "{home}");
    assert!(
        home.contains("new EventSource(\"/__tfw/events\")"),
        "{home}"
    );
    // Drafts are shown with --drafts (or a profile with `build.drafts`).
    assert_eq!(server.get("/draft/").0, 200);
    assert_eq!(server.get("/draft").0, 301);
    assert_eq!(server.get("/missing/").0, 404);

    // A change rebuilds the site and reloads browsers.
    let mut events = server.events();
    std::thread::sleep(Duration::from_millis(200));
    fs::write(dir.path().join("content/index.typ"), "Second version").unwrap();
    wait_for_event(&mut events, "reload");
    server.wait_for("rebuilt after `content/index.typ` changed");
    assert!(server.get("/").1.contains("<p>Second version</p>"));

    // A broken page keeps the last good version and shows the errors.
    fs::write(dir.path().join("content/index.typ"), "#let x =").unwrap();
    let errors = wait_for_event(&mut events, "errors");
    assert!(
        errors.contains("\"message\":\"expected expression\""),
        "{errors}"
    );
    assert!(
        errors.contains("\"file\":\"content/index.typ\""),
        "{errors}"
    );
    server.wait_for("still serving the last good version");
    assert!(server.get("/").1.contains("<p>Second version</p>"));

    // A browser that connects now gets the errors at once.
    let mut late = server.events();
    assert!(wait_for_event(&mut late, "errors").contains("expected expression"));

    // Fixing the error reloads the page.
    fs::write(dir.path().join("content/index.typ"), "Third version").unwrap();
    wait_for_event(&mut late, "reload");
    assert!(server.get("/").1.contains("<p>Third version</p>"));
}

/// Reads from the event stream until an event named `name`; returns its data
/// (empty if it has none).
fn wait_for_event(stream: &mut TcpStream, name: &str) -> String {
    let mut received = String::new();
    let mut buffer = [0; 4096];
    let marker = format!("event: {name}\n");
    loop {
        if let Some(start) = received.find(&marker) {
            // An event ends with an empty line.
            if let Some(end) = received[start..].find("\n\n") {
                let block = &received[start..start + end];
                return block
                    .lines()
                    .find_map(|line| line.strip_prefix("data: "))
                    .unwrap_or_default()
                    .to_owned();
            }
        }
        let read = stream.read(&mut buffer).expect("the event in time");
        assert!(read > 0, "the event stream closed: {received}");
        received.push_str(&String::from_utf8_lossy(&buffer[..read]));
    }
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// The phase 4 target: from saving a page to the browser being told to
/// reload, p95 under 300 ms on the example blog. Timing depends on the
/// machine, so it runs only when asked:
/// `cargo test --release -p tfw-cli --test dev -- --ignored --nocapture`.
#[test]
#[ignore = "measures speed; run with --release -- --ignored"]
#[allow(clippy::print_stderr)] // the measurement is the point
fn save_to_reload_p95_is_under_300_ms() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("blog");
    copy(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/sites/blog"),
        &root,
    );
    let server = Server::start(&root);
    let page = root.join("content/hakkinda.typ");
    let original = fs::read_to_string(&page).unwrap();
    let mut events = server.events();
    std::thread::sleep(Duration::from_millis(300));

    let mut times = Vec::new();
    for round in 0..30 {
        let started = Instant::now();
        fs::write(&page, format!("{original}\nDeğişiklik {round}.\n")).unwrap();
        wait_for_event(&mut events, "reload");
        times.push(started.elapsed());
        // Let the watcher settle, as between two saves.
        std::thread::sleep(Duration::from_millis(250));
    }
    times.sort();
    let at = |q: f64| times[((times.len() as f64 * q).ceil() as usize - 1).min(times.len() - 1)];
    let (p50, p95) = (at(0.5), at(0.95));
    eprintln!(
        "save → reload: p50 {p50:?}, p95 {p95:?}, max {:?}",
        times.last().unwrap()
    );
    assert!(p95 < Duration::from_millis(300), "p95 {p95:?}");
}
