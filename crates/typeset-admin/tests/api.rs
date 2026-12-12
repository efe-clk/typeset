//! The panel's addresses, asked over the network as a browser (or somebody
//! else) would.

use std::fs;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use typeset_admin::Admin;
use typeset_server::{DevOptions, DevServer, Event};
use typeset_site::{LoadOptions, SiteOptions};

/// A site with its panel running, for as long as the test does.
struct Panel {
    dir: tempfile::TempDir,
    /// `127.0.0.1:43210`.
    host: String,
    key: String,
    cookie: String,
    token: String,
}

struct Answer {
    status: u16,
    head: String,
    body: String,
}

impl Answer {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body)
            .unwrap_or_else(|err| panic!("{err}: {} {}", self.status, self.body))
    }

    fn error(&self) -> (u16, String) {
        let code = self.json()["error"]["code"].as_str().unwrap().to_owned();
        (self.status, code)
    }

    fn header(&self, name: &str) -> Option<&str> {
        self.head.lines().find_map(|line| {
            let (key, value) = line.split_once(": ")?;
            key.eq_ignore_ascii_case(name).then_some(value)
        })
    }
}

impl Panel {
    /// The panel of a small site, once that is built, and a session in it.
    fn start(files: &[(&str, &str)]) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let site = "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/\"\n";
        let basics = [("site.toml", site), ("content/index.typ", "Home")];
        for (path, text) in basics.iter().chain(files) {
            let path = dir.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let local = SocketAddr::from((Ipv4Addr::LOCALHOST, 0));
        let server = DevServer::bind(DevOptions {
            root: dir.path().to_owned(),
            site: SiteOptions {
                config: LoadOptions {
                    default_profile: "development".into(),
                    ..LoadOptions::default()
                },
                offline: true,
                dev: true,
                ..SiteOptions::default()
            },
            address: local,
        })
        .unwrap();
        let admin = Admin::bind(server, local).unwrap();
        let link = admin.link().to_owned();
        let (send, listening) = mpsc::channel();
        std::thread::spawn(move || {
            admin.run(Arc::new(move |event| {
                if matches!(event, Event::Listening(_)) {
                    let _ = send.send(());
                }
            }))
        });
        listening.recv_timeout(Duration::from_secs(60)).unwrap();

        let (host, key) = link
            .strip_prefix("http://")
            .and_then(|link| link.split_once("/?key="))
            .unwrap();
        let mut panel = Self {
            dir,
            host: host.to_owned(),
            key: key.to_owned(),
            cookie: String::new(),
            token: String::new(),
        };
        (panel.cookie, panel.token) = panel.session();
        panel
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.root().join(path)).unwrap()
    }

    /// Uses the link: a session's cookie and token.
    fn session(&self) -> (String, String) {
        let host = ("Host", self.host.as_str());
        let opened = self.send("GET", &format!("/?key={}", self.key), &[host], "");
        assert_eq!(opened.status, 303, "{}", opened.head);
        assert_eq!(opened.header("location"), Some("/"));
        let cookie = opened.header("set-cookie").unwrap();
        let cookie = cookie.split(';').next().unwrap().to_owned();
        let page = self.send("GET", "/", &[host, ("Cookie", &cookie)], "");
        assert_eq!(page.status, 200);
        let (_, token) = page
            .body
            .split_once("name=\"typeset-token\" content=\"")
            .unwrap();
        (cookie, token.split('"').next().unwrap().to_owned())
    }

    /// Any request, with just these headers.
    fn send(&self, method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> Answer {
        let mut stream = TcpStream::connect(&self.host).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(30)))
            .unwrap();
        let mut request = format!("{method} {path} HTTP/1.1\r\nConnection: close\r\n");
        for (name, value) in headers {
            request += &format!("{name}: {value}\r\n");
        }
        request += &format!("Content-Length: {}\r\n\r\n{body}", body.len());
        stream.write_all(request.as_bytes()).unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        let (head, body) = answer.split_once("\r\n\r\n").unwrap();
        Answer {
            status: head[9..12].parse().unwrap(),
            head: head.to_owned(),
            body: body.to_owned(),
        }
    }

    /// A request to the API as the interface sends it.
    fn api(&self, method: &str, path: &str, body: &Value) -> Answer {
        let origin = format!("http://{}", self.host);
        let headers = [
            ("Host", self.host.as_str()),
            ("Origin", &origin),
            ("Cookie", &self.cookie),
            ("X-Typeset-Token", &self.token),
            ("Content-Type", "application/json"),
            ("Sec-Fetch-Site", "same-origin"),
        ];
        let body = if body.is_null() {
            String::new()
        } else {
            body.to_string()
        };
        self.send(method, &format!("/api/v1/{path}"), &headers, &body)
    }

    fn open(&self, path: &str) -> Answer {
        self.api("GET", &format!("files/{path}"), &Value::Null)
    }

    fn save(&self, path: &str, text: &str, base: Option<&str>) -> Answer {
        let body = json!({ "text": text, "base": base });
        self.api("PUT", &format!("files/{path}"), &body)
    }
}

