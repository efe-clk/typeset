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
use typeset_site::config::Override;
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
        let options = |profile: &str, dev, overrides: &[&str]| SiteOptions {
            config: LoadOptions {
                default_profile: profile.into(),
                overrides: overrides
                    .iter()
                    .map(|key| Override::new("test", *key, true))
                    .collect(),
                ..LoadOptions::default()
            },
            offline: true,
            dev,
            ..SiteOptions::default()
        };
        let all = ["build.drafts", "build.future"];
        let server = DevServer::bind(DevOptions {
            root: dir.path().to_owned(),
            site: options("development", true, &all),
            address: local,
        })
        .unwrap();
        let admin = Admin::bind(server, options("production", false, &[]), local).unwrap();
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
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer).unwrap();
        let answer = String::from_utf8_lossy(&answer);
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

    /// What the first screen shows, once `is_so` of it.
    fn overview(&self, is_so: impl Fn(&Value) -> bool) -> Value {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            let seen = self.api("GET", "overview", &Value::Null).json();
            if is_so(&seen) {
                return seen;
            }
            assert!(Instant::now() < deadline, "{seen:#}");
            std::thread::sleep(Duration::from_millis(50));
        }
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
    assert_eq!(status["build"]["served"], true);
    let first = &status["build"]["builds"][0];
    // With the 404 page typeset makes.
    assert_eq!((&first["pages"], &first["rebuilt"]), (&json!(2), &json!(2)));
    assert_eq!(
        (&first["changes"], &first["succeeded"]),
        (&json!(0), &json!(true))
    );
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
    assert_eq!(failed["builds"][0]["changed"], json!(["content/index.typ"]));
    assert_eq!(failed["builds"][0]["succeeded"], false);
    // The version before is still there.
    assert_eq!(failed["served"], true);
    let found = &panel.api("GET", "overview", &Value::Null).json()["findings"][0];
    assert_eq!(found["message"], "expected expression");
    assert_eq!(found["places"][0]["file"], "content/index.typ");

    // The panel's own, without the file it was written as.
    let base = panel.open("content/index.typ").json()["hash"].clone();
    let saved = panel.save("content/index.typ", "Fixed", base.as_str());
    assert_eq!(saved.status, 200);
    assert_eq!(events.next().1, json!(["content/index.typ"]));
    assert_eq!(events.next().1["state"], "building");
    let ready = events.next().1;
    assert_eq!(ready["state"], "ready");
    let last = &ready["builds"][0];
    assert_eq!((&last["pages"], &last["rebuilt"]), (&json!(2), &json!(1)));
}

