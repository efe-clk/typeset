//! The phase 3 acceptance test: the example blog in `tests/sites/blog`
//! builds without errors or warnings, and building it again gives the same
//! bytes (FOG-4), whatever the number of threads.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// 2027-01-01T00:00:00Z: a fixed "now", so drafts and future pages are
/// decided the same way on every run.
const NOW: &str = "1798761600";

fn blog() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/sites/blog")
}

/// Builds the blog into `out` (outside the site) and returns every file.
fn build(out: &Path, extra: &[&str]) -> BTreeMap<String, Vec<u8>> {
    let output = Command::new(env!("CARGO_BIN_EXE_typeset"))
        .arg("build")
        .arg("--root")
        .arg(blog())
        .arg("--out")
        .arg(out)
        .arg("--offline")
        // Clean builds; the cache is tested on a copy of the blog.
        .arg("--no-cache")
        .args(extra)
        .env("SOURCE_DATE_EPOCH", NOW)
        .env("NO_COLOR", "1")
        .env_remove("TYPESET_ENV")
        .env_remove("TYPESET_ENV")
        .output()
        .unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    assert!(
        stderr.starts_with("built 11 pages: 0 errors, 0 warnings; left out: 1 drafts"),
        "{stderr}"
    );
    let mut files = BTreeMap::new();
    collect(out, out, &mut files);
    files
}

fn collect(root: &Path, dir: &Path, files: &mut BTreeMap<String, Vec<u8>>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect(root, &path, files);
        } else {
            let name = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            files.insert(name, fs::read(&path).unwrap());
        }
    }
}

#[test]
fn the_blog_builds_the_same_every_time() {
    let dir = tempfile::tempdir().unwrap();
    let first = build(&dir.path().join("first"), &[]);
    let serial = build(&dir.path().join("serial"), &["-j", "1"]);
    let again = build(&dir.path().join("again"), &["-j", "3"]);

    // The search index and the math files have content hashes in their
    // names: only the search entry is listed.
    let math: Vec<&str> = first
        .keys()
        .map(String::as_str)
        .filter(|name| name.starts_with("assets/typeset/math."))
        .collect();
    assert_eq!(math.len(), 2, "{math:?}");
    let names: Vec<&str> = first
        .keys()
        .map(String::as_str)
        .filter(|name| !name.starts_with("pagefind/") || *name == "pagefind/pagefind-entry.json")
        .filter(|name| !name.starts_with("assets/typeset/"))
        .collect();
    assert_eq!(
        names,
        [
            "404.html",
            "_redirects.caddy",
            "categories/genel/index.html",
            "categories/index.html",
            "en/404.html",
            "en/index.html",
            "en/news/hello/index.html",
            "en/news/index.html",
            "en/tags/announcement/atom.xml",
            "en/tags/announcement/feed.json",
            "en/tags/announcement/index.html",
            "en/tags/announcement/rss.xml",
            "en/tags/index.html",
            "eski/ilk-haber/index.html",
            "haberler/atom.xml",
            "haberler/feed.json",
            "haberler/ilk-haber/index.html",
            "haberler/index.html",
            "haberler/kod/index.html",
            "haberler/logo.svg",
            "haberler/manzara-480w.avif",
            "haberler/manzara-480w.jpg",
            "haberler/manzara-800w.avif",
            "haberler/manzara-800w.jpg",
            "haberler/manzara-900w.avif",
            "haberler/manzara.jpg",
            "haberler/page/2/index.html",
            "haberler/rss.xml",
            "haberler/ucuncu/index.html",
            "hakkinda/index.html",
            "index.html",
            "pagefind/pagefind-entry.json",
            "robots.txt",
            "sitemap.xml",
            "tags/duyuru/atom.xml",
            "tags/duyuru/feed.json",
            "tags/duyuru/index.html",
            "tags/duyuru/rss.xml",
            "tags/index.html",
            "tags/kod/atom.xml",
            "tags/kod/feed.json",
            "tags/kod/index.html",
            "tags/kod/rss.xml",
            "tags/typst/atom.xml",
            "tags/typst/feed.json",
            "tags/typst/index.html",
            "tags/typst/rss.xml",
            "urunler/defter/index.html",
            "urunler/index.html",
            "urunler/kalem/index.html",
        ]
    );
    for (other, label) in [(&serial, "-j 1"), (&again, "-j 3")] {
        assert_eq!(first.len(), other.len(), "{label}");
        for (name, bytes) in &first {
            assert!(other[name] == *bytes, "{name} differs with {label}");
        }
    }
}

#[test]
fn the_blog_has_what_it_should() {
    let dir = tempfile::tempdir().unwrap();
    let files = build(&dir.path().join("out"), &[]);
    let page = |name: &str| String::from_utf8(files[name].clone()).unwrap();

    // The home page lists the two newest news with Typst's date format.
    let home = page("index.html");
    assert!(
        home.contains("<li><a href=\"/haberler/ucuncu/\">Üçüncü haber</a> (20.11.2026)</li>"),
        "{home}"
    );
    assert!(
        home.contains("<a href=\"/hakkinda/\">hakkında sayfasına</a>"),
        "{home}"
    );
    // Helpers from `_lib.typ` work; footnotes are collected at the end.
    let about = page("hakkinda/index.html");
    assert!(about.contains("<strong>Not:</strong>"), "{about}");
    assert!(about.contains("<section class=\"footnotes\""), "{about}");
    // A paginated collection, a custom template and term links.
    assert!(page("haberler/page/2/index.html").contains("İlk haber"));
    assert!(page("haberler/kod/index.html").contains("<p class=\"tags\">"));
    // Pages made from a data file, with the defaults of its schema.
    let product = page("urunler/kalem/index.html");
    assert!(product.contains("<strong>HB</strong>"), "{product}");
    assert!(page("urunler/defter/index.html").contains("Fiyatı 40 lira."));
    // Drafts and future pages stay out.
    assert!(
        !files
            .keys()
            .any(|name| name.contains("taslak") || name.contains("gelecek"))
    );
}