#[test]
fn only_the_link_opens_the_panel() {
    let panel = Panel::start(&[]);
    let host = ("Host", panel.host.as_str());

    let locked = panel.send("GET", "/", &[host], "");
    assert_eq!(locked.status, 401);
    assert!(locked.body.contains("typeset admin"), "{}", locked.body);
    assert!(!locked.body.contains("typeset-token"), "{}", locked.body);
    let wrong = format!("/?key={}", "0".repeat(64));
    let wrong = panel.send("GET", &wrong, &[host], "");
    assert_eq!((wrong.status, wrong.header("set-cookie")), (401, None));

    // With the session, every address is the interface.
    let cookie = ("Cookie", panel.cookie.as_str());
    for path in ["/", "/content/index.typ"] {
        let page = panel.send("GET", path, &[host, cookie], "");
        assert_eq!(page.status, 200);
        let policy = page.header("content-security-policy").unwrap();
        assert!(policy.starts_with("default-src 'none'; script-src 'self';"));
        assert!(policy.contains("frame-ancestors 'none'"), "{policy}");
        assert_eq!(page.header("x-frame-options"), Some("DENY"));
        assert_eq!(page.header("referrer-policy"), Some("no-referrer"));
        assert_eq!(page.header("cache-control"), Some("no-store"));
        // Its files are served.
        let (_, script) = page.body.split_once("type=\"module\" src=\"").unwrap();
        let script = script.split('"').next().unwrap();
        let script = panel.send("GET", script, &[host], "");
        assert_eq!(script.status, 200);
        let kind = script.header("content-type");
        assert_eq!(kind, Some("text/javascript; charset=utf-8"));
    }
    assert_eq!(panel.send("GET", "/assets/x.js", &[host], "").status, 404);

    // A page elsewhere whose name points here.
    let rebound = [("Host", "evil.example"), cookie];
    assert_eq!(
        panel.send("GET", "/", &rebound, "").error(),
        (421, "other_host".into())
    );
}

#[test]
fn the_api_is_only_for_the_interface() {
    let panel = Panel::start(&[]);
    let host = ("Host", panel.host.as_str());
    let cookie = ("Cookie", panel.cookie.as_str());
    let token = ("X-Typeset-Token", panel.token.as_str());
    let origin = format!("http://{}", panel.host);
    let origin = ("Origin", origin.as_str());
    let kind = ("Content-Type", "application/json");
    let error = |method: &str, headers: &[(&str, &str)]| {
        let body = json!({ "text": "Changed", "base": null }).to_string();
        let path = "/api/v1/files/content/new.typ";
        panel.send(method, path, headers, &body).error()
    };

    let no_session = (401, "no_session".to_owned());
    assert_eq!(error("GET", &[host]), no_session);
    assert_eq!(error("PUT", &[host, origin, token, kind]), no_session);
    // The site's own scripts: another port of this address.
    let site = ("Sec-Fetch-Site", "same-site");
    let forged = (403, "forged".to_owned());
    assert_eq!(error("GET", &[host, cookie, site]), forged);
    let there = ("Origin", "http://127.0.0.1:1");
    assert_eq!(error("PUT", &[host, cookie, there, token, kind]), forged);
    // A form or a script without the token.
    assert_eq!(error("PUT", &[host, cookie, origin, kind]), forged);
    assert_eq!(error("PUT", &[host, cookie, token, kind]), forged);
    assert!(!panel.root().join("content/new.typ").exists());

    // Another session's token is of no use here.
    let (_, other) = panel.session();
    let other = ("X-Typeset-Token", other.as_str());
    assert_eq!(error("PUT", &[host, cookie, origin, other, kind]), forged);

    let unknown = panel.api("GET", "nothing", &Value::Null);
    assert_eq!(unknown.error(), (404, "unknown".into()));
}

