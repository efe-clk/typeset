//! The page cache: what it reuses, what invalidates it, and that it never
//! changes a result.

use std::fs;
use std::path::Path;

use typeset_site::cache::CACHE_DIR;
use typeset_site::{Compilation, LoadOptions, Site, SiteOptions};

const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"></svg>"#;

fn site(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "site.toml",
        "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com\"\n",
    );
    for (path, text) in files {
        write(dir.path(), path, text);
    }
    dir
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn compile(root: &Path, cache: bool) -> Compilation {
    let options = SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        offline: true,
        now: Some(0),
        cache,
        ..SiteOptions::default()
    };
    let compilation = Site::load(root, &options).unwrap().compile();
    assert!(compilation.succeeded(), "{:#?}", compilation.errors);
    compilation
}

/// Everything a compilation produced, to compare a cached one with a clean one.
fn result(compilation: &Compilation) -> String {
    let mut out = String::new();
    for page in &compilation.pages {
        out += &format!(
            "{} {} {:?} {}\n",
            page.url,
            typeset_html::serialize(&page.page.body),
            page.page.frontmatter,
            page.page.assets.len()
        );
    }
    out += &format!("{:?}", compilation.warnings);
    out
}

/// Compiles with the cache and checks the result equals a clean build.
fn cached(root: &Path) -> u64 {
    let with = compile(root, true);
    let clean = compile(root, false);
    assert_eq!(result(&with), result(&clean));
    with.cached
}

#[test]
fn unchanged_pages_come_from_the_cache() {
    let dir = site(&[
        (
            "content/a.typ",
            "#import \"_lib.typ\": x\n#x #image(\"dot.svg\", alt: \"Dot\")",
        ),
        ("content/_lib.typ", "#let x = [Hi]"),
        ("content/dot.svg", SVG),
        (
            "content/b.typ",
            "#metadata((title: \"B\", n: 1.5))<frontmatter>\n#figure.caption[w]",
        ),
        ("content/c.typ", "C"),
    ]);
    assert_eq!(cached(dir.path()), 0);
    assert_eq!(cached(dir.path()), 3);
    assert!(dir.path().join(CACHE_DIR).join("pages").is_dir());

    // An imported file, an image, the page itself.
    write(dir.path(), "content/_lib.typ", "#let x = [Hello]");
    assert_eq!(cached(dir.path()), 2);
    write(dir.path(), "content/dot.svg", &SVG.replace("1\"", "2\""));
    assert_eq!(cached(dir.path()), 2);
    write(dir.path(), "content/c.typ", "C2");
    assert_eq!(cached(dir.path()), 2);
    assert_eq!(cached(dir.path()), 3);
}

#[test]
fn pages_reading_other_pages_follow_them_and_the_date_is_never_cached() {
    let dir = site(&[
        (
            "content/index.typ",
            "#import \"@typeset/web:0.1.0\": pages\n#pages().len()",
        ),
        ("content/today.typ", "#datetime.today().year()"),
        ("content/a.typ", "A"),
    ]);
    cached(dir.path());
    // The index page reads the same pages again: reused. Today's date: never.
    assert_eq!(cached(dir.path()), 2);
    // A new page changes what the index page reads.
    write(dir.path(), "content/b.typ", "B");
    assert_eq!(cached(dir.path()), 1);
    assert_eq!(cached(dir.path()), 3);
    let pages = compile(dir.path(), true).pages;
    let index = pages.iter().find(|page| page.url == "/").unwrap();
    assert_eq!(typeset_html::serialize(&index.page.body), "<p>4</p>");
}

#[test]
fn site_settings_invalidate_only_pages_that_read_them() {
    let dir = site(&[
        (
            "content/a.typ",
            "#import \"@typeset/web:0.1.0\": site\n#site.title",
        ),
        ("content/b.typ", "B"),
    ]);
    cached(dir.path());
    write(
        dir.path(),
        "site.toml",
        "schema_version = 1\ntitle = \"New\"\nbase_url = \"https://example.com\"\n",
    );
    assert_eq!(cached(dir.path()), 1);
    let pages = compile(dir.path(), true).pages;
    assert_eq!(typeset_html::serialize(&pages[0].page.body), "<p>New</p>");
}

#[test]
fn a_different_environment_or_broken_records_are_not_used() {
    let dir = site(&[("content/a.typ", "A"), ("content/b.typ", "B")]);
    cached(dir.path());
    // Another font folder changes the environment.
    write(dir.path(), "fonts/readme.txt", "no fonts yet");
    assert_eq!(cached(dir.path()), 0);
    assert_eq!(cached(dir.path()), 2);

    for entry in fs::read_dir(dir.path().join(CACHE_DIR).join("pages")).unwrap() {
        fs::write(entry.unwrap().path(), b"garbage").unwrap();
    }
    assert_eq!(cached(dir.path()), 0);
    assert_eq!(cached(dir.path()), 2);
}
