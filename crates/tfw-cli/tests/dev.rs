//! `tfw dev` end to end: serving, live reload and keeping the last good
//! version.

mod common;

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use common::{Server, wait_for_event};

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

#[test]
fn the_search_index_follows_without_holding_the_reload() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("site.toml"),
        "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/\"\n",
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("content")).unwrap();
    fs::write(dir.path().join("content/index.typ"), "Home").unwrap();
    fs::write(dir.path().join("content/a.typ"), "First words").unwrap();

    let server = Server::start(dir.path());
    let entry = "/pagefind/pagefind-entry.json";
    let (status, before) = server.get(entry);
    assert_eq!(status, 200, "{before}");

    let mut events = server.events();
    std::thread::sleep(Duration::from_millis(200));
    fs::write(dir.path().join("content/a.typ"), "Other words").unwrap();
    wait_for_event(&mut events, "reload");
    assert!(server.get("/a/").1.contains("<p>Other words</p>"));
    // The new index replaces the last one soon after.
    let started = Instant::now();
    while server.get(entry).1 == before {
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "the search index was not replaced"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(server.get("/pagefind/pagefind-component-ui.js").0, 200);
}

#[test]
fn a_stylesheet_change_swaps_the_styles_without_a_reload() {
    let dir = tempfile::tempdir().unwrap();
    let write = |path: &str, text: &str| {
        let path = dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    write(
        "site.toml",
        "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/\"\n",
    );
    write(
        "templates/base.html",
        "<!DOCTYPE html>\n<html><head><link rel=\"stylesheet\" href=\"{{ asset('main.css') }}\">\
         </head><body>{% block main %}{% endblock %}</body></html>\n",
    );
    write("assets/main.css", "p { margin: 3px; }\n");
    write("content/index.typ", "Home");

    let server = Server::start(dir.path());
    let before = server.get("/").1;
    let mut events = server.events();
    std::thread::sleep(Duration::from_millis(200));
    write("assets/main.css", "p { margin: 7px; }\n");
    wait_for_event(&mut events, "css");
    let after = server.get("/").1;
    assert_ne!(before, after, "the page loads the new stylesheet");
    let href = after
        .split("href=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    assert!(server.get(href).1.contains("7px"), "{href}");

    // Anything else still reloads.
    let mut events = server.events();
    std::thread::sleep(Duration::from_millis(200));
    write("content/index.typ", "Home again");
    wait_for_event(&mut events, "reload");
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