#[test]
fn files_are_saved_over_the_version_they_were_opened_as() {
    let panel = Panel::start(&[]);
    let page = panel.root().join("content/index.typ");
    fs::set_permissions(&page, fs::Permissions::from_mode(0o640)).unwrap();

    let opened = panel.open("content/index.typ");
    assert_eq!(opened.status, 200);
    let opened = opened.json();
    assert_eq!(opened["path"], "content/index.typ");
    assert_eq!(opened["text"], "Home");
    let first = opened["hash"].as_str().unwrap().to_owned();

    let saved = panel.save("content/index.typ", "Evim ğüşiöç\r\n", Some(&first));
    assert_eq!(saved.status, 200, "{}", saved.body);
    assert_eq!(panel.read("content/index.typ"), "Evim ğüşiöç\r\n");
    let mode = fs::metadata(&page).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o640);
    let second = saved.json()["hash"].as_str().unwrap().to_owned();
    assert_eq!(panel.open("content/index.typ").json()["hash"], *second);

    // Another editor was faster: the panel gets what is there now.
    fs::write(&page, "Elsewhere").unwrap();
    let late = panel.save("content/index.typ", "Mine", Some(&second));
    assert_eq!(late.error(), (409, "conflict".into()));
    let current = &late.json()["error"]["current"];
    assert_eq!(current["text"], "Elsewhere");
    assert_eq!(panel.read("content/index.typ"), "Elsewhere");
    let base = current["hash"].as_str().unwrap();
    assert_eq!(
        panel.save("content/index.typ", "Both", Some(base)).status,
        200
    );
    assert_eq!(panel.read("content/index.typ"), "Both");

    // Gone meanwhile.
    fs::remove_file(&page).unwrap();
    let late = panel.save("content/index.typ", "Mine", Some(base));
    assert_eq!(late.error(), (409, "conflict".into()));
    assert_eq!(late.json()["error"]["current"], Value::Null);

    // New files, with their folders; never over one that is there.
    let new = panel.save("content/haber/%C3%A7ay%20saati/index.typ", "A", None);
    assert_eq!(new.status, 200, "{}", new.body);
    assert_eq!(panel.read("content/haber/çay saati/index.typ"), "A");
    let again = panel.save("content/haber/%C3%A7ay%20saati/index.typ", "B", None);
    assert_eq!(again.error(), (409, "conflict".into()));
    assert_eq!(panel.read("content/haber/çay saati/index.typ"), "A");

    // Nothing else is left behind.
    let names = |path: &str| {
        let entries = fs::read_dir(panel.root().join(path)).unwrap();
        let mut names: Vec<_> = entries.map(|entry| entry.unwrap().file_name()).collect();
        names.sort();
        names
    };
    assert_eq!(names("content"), ["haber"]);
    assert_eq!(names("content/haber/çay saati"), ["index.typ"]);
}

#[test]
fn nothing_outside_the_sites_source_can_be_reached() {
    let outside = tempfile::tempdir().unwrap();
    let secret = outside.path().join("secret.typ");
    fs::write(&secret, "secret").unwrap();
    let panel = Panel::start(&[
        (".git/config", "secret"),
        (".typeset/admin/secrets.toml", "secret"),
        (".env", "secret"),
        ("node_modules/a/index.js", "secret"),
        ("dist/index.html", "secret"),
        ("themes/t/theme.toml", "name = \"t\"\n"),
        ("themes/t/.git/config", "secret"),
        ("static/.well-known/security.txt", "fine"),
    ]);
    let content = panel.root().join("content");
    symlink(&secret, content.join("link.typ")).unwrap();
    symlink(outside.path(), content.join("folder")).unwrap();
    symlink(content.join("index.typ"), content.join("inside.typ")).unwrap();
    let absolute = secret.to_str().unwrap().replace('/', "%2F");

    for path in [
        "../secret.typ",
        "..%2Fsecret.typ",
        "content/../../secret.typ",
        "content/%2E%2E/%2E%2E/secret.typ",
        "content/./index.typ",
        "content//index.typ",
        "content%5Cindex.typ",
        "content/index.typ%00.png",
        &absolute,
        ".git/config",
        ".GIT/config",
        "themes/t/.git/config",
        ".typeset/admin/secrets.toml",
        ".env",
        "node_modules/a/index.js",
        "dist/index.html",
        "content/link.typ",
        "content/folder/secret.typ",
        "content/inside.typ",
    ] {
        let read = panel.open(path);
        assert_eq!(read.error(), (403, "closed".into()), "{path}");
        let hash = blake3::hash(b"secret").to_hex();
        for base in [None, Some(hash.as_str())] {
            let saved = panel.save(path, "changed", base);
            assert_eq!(saved.error(), (403, "closed".into()), "{path}");
        }
    }
    assert_eq!(fs::read_to_string(&secret).unwrap(), "secret");
    assert_eq!(panel.read(".git/config"), "secret");
    // A new file in a folder that leads out.
    let saved = panel.save("content/folder/new.typ", "x", None);
    assert_eq!(saved.error(), (403, "closed".into()));
    assert!(!outside.path().join("new.typ").exists());

    let hidden = panel.open("static/.well-known/security.txt");
    assert_eq!(hidden.json()["text"], "fine");
}

