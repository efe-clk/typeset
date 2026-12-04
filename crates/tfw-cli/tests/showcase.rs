//! The showcase site (`examples/showcase`) builds without errors or
//! warnings and has an output of every feature.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn tfw(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tfw"))
        .args(args)
        .current_dir(dir)
        .env("NO_COLOR", "1")
        .env_remove("TFW_ENV")
        // Its dates are in 2026; 2030 stays in the future.
        .env("SOURCE_DATE_EPOCH", "1798761600")
        .output()
        .unwrap()
}

/// A copy of the showcase, without its cache and output.
fn showcase() -> tempfile::TempDir {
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
        if name == ".tfw" || name == "dist" {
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
    let out = tfw(dir.path(), &["build", "--offline", "--strict"]);
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(0), "{stderr}");
    assert!(stderr.contains(": 0 errors, 0 warnings;"), "{stderr}");

    let root = dir.path();
    let exists = |path: &str| root.join("dist").join(path).is_file();
    for path in [
        "index.html",
        "index.pdf",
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
    assert!(news.contains(">tfw Guide</a>"), "{news}");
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
    let photos = read(root, "rehber/tablolar-ve-gorseller/index.html");
    assert!(photos.contains("content=\"https://showcase.example.com/rehber/manzara.jpg\""));
}

#[test]
fn the_development_profile_shows_drafts_and_future_posts() {
    let dir = showcase();
    let out = tfw(
        dir.path(),
        &["build", "--offline", "--strict", "--env", "development"],
    );
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(0), "{stderr}");
    let root = dir.path().join("dist");
    assert!(root.join("haberler/taslak/index.html").is_file());
    assert!(root.join("haberler/yol-haritasi/index.html").is_file());
}
