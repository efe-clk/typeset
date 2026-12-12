//! `typeset dev` end to end: serving, live reload and keeping the last good
//! version.

mod common;

use std::fs;
use std::path::Path;
use std::process::Command;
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
        home.contains("new EventSource(\"/__typeset/events\")"),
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
fn ctrl_c_stops_it_while_a_page_is_open() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("site.toml"),
        "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/\"\n",
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("content")).unwrap();
    fs::write(dir.path().join("content/index.typ"), "Home").unwrap();

    let mut server = Server::start(dir.path());
    // An open page listens to the events for as long as it is open.
    let _events = server.events();
    std::thread::sleep(Duration::from_millis(200));
    assert!(server.interrupt(Duration::from_secs(5)));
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

/// The pages of the quick saves test.
const PAGES: usize = 12;

/// 11.4: saves in quick succession, many while a build or a search index
/// is still being made, one of them breaking a page. Once it is quiet,
/// `typeset dev` serves what a clean build of the last sources gives: every
/// page, every text file and the search index.
#[test]
fn quick_saves_end_in_what_a_clean_build_gives() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("site");
    fs::create_dir_all(root.join("content")).unwrap();
    fs::create_dir_all(root.join("data")).unwrap();
    fs::create_dir_all(root.join("hooks")).unwrap();
    fs::write(root.join("data/note.toml"), "text = \"initial\"\n").unwrap();
    fs::write(root.join("hooks/label.txt"), "hook-0").unwrap();
    let hook = root.join("hooks/stamp.sh");
    fs::write(
        &hook,
        "#!/bin/sh\nset -e\ncat hooks/label.txt > \"$TYPESET_OUT/hook.txt\"\n",
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    }
    fs::write(
        root.join("site.toml"),
        "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/\"\n\n\
         [hooks]\npost_build = [\"hooks/stamp.sh\"]\n",
    )
    .unwrap();
    let page = |i: usize| root.join(format!("content/p{i}.typ"));
    fs::write(
        root.join("content/index.typ"),
        "#import \"@typeset/web:0.1.0\": data-file\nHome: #data-file(\"note\").text",
    )
    .unwrap();
    for i in 0..PAGES {
        fs::write(page(i), format!("= Page {i}\nFirst words of page {i}.")).unwrap();
    }
    let server = Server::start(&root);

    // A fixed sequence of pages, texts and pauses (0 to 150 ms).
    let mut seed: u32 = 11;
    let mut next = move |below: u32| {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (seed >> 16) % below
    };
    for round in 0..40 {
        let i = next(PAGES as u32) as usize;
        if round % 7 == 0 {
            fs::write(
                root.join("data/note.toml"),
                format!("text = \"round-{round}\"\n"),
            )
            .unwrap();
        } else if round % 11 == 0 {
            fs::write(root.join("hooks/label.txt"), format!("hook-{round}")).unwrap();
        } else {
            let text = if round == 25 {
                "= Broken\n#let x =".to_owned()
            } else {
                format!("= Page {i}\nRound {round}: words {}.", next(1000))
            };
            fs::write(page(i), text).unwrap();
        }
        std::thread::sleep(Duration::from_millis(u64::from(next(150))));
    }
    fs::write(root.join("data/note.toml"), "text = \"final-note\"\n").unwrap();
    fs::write(root.join("hooks/label.txt"), "hook-final").unwrap();
    for i in 0..PAGES {
        fs::write(page(i), format!("= Page {i}\nLast words of page {i}.")).unwrap();
        std::thread::sleep(Duration::from_millis(u64::from(next(40))));
    }
    // A last change while those may still be indexed: pages no build had,
    // so their index can only come from the background, not the cache.
    std::thread::sleep(Duration::from_millis(150));
    fs::write(page(0), "= Page 0\nThe very last words.").unwrap();
    server.wait_until_quiet(Duration::from_secs(2));

    // A clean build of the same sources, at the server's address.
    let out = Command::new(env!("CARGO_BIN_EXE_typeset"))
        .args([
            "build",
            "--offline",
            "--drafts",
            "--no-cache",
            "--env",
            "development",
        ])
        .args(["--base-url", &format!("http://{}/", server.address())])
        .args(["--out"])
        .arg(dir.path().join("dist"))
        .current_dir(&root)
        .env("NO_COLOR", "1")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let dist = dir.path().join("dist");

    // The search index is swapped in after the last reload.
    let entry = "/pagefind/pagefind-entry.json";
    let expected = fs::read_to_string(dist.join(&entry[1..])).unwrap();
    let started = Instant::now();
    while server.get(entry).1 != expected {
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "the search index is not the last sources' one"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    // And every page and text file is the clean build's.
    let mut checked = 0;
    let mut stack = vec![dist.clone()];
    while let Some(folder) = stack.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                if !path.ends_with("pagefind") {
                    stack.push(path);
                }
                continue;
            }
            let text = matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("html" | "xml" | "json" | "txt" | "css")
            );
            if !text {
                continue;
            }
            let url = format!(
                "/{}",
                path.strip_prefix(&dist)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/")
            );
            let (status, mut served) = server.get(&url);
            assert_eq!(status, 200, "{url}");
            // The live reload script is added as the page is served.
            if url.ends_with(".html")
                && let Some(start) = served.rfind("<script>")
            {
                let end = served[start..].find("</script>\n").unwrap();
                served.replace_range(start..start + end + "</script>\n".len(), "");
            }
            assert_eq!(served, fs::read_to_string(&path).unwrap(), "{url}");
            checked += 1;
        }
    }
    assert!(checked > PAGES, "only {checked} files");
    assert!(server.get("/").1.contains("final-note"));
    assert_eq!(server.get("/hook.txt").1, "hook-final");
    assert!(server.get("/p0/").1.contains("The very last words."));
    for i in 1..PAGES {
        assert!(
            server
                .get(&format!("/p{i}/"))
                .1
                .contains(&format!("Last words of page {i}.")),
            "page {i}"
        );
    }
}