#[test]
fn only_text_files_are_opened() {
    let panel = Panel::start(&[]);
    fs::write(panel.root().join("content/a.png"), b"\x89PNG\r\n\x1a\n\0").unwrap();
    let png = panel.open("content/a.png");
    assert_eq!(png.error(), (415, "not_text".into()));
    assert_eq!(panel.open("content").error(), (404, "missing".into()));
    assert_eq!(
        panel.open("content/no.typ").error(),
        (404, "missing".into())
    );
    let below_a_file = panel.save("content/index.typ/x.typ", "x", None);
    assert_eq!(below_a_file.error(), (404, "missing".into()));
    // Neither opening nor saving waits for the other end of a pipe.
    let pipe = panel.root().join("content/pipe.typ");
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    assert!(made.unwrap().success());
    assert_eq!(
        panel.open("content/pipe.typ").error(),
        (404, "missing".into())
    );

    fs::write(
        panel.root().join("content/long.typ"),
        "x".repeat(8 * 1024 * 1024 + 1),
    )
    .unwrap();
    let long = panel.open("content/long.typ");
    assert_eq!(long.error(), (413, "too_large".into()));
    let bad = panel.api("PUT", "files/content/a.typ", &json!({ "text": 1 }));
    assert_eq!(bad.error(), (422, "invalid".into()));
}

#[test]
fn the_panel_hears_of_changes_and_builds() {
    let panel = Panel::start(&[]);
    let status = panel.api("GET", "status", &Value::Null).json();
    assert_eq!(status["build"]["state"], "ready", "{status}");
    assert_eq!(status["build"]["pages"], 1);
    let site = status["site_url"].as_str().unwrap();
    assert!(site.starts_with("http://127.0.0.1:"), "{site}");
    assert_ne!(site, format!("http://{}/", panel.host));

    let mut stream = TcpStream::connect(&panel.host).unwrap();
    write!(
        stream,
        "GET /api/v1/events HTTP/1.1\r\nHost: {}\r\nCookie: {}\r\n\r\n",
        panel.host, panel.cookie
    )
    .unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(30)))
        .unwrap();
    let mut events = Events {
        stream,
        received: String::new(),
    };
    // How it is now, at once.
    let (name, now) = events.next();
    assert_eq!((name.as_str(), &now["state"]), ("build", &json!("ready")));

    // Somebody else's change is told before it is built.
    fs::write(panel.root().join("content/index.typ"), "#let x =").unwrap();
    let (name, changed) = events.next();
    assert_eq!(name, "changed");
    assert_eq!(changed, json!(["content/index.typ"]));
    assert_eq!(events.next().1["state"], "building");
    let (name, failed) = events.next();
    assert_eq!(
        (name.as_str(), &failed["state"]),
        ("build", &json!("failed"))
    );
    assert_eq!(failed["errors"][0]["message"], "expected expression");
    assert_eq!(failed["errors"][0]["location"]["file"], "content/index.typ");

    // The panel's own, without the file it was written as.
    let base = panel.open("content/index.typ").json()["hash"].clone();
    let saved = panel.save("content/index.typ", "Fixed", base.as_str());
    assert_eq!(saved.status, 200);
    assert_eq!(events.next().1, json!(["content/index.typ"]));
    assert_eq!(events.next().1["state"], "building");
    assert_eq!(events.next().1["state"], "ready");
}

struct Events {
    stream: TcpStream,
    received: String,
}

impl Events {
    /// The next event: its name and data.
    fn next(&mut self) -> (String, Value) {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            if let Some(start) = self.received.find("event: ")
                && let Some(length) = self.received[start..].find("\n\n")
            {
                let event = self.received[start..start + length].to_owned();
                self.received.drain(..start + length + 2);
                let line = |name: &str| event.lines().find_map(|line| line.strip_prefix(name));
                let data = serde_json::from_str(line("data: ").unwrap()).unwrap();
                return (line("event: ").unwrap().to_owned(), data);
            }
            assert!(Instant::now() < deadline, "no event: {}", self.received);
            let mut buffer = [0; 4096];
            let read = self.stream.read(&mut buffer).expect("an event in time");
            assert!(read > 0, "the events ended: {}", self.received);
            self.received += &String::from_utf8_lossy(&buffer[..read]);
        }
    }
}
