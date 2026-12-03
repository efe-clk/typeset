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
        "404.html",
        "robots.txt",
        "humans.txt",
        "images/card.png",
        "_redirects.caddy",
        "eski/metin-ogeleri/index.html",
        "yazilar/page/2/index.html",
        "yazilar/atom.xml",
        "yazilar/rss.xml",
        "yazilar/feed.json",
        "yazilar/manzara-800w.avif",
        "tags/typst/atom.xml",
        "series/temeller/index.html",
        "categories/rehber/index.html",
        "notlar/index.html",
        "en/index.html",
        "en/posts/atom.xml",
        "en/404.html",
    ] {
        assert!(exists(path), "missing `{path}`");
    }
    // Drafts and future posts stay out.
    assert!(!exists("yazilar/taslak/index.html"));
    assert!(!exists("yazilar/gelecek/index.html"));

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
    assert!(sitemap.contains("/yazilar/metin-ogeleri/"));
    assert!(!sitemap.contains("baska-yerde") && !sitemap.contains("gizli"));

    // Pages from the vendored package, the data API and translations.
    let drawings = read(root, "yazilar/cizimler/index.html");
    assert!(drawings.contains("class=\"note\""), "{drawings}");
    let data = read(root, "yazilar/site-verisi/index.html");
    assert!(data.contains("Kurulum"), "{data}");
    let home = read(root, "index.html");
    assert!(home.contains("hreflang=\"en\""), "{home}");
    assert!(home.contains("\"@type\":\"WebSite\""), "{home}");

    // Each language: its own site name, menu, words and dates.
    let posts = read(root, "en/posts/index.html");
    assert!(posts.contains(">tfw Showcase</a>"), "{posts}");
    assert!(
        posts.contains("<a href=\"/en/about/\">About</a>"),
        "{posts}"
    );
    assert!(posts.contains("Skip to content"), "{posts}");
    assert!(posts.contains("hreflang=\"tr\" href=\"https://showcase.example.com/yazilar/\""));
    let list = read(root, "yazilar/index.html");
    assert!(list.contains("Kasım 2026</time>"), "{list}");
    assert!(read(root, "en/404.html").contains("Page not found"));

    // Open Graph images from the theme's `og.typ`, for pages without their
    // own image.
    let math = read(root, "yazilar/matematik/index.html");
    let og = math
        .split("<meta property=\"og:image\" content=\"https://showcase.example.com/")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .unwrap_or_else(|| panic!("{math}"));
    assert!(
        og.starts_with("og/yazilar/matematik.") && og.ends_with(".png"),
        "{og}"
    );
    assert!(exists(og), "missing `{og}`");
    let photos = read(root, "yazilar/tablolar-ve-gorseller/index.html");
    assert!(photos.contains("content=\"https://showcase.example.com/yazilar/manzara.jpg\""));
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
    assert!(root.join("yazilar/taslak/index.html").is_file());
    assert!(root.join("yazilar/gelecek/index.html").is_file());
}
