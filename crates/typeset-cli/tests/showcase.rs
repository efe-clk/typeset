//! The showcase site (`examples/showcase`) builds without errors or
//! warnings and has an output of every feature.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn typeset(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_typeset"))
        .args(args)
        .current_dir(dir)
        .env("NO_COLOR", "1")
        .env_remove("TYPESET_ENV")
        .env_remove("TYPESET_ENV")
        // Its dates are in 2026; 2030 stays in the future.
        .env("SOURCE_DATE_EPOCH", "1798761600")
        .output()
        .unwrap()
}

/// A copy of the showcase, without its cache and output. Its builds are
/// offline: TypeScript, which its scripts need, is downloaded first.
fn showcase() -> tempfile::TempDir {
    typeset_assets::typescript::tsc(true).unwrap();
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/showcase");
    let dir = tempfile::tempdir().unwrap();
    copy(&source, dir.path());
    dir
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        if name == ".typeset" || name == "dist" {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            copy(&path, &to.join(&name));
        } else {
            fs::copy(&path, to.join(&name)).unwrap();
        }
    }
}

fn read(dir: &Path, path: &str) -> String {
    fs::read_to_string(dir.join("dist").join(path)).unwrap_or_else(|err| panic!("`{path}`: {err}"))
}

#[test]
fn the_showcase_builds_cleanly() {
    let dir = showcase();
    let out = typeset(dir.path(), &["build", "--offline", "--strict"]);
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(0), "{stderr}");
    assert!(stderr.contains(": 0 errors, 0 warnings;"), "{stderr}");

    let root = dir.path();
    let exists = |path: &str| root.join("dist").join(path).is_file();
    for path in [
        "index.html",
        "index.pdf",
        // Made by the TypeScript build hook hooks/stats.ts.
        "stats.json",
        "404.html",
        "robots.txt",
        "humans.txt",
        "images/card.png",
        "_redirects.caddy",
        "pagefind/pagefind.js",
        "belgeler/metin/index.html",
        "rehber/kurulum/index.html",
        "rehber/kurulum/kurulum.pdf",
        "rehber/manzara-800w.avif",
        "haberler/tfw-0-1-0/index.html",
        "haberler/page/2/index.html",
        "haberler/atom.xml",
        "haberler/rss.xml",
        "haberler/feed.json",
        "tags/duyuru/atom.xml",
        "tags/typst/page/2/index.html",
        "series/ilk-adimlar/index.html",
        "categories/icerik/index.html",
        "en/index.html",
        "en/contact/index.html",
        "en/news/atom.xml",
        "en/404.html",
    ] {
        assert!(exists(path), "missing `{path}`");
    }
    // Drafts and future posts stay out; `pdf: false` has no PDF.
    assert!(!exists("haberler/taslak/index.html"));
    assert!(!exists("haberler/yol-haritasi/index.html"));
    assert!(!exists("iletisim/iletisim.pdf"));

    // The theme's stylesheet, with the site's own part bundled in.
    let css: Vec<PathBuf> = fs::read_dir(root.join("dist/assets/css"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(css.len(), 1, "{css:?}");
    let css = fs::read_to_string(&css[0]).unwrap();
    assert!(css.contains(".feature-grid") && css.contains(".hl-code"));

    // The sitemap leaves out pages that are canonical elsewhere or noindex.
    let sitemap = read(root, "sitemap.xml");
    assert!(sitemap.contains("/rehber/yazmak/"));
    assert!(!sitemap.contains("baska-yerde") && !sitemap.contains("arsiv"));

    // The home page: the site's own template and words, every chapter of
    // the guide (a page reading the site data is listed too) and the news.
    let home = read(root, "index.html");
    assert!(home.contains("class=\"hero\""), "{home}");
    assert!(home.contains(">Rehbere başla</a>"), "{home}");
    assert!(home.contains("/rehber/site-verisi/"), "{home}");
    assert!(home.contains("<a href=\"/haberler/tfw-0-1-0/\">"), "{home}");
    assert!(home.contains("hreflang=\"en\""), "{home}");
    assert!(home.contains("\"@type\":\"WebSite\""), "{home}");
    // The site's footer, with its own menu.
    assert!(home.contains("<a href=\"/arsiv/\">Arşiv</a>"), "{home}");

    // Pages from the vendored package, the shared `_ortak.typ`, the data
    // API, math and its SVG fallback.
    let drawings = read(root, "rehber/cizimler/index.html");
    assert!(drawings.contains("class=\"note\""), "{drawings}");
    let install = read(root, "rehber/kurulum/index.html");
    assert!(install.contains("class=\"key\""), "{install}");
    assert!(install.contains("Bu sayfada kullanılanlar:"), "{install}");
    assert!(install.contains("hreflang=\"en\" lang=\"en\">Installation</a>"));
    let data = read(root, "rehber/site-verisi/index.html");
    assert!(data.contains("tfw 0.1.0 yayında"), "{data}");
    let math = read(root, "rehber/matematik/index.html");
    assert!(math.contains("<math") && math.contains("<svg"), "{math}");

    // Each language: its own site name, menu, words and dates.
    let news = read(root, "en/news/index.html");
    assert!(news.contains(">Typeset Guide</a>"), "{news}");
    assert!(news.contains("<a href=\"/en/about/\">About</a>"), "{news}");
    assert!(news.contains("Skip to content"), "{news}");
    assert!(news.contains("hreflang=\"tr\" href=\"https://showcase.example.com/haberler/\""));
    let list = read(root, "haberler/index.html");
    assert!(list.contains("Kasım 2026</time>"), "{list}");
    assert!(read(root, "en/404.html").contains("Page not found"));
    let contact = read(root, "en/contact/index.html");
    assert!(contact.contains("hreflang=\"tr\""), "{contact}");

    // Open Graph images from the theme's `og.typ`, for pages without their
    // own image.
    let og = math
        .split("<meta property=\"og:image\" content=\"https://showcase.example.com/")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .unwrap_or_else(|| panic!("{math}"));
    assert!(
        og.starts_with("og/rehber/matematik.") && og.ends_with(".png"),
        "{og}"
    );
    assert!(exists(og), "missing `{og}`");
    // The theme's script on every page, a page's own script and data, with
    // their shared chunk preloaded once and every tag with its integrity.
    let scripts = read(root, "rehber/betikler/index.html");
    assert!(
        scripts.contains("id=\"typeset-data-satislar\""),
        "{scripts}"
    );
    assert!(scripts.contains("src=\"/assets/js/grafik."), "{scripts}");
    assert!(home.contains("src=\"/assets/js/main."), "{home}");
    assert_eq!(
        scripts.matches("rel=\"modulepreload\"").count(),
        1,
        "{scripts}"
    );
    assert_eq!(
        scripts.matches(" integrity=\"sha384-").count(),
        3,
        "{scripts}"
    );
    let photos = read(root, "rehber/tablolar-ve-gorseller/index.html");
    assert!(photos.contains("content=\"https://showcase.example.com/rehber/manzara.jpg\""));
}

/// The same content with every theme: no warning (accessibility included),
/// and HTML a browser does not have to repair.
#[test]
fn the_showcase_builds_cleanly_with_every_theme() {
    let dir = showcase();
    let root = dir.path();
    for env in ["production", "docs", "guide"] {
        let out = typeset(root, &["build", "--offline", "--strict", "--env", env]);
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert_eq!(out.status.code(), Some(0), "{env}: {stderr}");
        let mut pages = Vec::new();
        html_files(&root.join("dist"), &mut pages);
        assert!(pages.len() > 30, "{env}: {}", pages.len());
        for page in pages {
            let problems =
                typeset_site::theme_check::html_problems(&fs::read_to_string(&page).unwrap());
            assert!(
                problems.is_empty(),
                "{env}: {}: {problems:?}",
                page.display()
            );
        }

        let chapter = read(root, "rehber/yazmak/index.html");
        let home = read(root, "index.html");
        match env {
            "docs" => {
                // The sections chosen in site.toml, in that order.
                let guide = home.find("class=\"section\"><a href=\"/rehber/\"");
                let news = home.find("class=\"section\"><a href=\"/haberler/\"");
                assert!(guide.is_some() && guide < news, "{home}");
                assert!(
                    chapter.contains("<a href=\"/rehber/yazmak/\" aria-current=\"page\">"),
                    "{chapter}"
                );
                for link in [
                    "class=\"previous\" href=\"/rehber/ilk-site/\" rel=\"prev\"",
                    "class=\"next\" href=\"/rehber/matematik/\" rel=\"next\"",
                    "/typeset/edit/main/examples/showcase/content/rehber/yazmak.typ\"",
                    "class=\"page-toc\"",
                ] {
                    assert!(chapter.contains(link), "{link}: {chapter}");
                }
                assert!(read(root, "en/index.html").contains("href=\"/en/guide/installation/\""));
            }
            // `default` below it, with other defaults and its own part.
            "guide" => {
                assert!(chapter.contains("class=\"chapters\""), "{chapter}");
                assert!(chapter.contains("data-font=\"sans\""), "{chapter}");
                assert!(read(root, "haberler/index.html").contains("class=\"page-list cards\""));
                let css = fs::read_dir(root.join("dist/assets/typeset"))
                    .unwrap()
                    .map(|entry| entry.unwrap())
                    .find(|entry| entry.file_name().to_string_lossy().starts_with("theme."))
                    .unwrap();
                let css = fs::read_to_string(css.path()).unwrap();
                assert!(
                    css.contains("--accent-light") && css.contains("#8a3b12"),
                    "{css}"
                );
            }
            _ => assert!(!chapter.contains("class=\"chapters\""), "{chapter}"),
        }
    }
}

fn html_files(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            // Pagefind's own files.
            if !path.ends_with("pagefind") {
                html_files(&path, files);
            }
        } else if path.extension().is_some_and(|ext| ext == "html") {
            files.push(path);
        }
    }
}