/// 11.4: an index still being made for an older build must not replace
/// a newer one, or the pages served with it. Long pages make the index
/// slower than the next save's build.
#[test]
fn an_older_search_index_never_replaces_newer_pages() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("content")).unwrap();
    fs::write(
        root.join("site.toml"),
        "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/\"\n",
    )
    .unwrap();
    fs::write(root.join("content/index.typ"), "Home").unwrap();
    let words = [
        "alpha", "bravo", "charlie", "delta", "echo", "foxtrot", "golf", "hotel", "india",
        "juliet", "kilo", "lima", "mike", "november", "oscar", "papa",
    ];
    for i in 0..60 {
        let text: Vec<String> = (0..3000)
            .map(|w| format!("{}{}", words[(i * 7 + w * 3) % words.len()], w % 97))
            .collect();
        fs::write(root.join(format!("content/p{i}.typ")), text.join(" ")).unwrap();
    }
    let server = Server::start(root);
    let mut events = server.events();
    std::thread::sleep(Duration::from_millis(200));

    // The first save's index starts; the second save is built and served
    // while it is still being made.
    fs::write(root.join("content/a.typ"), "First save").unwrap();
    wait_for_event(&mut events, "reload");
    fs::write(root.join("content/a.typ"), "Second save").unwrap();
    wait_for_event(&mut events, "reload");
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(4) {
        let (status, page) = server.get("/a/");
        assert_eq!(status, 200);
        assert!(
            page.contains("<p>Second save</p>"),
            "an older build came back after {:?}",
            started.elapsed()
        );
        std::thread::sleep(Duration::from_millis(20));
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
/// `cargo test --release -p typeset-cli --test dev -- --ignored --nocapture`.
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

/// 14.7: the theme's files and settings, and the theme it extends, are
/// followed like the site's own; a mistake in `theme.toml` is shown with its
/// line and the server goes on.
#[test]
fn a_theme_and_its_settings_are_followed() {
    let dir = tempfile::tempdir().unwrap();
    let write = |path: &str, text: &str| {
        let path = dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    let site_toml = |accent: &str, note: &str| {
        format!(
            "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/\"\n\n\
             [theme]\nname = \"docs\"\n\n[theme.options]\naccent = \"{accent}\"\nnote = \"{note}\"\n"
        )
    };
    let theme_toml = "schema_version = 1\nname = \"docs\"\nversion = \"1.0.0\"\nextends = \"base\"\n\n\
         [options.accent]\ntype = \"color\"\ndefault = \"#111111\"\ncss = \"--accent\"\n\n\
         [options.note]\ntype = \"string\"\ndefault = \"\"\n";
    write("site.toml", &site_toml("#222222", "one"));
    write("themes/docs/theme.toml", theme_toml);
    write("themes/docs/typst/lib.typ", "#let greet() = [Helper one]\n");
    write(
        "themes/base/theme.toml",
        "schema_version = 1\nname = \"base\"\nversion = \"1.0.0\"\n",
    );
    let base = |word: &str| {
        format!(
            "<!DOCTYPE html>\n<html lang=\"en\"><head><title>t</title>\
             {{% include \"typeset/head.html\" %}}</head><body>{word} {{{{ t(\"hi\") }}}} \
             [{{{{ theme.options.note }}}}] {{% block main %}}{{% endblock %}}</body></html>\n"
        )
    };
    write("themes/base/templates/base.html", &base("Frame-one"));
    write("themes/base/i18n/en.toml", "hi = \"Hi-one\"\n");
    write(
        "content/index.typ",
        "#import \"@typeset/theme:0.1.0\": greet\n#greet()",
    );

    let server = Server::start(dir.path());
    let home = || server.get("/").1;
    for text in ["Frame-one", "Hi-one", "[one]", "Helper one"] {
        assert!(home().contains(text), "{text}: {}", home());
    }
    let mut events = server.events();
    std::thread::sleep(Duration::from_millis(200));

    // Templates and words of the theme below, helpers of this one.
    write("themes/base/templates/base.html", &base("Frame-two"));
    wait_for_event(&mut events, "reload");
    assert!(home().contains("Frame-two"), "{}", home());
    write("themes/base/i18n/en.toml", "hi = \"Hi-two\"\n");
    wait_for_event(&mut events, "reload");
    assert!(home().contains("Hi-two"), "{}", home());
    write("themes/docs/typst/lib.typ", "#let greet() = [Helper two]\n");
    wait_for_event(&mut events, "reload");
    assert!(home().contains("Helper two"), "{}", home());

    // A setting that is only a CSS property changes the styles in place.
    write("site.toml", &site_toml("#333333", "one"));
    wait_for_event(&mut events, "css");
    let page = home();
    let css = page
        .split("href=\"")
        .map(|rest| rest.split('"').next().unwrap())
        .find(|href| href.contains("/theme."))
        .unwrap();
    assert!(server.get(css).1.contains("#333333"), "{css}");
    // One a template shows reloads the page.
    write("site.toml", &site_toml("#333333", "two"));
    let mut events = server.events();
    wait_for_event(&mut events, "reload");
    assert!(home().contains("[two]"), "{}", home());

    // A mistake in theme.toml: the last good version stays.
    write(
        "themes/docs/theme.toml",
        &format!("colour = 1\n{theme_toml}"),
    );
    let errors = wait_for_event(&mut events, "errors");
    assert!(
        errors.contains("\"file\":\"themes/docs/theme.toml\"")
            && errors.contains("\"line_text\":\"colour = 1\""),
        "{errors}"
    );
    server.wait_for("still serving the last good version");
    assert!(home().contains("[two]"), "{}", home());
    write("themes/docs/theme.toml", theme_toml);
    wait_for_event(&mut events, "reload");
}

/// A theme worked on in its own folder, linked into the site.
#[cfg(unix)]
#[test]
fn a_linked_theme_is_followed() {
    let dir = tempfile::tempdir().unwrap();
    let site = dir.path().join("site");
    let theme = dir.path().join("docs");
    fs::create_dir_all(site.join("content")).unwrap();
    fs::create_dir_all(site.join("themes")).unwrap();
    fs::create_dir_all(theme.join("templates")).unwrap();
    fs::write(
        site.join("site.toml"),
        "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/\"\ntheme = \"docs\"\n",
    )
    .unwrap();
    fs::write(site.join("content/index.typ"), "Home").unwrap();
    fs::write(
        theme.join("theme.toml"),
        "schema_version = 1\nname = \"docs\"\nversion = \"1.0.0\"\n",
    )
    .unwrap();
    let page = theme.join("templates/page.html");
    fs::write(&page, "Linked-one {{ page.content }}").unwrap();
    std::os::unix::fs::symlink(&theme, site.join("themes/docs")).unwrap();

    let server = Server::start(&site);
    assert!(server.get("/").1.contains("Linked-one"));
    let mut events = server.events();
    std::thread::sleep(Duration::from_millis(200));
    fs::write(&page, "Linked-two {{ page.content }}").unwrap();
    wait_for_event(&mut events, "reload");
    assert!(server.get("/").1.contains("Linked-two"));
}