#[test]
fn the_first_screen_knows_the_pages_and_what_to_correct() {
    let panel = Panel::start(&[
        ("content/notes/_collection.toml", "title = \"Notes\"\n"),
        (
            "content/notes/a.typ",
            "#metadata((title: \"A\", date: datetime(year: 2026, month: 1, day: 2)))<frontmatter>\n\
             One two three #link(\"/gone/\")[four]",
        ),
        (
            "content/notes/bad.typ",
            "#metadata((title: \"Bad\"))<frontmatter>\n#let x =",
        ),
        (
            "content/notes/draft.typ",
            "#metadata((title: \"Draft\", draft: true, summary: \"S\"))<frontmatter>\n\
             #image(\"../dot.svg\")",
        ),
        (
            "content/notes/later.typ",
            "#metadata((title: \"Later\", date: datetime(year: 2999, month: 1, day: 2)))<frontmatter>\nx",
        ),
        (
            "content/dot.svg",
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"8\" height=\"8\"/>",
        ),
    ]);
    let seen = panel.overview(Value::is_object);
    assert_eq!(seen["title"], "T");
    assert_eq!(seen["base_url"], "https://example.com/");
    assert_eq!(seen["unreadable"], false);
    assert_eq!(
        seen["collections"],
        json!([{ "name": "notes", "lang": "en", "title": "Notes", "url": "/notes/" }])
    );
    assert_eq!(
        seen["folders"],
        json!([
            { "collection": null, "lang": "en", "path": "content", "suffix": "" },
            { "collection": "notes", "lang": "en", "path": "content/notes", "suffix": "" },
        ])
    );
    let pages = seen["pages"].as_array().unwrap();
    let look = |page: &Value| {
        let is = |name: &str| page[name].as_bool().unwrap();
        (
            page["url"].as_str().unwrap().to_owned(),
            page["title"].as_str().map(str::to_owned),
            [is("draft"), is("later"), is("failed"), is("has_summary")],
        )
    };
    let page =
        |url: &str, title: Option<&str>, looks| (url.into(), title.map(str::to_owned), looks);
    assert_eq!(
        pages.iter().map(look).collect::<Vec<_>>(),
        [
            page("/", None, [false, false, false, false]),
            page("/notes/a/", Some("A"), [false, false, false, false]),
            page("/notes/bad/", Some("Bad"), [false, false, true, true]),
            page("/notes/draft/", Some("Draft"), [true, false, false, true]),
            page("/notes/later/", Some("Later"), [false, true, false, false]),
        ]
    );
    assert_eq!(pages[1]["path"], "content/notes/a.typ");
    assert_eq!(pages[1]["words"], 4);
    assert_eq!(pages[2]["collection"], "notes");
    assert!(pages[3]["modified"].is_u64());

    let findings = seen["findings"].as_array().unwrap();
    let find = |kind: &str| findings.iter().find(|it| it["kind"] == kind).unwrap();
    assert_eq!(findings.len(), 3, "{findings:#?}");
    assert_eq!(find("failed")["pages"], json!(["/notes/bad/"]));
    let broken = find("broken_link");
    assert_eq!(broken["severity"], "error");
    assert_eq!(broken["target"], "/gone/");
    assert_eq!(broken["pages"], json!(["/notes/a/"]));
    let place = &broken["places"][0];
    assert_eq!(place["file"], "content/notes/a.typ");
    assert_eq!((&place["line"], &place["column"]), (&json!(2), &json!(21)));
    let alt = find("image_alt");
    assert_eq!(alt["severity"], "warning");
    assert_eq!(alt["written"], "../dot.svg");
    assert_eq!(alt["image"], "content/dot.svg");

    // Corrected where they are written, and undone.
    let correct = |edits: Value| panel.api("POST", "edits", &json!({ "edits": edits }));
    let corrected = correct(json!([
        { "kind": "text", "path": "content/notes/a.typ", "from": "/gone/", "to": "/notes/draft/" },
        { "kind": "alt", "path": "content/notes/draft.typ", "image": "../dot.svg",
          "line": alt["places"][0]["line"], "column": alt["places"][0]["column"],
          "value": "A dot" },
    ]));
    assert_eq!(corrected.status, 200, "{}", corrected.body);
    assert!(
        panel
            .read("content/notes/draft.typ")
            .contains("alt: \"A dot\"")
    );
    let left = |seen: &Value| seen["findings"].as_array().unwrap().len();
    panel.overview(|seen| left(seen) == 1);
    let again = correct(json!([
        { "kind": "text", "path": "content/notes/a.typ", "from": "/gone/", "to": "/" },
    ]));
    assert_eq!(again.error(), (409, "not_there".into()));

    // What only the published site has: no drafts.
    assert_eq!(panel.overview(|_| true)["checked"], Value::Null);
    assert_eq!(panel.api("POST", "check", &Value::Null).status, 200);
    let checked = panel.overview(|_| true)["checked"].clone();
    assert_eq!(
        checked["findings"].as_array().unwrap().len(),
        1,
        "{checked:#}"
    );
    assert_eq!(checked["findings"][0]["target"], "/notes/draft/");
    // Until its page changes.
    let files = corrected.json()["files"].clone();
    let (path, hash) = (files[0]["path"].as_str(), files[0]["hash"].as_str());
    let undone = panel.save(path.unwrap(), files[0]["before"].as_str().unwrap(), hash);
    assert_eq!(undone.status, 200, "{}", undone.body);
    let seen = panel.overview(|seen| left(seen) == 2);
    assert_eq!(seen["checked"]["findings"], json!([]));
}