#[test]
fn the_development_profile_shows_drafts_and_future_posts() {
    let dir = showcase();
    let out = typeset(
        dir.path(),
        &["build", "--offline", "--strict", "--env", "development"],
    );
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(0), "{stderr}");
    let root = dir.path().join("dist");
    assert!(root.join("haberler/taslak/index.html").is_file());
    assert!(root.join("haberler/yol-haritasi/index.html").is_file());
}

/// The scripts run in a real browser, served with the `Content-Security-Policy`
/// of `deploy/Caddyfile`: the page's chart is drawn from its data and the
/// code blocks get their copy buttons. Without Chromium or Chrome the test
/// is skipped, except on CI.
#[test]
#[allow(clippy::print_stderr)] // says why the test did nothing
fn the_scripts_run_in_a_browser() {
    let Some(browser) = browser() else {
        assert!(
            std::env::var_os("CI").is_none(),
            "no Chromium or Chrome found"
        );
        eprintln!("skipped: no Chromium or Chrome found");
        return;
    };
    let dir = showcase();
    let out = typeset(dir.path(), &["build", "--offline", "--strict"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let address = serve(dir.path().join("dist"), csp());

    let profile = tempfile::tempdir().unwrap();
    let out = Command::new(browser)
        .args([
            "--headless",
            "--disable-gpu",
            "--no-sandbox",
            "--no-first-run",
        ])
        .arg(format!("--user-data-dir={}", profile.path().display()))
        .args(["--virtual-time-budget=5000", "--dump-dom"])
        .arg(format!("http://{address}/rehber/betikler/"))
        .output()
        .unwrap();
    let dom = String::from_utf8_lossy(&out.stdout);
    assert!(
        dom.contains("data-drawn=\"true\""),
        "the chart was not drawn:\n{dom}"
    );
    assert!(
        dom.contains("<figcaption>Aylık satışlar</figcaption>"),
        "{dom}"
    );
    assert!(dom.contains("<rect "), "{dom}");
    assert!(
        dom.contains("<button type=\"button\" class=\"copy\">Kopyala</button>"),
        "no copy buttons:\n{dom}"
    );
}

fn browser() -> Option<PathBuf> {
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

/// Serves `root` on a free local port, every response with the given
/// `Content-Security-Policy`, for as long as the test runs.
fn serve(root: PathBuf, csp: String) -> std::net::SocketAddr {
    use std::io::{BufRead, BufReader, Write};

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut request = String::new();
            if BufReader::new(&stream).read_line(&mut request).is_err() {
                continue;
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
    address
}
