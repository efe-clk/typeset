//! Helpers shared by the tests that run `typeset dev` and `typeset preview`.

// Each test binary uses only some of them.
#![allow(dead_code)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// The server; killed when dropped.
pub struct Server {
    child: Child,
    address: String,
    /// The URL it printed.
    link: String,
    lines: mpsc::Receiver<String>,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Server {
    /// `typeset dev` for the site at `root`.
    pub fn start(root: &Path) -> Self {
        Self::spawn(
            &["dev", "--offline", "--drafts", "--port", "0", "--root"],
            root,
            "serving the site at",
        )
    }

    /// `typeset admin` for the site at `root`, and the link to the panel.
    pub fn admin(root: &Path) -> (Self, String) {
        let args = ["admin", "--offline", "--no-open", "--port", "0"];
        let args = [&args[..], &["--site-port", "0", "--root"]].concat();
        let server = Self::spawn(&args, root, "the panel is at");
        let link = server.link.clone();
        server.wait_for("serving the site at");
        (server, link)
    }

    /// `typeset preview` of the built site at `root`.
    pub fn preview(root: &Path) -> Self {
        Self::spawn(&["preview", "--port", "0", "--root"], root, "serving")
    }

    /// Runs `typeset <args> <root>` and waits for the line with `ready` and the
    /// server's URL.
    fn spawn(args: &[&str], root: &Path, ready: &str) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_typeset"))
            .args(args)
            .arg(root)
            .env("NO_COLOR", "1")
            .env_remove("TYPESET_ENV")
            .env_remove("TYPESET_ENV")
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
            link: String::new(),
            lines,
        };
        let line = server.wait_for(ready);
        let url = line
            .split_whitespace()
            .find(|word| word.starts_with("http://"))
            .unwrap();
        let address = url.trim_start_matches("http://");
        server.address = address.split('/').next().unwrap().to_owned();
        server.link = url.to_owned();
        server
    }

    /// Waits for a line of output containing `text`.
    pub fn wait_for(&self, text: &str) -> String {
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

    /// `host:port`.
    pub fn address(&self) -> &str {
        &self.address
    }

    /// Presses Ctrl+C; whether the server stopped within `wait`.
    pub fn interrupt(&mut self, wait: Duration) -> bool {
        let pid = self.child.id().to_string();
        let sent = Command::new("kill").args(["-INT", &pid]).status().unwrap();
        assert!(sent.success());
        let deadline = Instant::now() + wait;
        while Instant::now() < deadline {
            if self.child.try_wait().unwrap().is_some() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    /// Waits until the server has printed nothing for `quiet`.
    pub fn wait_until_quiet(&self, quiet: Duration) {
        let deadline = Instant::now() + Duration::from_secs(120);
        while self.lines.recv_timeout(quiet).is_ok() {
            assert!(Instant::now() < deadline, "the server never got quiet");
        }
    }

    /// `GET path`: the status code and body.
    pub fn get(&self, path: &str) -> (u16, String) {
        let (status, _, body) = self.request(path);
        (status, body)
    }

    /// `GET path`: the status code, the header lines and the body.
    pub fn request(&self, path: &str) -> (u16, String, String) {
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
        let (head, body) = response.split_once("\r\n\r\n").unwrap_or((&response, ""));
        (status, head.to_owned(), body.to_owned())
    }

    /// Subscribes to the live reload events.
    pub fn events(&self) -> TcpStream {
        let mut stream = TcpStream::connect(&self.address).unwrap();
        write!(
            stream,
            "GET /__typeset/events HTTP/1.1\r\nHost: {}\r\n\r\n",
            self.address
        )
        .unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(30)))
            .unwrap();
        stream
    }
}

/// Reads from the event stream until an event named `name`; returns its data,
/// which it must have.
pub fn wait_for_event(stream: &mut TcpStream, name: &str) -> String {
    let mut received = String::new();
    let mut buffer = [0; 4096];
    let marker = format!("event: {name}\n");
    loop {
        if let Some(start) = received.find(&marker) {
            // An event ends with an empty line.
            if let Some(end) = received[start..].find("\n\n") {
                let block = &received[start..start + end];
                // Browsers drop an event without data (`EventSource`).
                return block
                    .lines()
                    .find_map(|line| line.strip_prefix("data: "))
                    .unwrap_or_else(|| panic!("`{name}` has no data, browsers drop it"))
                    .to_owned();
            }
        }
        let read = stream.read(&mut buffer).expect("the event in time");
        assert!(read > 0, "the event stream closed: {received}");
        received.push_str(&String::from_utf8_lossy(&buffer[..read]));
    }
}