#[test]
fn new_pages_are_drafts_beside_the_others() {
    let panel = Panel::start(&[("content/notes/_collection.toml", "")]);
    let make = |path: &str| {
        let page = json!({ "title": " Bir \"yazı\" ", "path": path });
        panel.api("POST", "pages", &page)
    };
    let made = make("content/notes/bir-yazi.typ");
    assert_eq!(made.status, 200, "{}", made.body);
    let text = panel.read("content/notes/bir-yazi.typ");
    assert!(text.contains("title: \"Bir \\\"yazı\\\"\""), "{text}");
    assert!(text.contains("draft: true"), "{text}");
    assert_eq!(
        make("content/notes/bir-yazi.typ").error(),
        (409, "conflict".into())
    );
    for path in [
        "static/a.typ",
        "content/a.txt",
        "content/.typ",
        "content/notes",
    ] {
        assert_eq!(make(path).error(), (422, "invalid".into()), "{path}");
    }
    assert_eq!(make("content/../a.typ").error(), (403, "closed".into()));

    // Undone, unless it was written to.
    let delete = |base: &str| {
        let body = json!({ "base": base });
        panel.api("DELETE", "files/content/notes/bir-yazi.typ", &body)
    };
    assert_eq!(delete(&"0".repeat(64)).error(), (409, "conflict".into()));
    assert_eq!(delete(made.json()["hash"].as_str().unwrap()).status, 200);
    assert!(!panel.root().join("content/notes/bir-yazi.typ").exists());
    assert!(panel.root().join("content/notes/_collection.toml").exists());
}

#[test]
fn pictures_have_small_copies() {
    let panel = Panel::start(&[("static/a.svg", "<svg/>")]);
    let photo = include_bytes!("../../../examples/showcase/content/rehber/manzara.jpg");
    fs::write(panel.root().join("content/photo.jpg"), photo).unwrap();
    let ask = |path: &str| panel.api("GET", &format!("thumbnail/{path}"), &Value::Null);
    let small = ask("content/photo.jpg");
    assert_eq!(small.status, 200);
    assert_eq!(small.header("content-type"), Some("image/jpeg"));
    let length: usize = small.header("content-length").unwrap().parse().unwrap();
    assert!(length < photo.len() / 2, "{length}");
    // One that a browser shows at any size; no script runs in it.
    let drawing = ask("static/a.svg");
    assert_eq!(drawing.body, "<svg/>");
    let policy = drawing.header("content-security-policy").unwrap();
    assert!(policy.starts_with("default-src 'none';"), "{policy}");
    assert!(policy.ends_with("sandbox"), "{policy}");

    assert_eq!(
        ask("content/index.typ").error(),
        (415, "not_picture".into())
    );
    assert_eq!(ask("content/no.png").error(), (404, "missing".into()));
    assert_eq!(ask("../a.png").error(), (403, "closed".into()));
}

#[test]
fn the_panel_looks_as_it_was_chosen() {
    let panel = Panel::start(&[]);
    let root = |accepted: &str| {
        let headers = [
            ("Host", panel.host.as_str()),
            ("Cookie", &panel.cookie),
            ("Accept-Language", accepted),
        ];
        let page = panel.send("GET", "/", &headers, "").body;
        page.lines().nth(1).unwrap().to_owned()
    };
    assert_eq!(root("tr-TR,tr;q=0.9,en;q=0.8"), "<html lang=\"tr\">");
    let chosen = json!({ "lang": "en", "theme": "dark", "letters": false });
    assert_eq!(panel.api("PUT", "preferences", &chosen).status, 200);
    assert_eq!(
        root("tr"),
        "<html lang=\"en\" data-theme=\"dark\" data-letters=\"off\">"
    );
    let unknown = json!({ "theme": "pink" });
    let unknown = panel.api("PUT", "preferences", &unknown);
    assert_eq!(unknown.error(), (422, "invalid".into()));
    // No repository is nothing wrong.
    let git = panel.api("GET", "git", &Value::Null);
    assert_eq!((git.status, git.json()), (200, Value::Null));
}

#[test]
fn a_site_that_cannot_be_read_keeps_its_pages() {
    let panel = Panel::start(&[]);
    let settings = panel.open("site.toml").json();
    let base = settings["hash"].as_str();
    let broken = panel.save("site.toml", "title = ", base).json();
    let seen = panel.overview(|seen| seen["unreadable"] == true);
    assert_eq!(seen["title"], "T");
    assert_eq!(seen["pages"].as_array().unwrap().len(), 1);
    assert_eq!(seen["findings"][0]["places"][0]["file"], "site.toml");
    let status = panel.api("GET", "status", &Value::Null).json();
    assert_eq!(status["build"]["state"], "failed");
    let build = &status["build"]["builds"][0];
    assert_eq!(build["changed"], json!(["site.toml"]));

    let text = settings["text"].as_str().unwrap();
    let fixed = panel.save("site.toml", text, broken["hash"].as_str());
    assert_eq!(fixed.status, 200, "{}", fixed.body);
    panel.overview(|seen| seen["unreadable"] == false);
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
