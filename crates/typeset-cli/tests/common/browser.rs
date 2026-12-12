//! Pages in a real browser, for tests that run scripts.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::Receiver;
use std::time::Duration;

/// Chromium or Chrome. Without one the test does nothing, except on CI.
#[allow(clippy::print_stderr)] // says why
pub fn find() -> Option<PathBuf> {
    let found = in_path();
    if found.is_none() {
        assert!(
            std::env::var_os("CI").is_none(),
            "no Chromium or Chrome found"
        );
        eprintln!("skipped: no Chromium or Chrome found");
    }
    found
}

/// Opens the page `path` of the site in `root` and gives what its scripts
/// `POST` to `/log`. In real time, unlike [`dom`]: the page is drawn, so
/// scrolling works.
#[allow(dead_code)] // each test file uses its own part of this module
pub fn log(browser: &Path, root: PathBuf, path: &str) -> String {
    let (address, posted) = serve_and_listen(root);
    let _open = open(browser, &format!("http://{address}{path}"));
    posted
        .recv_timeout(Duration::from_secs(60))
        .expect("the page was not used to the end")
}

/// A page open in the browser; closed when dropped.
pub struct Open {
    child: std::process::Child,
    _profile: tempfile::TempDir,
}

impl Drop for Open {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Opens `url`, in real time.
pub fn open(browser: &Path, url: &str) -> Open {
    let profile = tempfile::tempdir().unwrap();
    let child = command(browser, profile.path())
        .args(["--remote-debugging-port=0"])
        .arg(url)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    Open {
        child,
        _profile: profile,
    }
}

fn command(browser: &Path, profile: &Path) -> Command {
    let mut command = Command::new(browser);
    command
        .args([
            "--headless",
            "--disable-gpu",
            "--no-sandbox",
            "--no-first-run",
        ])
        .arg(format!("--user-data-dir={}", profile.display()));
    command
}

/// The page's DOM after its scripts ran.
#[allow(dead_code)]
pub fn dom(browser: &Path, url: &str) -> String {
    let profile = tempfile::tempdir().unwrap();
    let out = command(browser, profile.path())
        .args(["--virtual-time-budget=5000", "--dump-dom"])
        .arg(url)
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn in_path() -> Option<PathBuf> {
    let names = [
        "chromium",
        "chromium-browser",
        "google-chrome",
        "google-chrome-stable",
    ];
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .flat_map(|dir| names.map(|name| dir.join(name)))
        .find(|candidate| candidate.is_file())
}

/// The `Content-Security-Policy` header of `deploy/Caddyfile`.
fn csp() -> String {
    let caddyfile = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../deploy/Caddyfile");
    let caddyfile = fs::read_to_string(caddyfile).unwrap();
    let line = caddyfile
        .lines()
        .find_map(|line| line.trim().strip_prefix("Content-Security-Policy "))
        .expect("no Content-Security-Policy in deploy/Caddyfile");
    line.trim_matches('"').to_owned()
}

/// Serves `root` on a free local port, every response with the
/// `Content-Security-Policy` of `deploy/Caddyfile`, for as long as the test
/// runs.
#[allow(dead_code)]
pub fn serve(root: PathBuf) -> std::net::SocketAddr {
    serve_and_listen(root).0
}

/// [`serve`], and what is `POST`ed to `/log`.
#[allow(dead_code)]
pub fn serve_and_listen(root: PathBuf) -> (std::net::SocketAddr, Receiver<String>) {
    let (send, posted) = std::sync::mpsc::channel();
    let csp = csp();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut request = String::new();
            let mut reader = BufReader::new(&stream);
            if reader.read_line(&mut request).is_err() {
                continue;
            }
            if request.starts_with("POST /log ") {
                let mut length = 0;
                let mut line = String::new();
                while reader.read_line(&mut line).is_ok_and(|read| read > 2) {
                    let lower = line.to_ascii_lowercase();
                    if let Some(value) = lower.strip_prefix("content-length:") {
                        length = value.trim().parse().unwrap();
                    }
                    line.clear();
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                let _ = send.send(String::from_utf8(body).unwrap());
            }
            let target = request.split(' ').nth(1).unwrap_or("/");
            let target = target.split('?').next().unwrap_or("/");
            let mut path = root.join(target.trim_start_matches('/'));
            if path.is_dir() {
                path = path.join("index.html");
            }
            let (status, body) = match fs::read(&path) {
                Ok(body) => ("200 OK", body),
                Err(_) => ("404 Not Found", Vec::new()),
            };
            let kind = match path.extension().and_then(|ext| ext.to_str()) {
                Some("html") => "text/html; charset=utf-8",
                Some("js") => "text/javascript",
                Some("css") => "text/css",
                Some("svg") => "image/svg+xml",
                Some("json") => "application/json",
                Some("wasm") => "application/wasm",
                _ => "application/octet-stream",
            };
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\
                 Content-Security-Policy: {csp}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&body);
        }
    });
    (address, posted)
}
