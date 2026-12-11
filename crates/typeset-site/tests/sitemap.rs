//! `sitemap.xml`, `robots.txt` and canonical URLs.

use std::fs;
use std::path::Path;

use typeset_site::output::{Output, OutputFile};
use typeset_site::{LoadOptions, Site, SiteOptions};

fn site(config: &str, files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let base = if config.contains("base_url") {
        ""
    } else {
        "base_url = \"https://example.com\"\n"
    };
    fs::write(
        dir.path().join("site.toml"),
        format!("schema_version = 1\ntitle = \"T\"\n{base}{config}\n"),
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("content")).unwrap();
    fs::write(dir.path().join("content/index.typ"), "Home").unwrap();
    for (path, source) in files {
        let path = dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, source).unwrap();
    }
    dir
}

fn build(root: &Path) -> Result<Output, Vec<String>> {
    let options = SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        offline: true,
        now: Some(1_798_761_600),
        ..SiteOptions::default()
    };
    let site = Site::load(root, &options).map_err(|err| vec![err.to_string()])?;
    let build = site.build();
    if build.succeeded() {
        Ok(build.output.unwrap())
    } else {
        Err(build.errors.into_iter().map(|e| e.message).collect())
    }
}

fn text(output: &Output, path: &str) -> String {
    match output.files.get(path) {
        Some(OutputFile::Data(data)) => String::from_utf8(data.to_vec()).unwrap(),
        Some(OutputFile::Page { html, .. }) => html.to_string(),
        other => panic!("`{path}`: {other:?}"),
    }
}

fn pages() -> Vec<(&'static str, &'static str)> {
    vec![
        ("content/news/_collection.toml", ""),
        (
            "content/news/first.typ",
            "#metadata((title: \"First\", date: datetime(year: 2026, month: 11, day: 1), \
             tags: \"typst\"))<frontmatter>\nA",
        ),
        (
            "content/news/second.typ",
            "#metadata((title: \"Second\", date: datetime(year: 2026, month: 11, day: 1), \
             updated: datetime(year: 2026, month: 12, day: 1, hour: 9, minute: 30, second: 0)))\
             <frontmatter>\nB",
        ),
        (
            "content/hidden.typ",
            "#metadata((title: \"Hidden\", noindex: true))<frontmatter>\nC",
        ),
        (
            "content/moved.typ",
            "#metadata((title: \"Moved\", canonical: \"https://elsewhere.org/moved/\"))\
             <frontmatter>\nD",
        ),
        (
            "content/copy.typ",
            "#metadata((title: \"Copy\", canonical: \"/news/first/\"))<frontmatter>\nE",
        ),
    ]
}

#[test]
fn sitemap_lists_indexable_pages() {
    let dir = site("[build]\nminify = false\n", &pages());
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    insta::assert_snapshot!("sitemap", text(&output, "sitemap.xml"));
    roxmltree::Document::parse(&text(&output, "sitemap.xml")).unwrap();
    assert_eq!(
        text(&output, "robots.txt"),
        "User-agent: *\nAllow: /\n\nSitemap: https://example.com/sitemap.xml\n"
    );

    let hidden = text(&output, "hidden/index.html");
    assert!(
        hidden.contains("<meta name=\"robots\" content=\"noindex\">"),
        "{hidden}"
    );
    assert!(hidden.contains("<link rel=\"canonical\" href=\"https://example.com/hidden/\">"));
    let moved = text(&output, "moved/index.html");
    assert!(moved.contains("<link rel=\"canonical\" href=\"https://elsewhere.org/moved/\">"));
    assert!(!moved.contains("noindex"), "{moved}");
    let copy = text(&output, "copy/index.html");
    assert!(copy.contains("<link rel=\"canonical\" href=\"https://example.com/news/first/\">"));
}

#[test]
fn static_robots_wins() {
    let mut files = pages();
    files.push(("static/robots.txt", "User-agent: *\nDisallow: /\n"));
    let dir = site("", &files);
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    assert!(matches!(output.files["robots.txt"], OutputFile::Copy(_)));
    assert!(output.files.contains_key("sitemap.xml"));
}

#[test]
fn no_robots_below_the_host_root() {
    let dir = site(
        "base_url = \"https://example.com/blog/\"\n",
        &[(
            "content/a.typ",
            "#metadata((canonical: \"/a/\"))<frontmatter>\nA",
        )],
    );
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    assert!(!output.files.contains_key("robots.txt"));
    let sitemap = text(&output, "sitemap.xml");
    // A site path in `canonical` is under `base_url`; this one is the page
    // itself.
    assert!(
        sitemap.contains("<loc>https://example.com/blog/a/</loc>"),
        "{sitemap}"
    );
}

#[test]
fn both_can_be_turned_off() {
    let dir = site("[build]\nsitemap = false\nrobots = false\n", &pages());
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    assert!(!output.files.contains_key("sitemap.xml"));
    assert!(!output.files.contains_key("robots.txt"));

    // Without a sitemap, robots.txt does not name one.
    let dir = site("[build]\nsitemap = false\n", &pages());
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    assert_eq!(text(&output, "robots.txt"), "User-agent: *\nAllow: /\n");
}

#[test]
fn a_bad_canonical_is_an_error() {
    for (canonical, message) in [
        (
            "\"elsewhere\"",
            "`canonical` must be a site path starting with `/` or an absolute http(s) URL, \
             not `elsewhere`",
        ),
        ("\"//cdn.org/x\"", "not `//cdn.org/x`"),
        ("\"ftp://x.org/\"", "not `ftp://x.org/`"),
        ("1", "`canonical` must be a string"),
    ] {
        let source = format!("#metadata((canonical: {canonical}))<frontmatter>\nA");
        let dir = site("", &[("content/a.typ", &source)]);
        let errors = build(dir.path()).unwrap_err();
        assert!(
            errors.iter().any(|error| error.contains(message)),
            "{canonical}: {errors:#?}"
        );
    }
}
