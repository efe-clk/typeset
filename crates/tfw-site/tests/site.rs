//! Compiling every page of a site and building the site index.

use std::fs;
use std::path::Path;

use tfw_site::{LoadError, LoadOptions, Site, SiteOptions};

/// A site with `site.toml` (plus `config`) and the given pages.
fn site(config: &str, pages: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("site.toml"),
        format!("schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com\"\n{config}"),
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("content")).unwrap();
    for (path, source) in pages {
        let path = dir.path().join("content").join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, source).unwrap();
    }
    dir
}

fn options() -> SiteOptions {
    SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        offline: true,
        now: Some(0),
        jobs: Some(2),
        ..SiteOptions::default()
    }
}

fn load(root: &Path) -> Site {
    match Site::load(root, &options()) {
        Ok(site) => site,
        Err(err) => panic!("{err}"),
    }
}

#[test]
fn compiles_every_page_and_builds_the_index() {
    let dir = site(
        "",
        &[
            (
                "index.typ",
                "#metadata((title: \"Home\"))<frontmatter>\nWelcome",
            ),
            (
                "news/first.typ",
                "#metadata((title: \"First\", date: datetime(year: 2026, month: 12, day: 1), \
                 tags: \"news\", slug: \"hello\", mood: \"good\"))<frontmatter>\nBody",
            ),
            ("news/index.typ", "News"),
        ],
    );
    let compilation = load(dir.path()).compile();
    assert!(compilation.succeeded(), "{:#?}", compilation.errors);

    let urls: Vec<&str> = compilation.pages.iter().map(|p| p.url.as_str()).collect();
    assert_eq!(urls, ["/", "/news/hello/", "/news/"]);
    assert_eq!(
        tfw_html::serialize(&compilation.pages[0].page.body),
        "<p>Welcome</p>"
    );

    let index = &compilation.index;
    let index_urls: Vec<&str> = index.pages.iter().map(|p| p.url.as_str()).collect();
    assert_eq!(index_urls, ["/", "/news/", "/news/hello/"]);
    let first = &index.pages[2];
    assert_eq!(first.path, "content/news/first.typ");
    assert_eq!(first.title.as_deref(), Some("First"));
    assert_eq!(first.date.as_deref(), Some("2026-12-01"));
    assert_eq!(first.terms["tags"], ["news"]);
    assert_eq!(first.frontmatter["mood"], "good");
    assert_eq!(index.pages[1].title, None);

    // The index is plain data, ready to be handed to pages and templates.
    let json = serde_json::to_value(index).unwrap();
    assert_eq!(json["pages"][2]["url"], "/news/hello/");
}

#[test]
fn all_errors_are_collected() {
    let dir = site(
        "",
        &[
            ("a.typ", "#let x ="),
            ("b.typ", "#metadata((slug: \"Bad Slug\"))<frontmatter>"),
            ("c.typ", "#metadata((draft: \"no\"))<frontmatter>"),
            ("d.typ", "Fine"),
        ],
    );
    let compilation = load(dir.path()).compile();
    assert!(!compilation.succeeded());
    assert_eq!(compilation.pages.len(), 1);
    let messages: Vec<&str> = compilation
        .errors
        .iter()
        .map(|e| e.message.as_str())
        .collect();
    assert_eq!(messages.len(), 3, "{messages:#?}");
    assert!(messages[0].starts_with("expected expression"));
    assert_eq!(
        compilation.errors[0].location.as_ref().unwrap().file,
        "content/a.typ"
    );
    assert_eq!(
        messages[1],
        "content/b.typ: the slug `Bad Slug` is not URL-friendly; use `bad-slug`"
    );
    assert!(messages[2].starts_with("frontmatter field `draft`"));
}

#[test]
fn slugs_can_cause_conflicts() {
    let dir = site(
        "",
        &[
            ("a.typ", "#metadata((slug: \"b\"))<frontmatter>"),
            ("b.typ", "B"),
        ],
    );
    let compilation = load(dir.path()).compile();
    let messages: Vec<&str> = compilation
        .errors
        .iter()
        .map(|e| e.message.as_str())
        .collect();
    assert_eq!(
        messages,
        ["several pages have the URL `/b/`: content/a.typ content/b.typ"]
    );
}

#[test]
fn frontmatter_lang_must_match_the_path() {
    let dir = site(
        "languages = [\"en\", \"tr\"]",
        &[
            ("ok.tr.typ", "#metadata((lang: \"tr\"))<frontmatter>"),
            ("bad.typ", "#metadata((lang: \"tr\"))<frontmatter>"),
        ],
    );
    let compilation = load(dir.path()).compile();
    assert_eq!(compilation.errors.len(), 1, "{:#?}", compilation.errors);
    assert!(
        compilation.errors[0]
            .message
            .starts_with("content/bad.typ: the frontmatter says `lang: \"tr\"`"),
    );
    assert_eq!(compilation.pages[0].url, "/tr/ok/");
}

#[test]
fn custom_taxonomies_are_checked() {
    let dir = site(
        "[taxonomies]\nseries = {}",
        &[
            ("a.typ", "#metadata((series: (\"x\", \"y\")))<frontmatter>"),
            ("b.typ", "#metadata((series: 3))<frontmatter>"),
        ],
    );
    let compilation = load(dir.path()).compile();
    assert_eq!(compilation.pages[0].meta.terms["series"], ["x", "y"]);
    assert_eq!(
        compilation.errors[0].message,
        "content/b.typ: frontmatter field `series` must be a string or an array of strings, \
         like `(\"a\", \"b\")`"
    );
}

#[test]
fn warnings_are_kept() {
    let dir = site("", &[("a.typ", "#figure.caption[x]")]);
    let compilation = load(dir.path()).compile();
    assert!(compilation.succeeded());
    assert_eq!(compilation.warnings.len(), 1);
}

#[test]
fn load_errors() {
    let dir = tempfile::tempdir().unwrap();
    assert!(matches!(
        Site::load(dir.path(), &options()),
        Err(LoadError::Config(_))
    ));
    let dir = site("", &[("!!!.typ", "")]);
    let err = Site::load(dir.path(), &options()).err().unwrap();
    assert_eq!(
        err.to_string(),
        "content/!!!.typ: `!!!` has no letters or digits to make a URL from"
    );
}

#[test]
fn results_do_not_depend_on_parallelism() {
    let pages: Vec<(String, String)> = (0..20)
        .map(|i| (format!("p{i:02}.typ"), format!("= Page {i}\nText {i}")))
        .collect();
    let refs: Vec<(&str, &str)> = pages
        .iter()
        .map(|(p, s)| (p.as_str(), s.as_str()))
        .collect();
    let dir = site("", &refs);
    let mut serial = options();
    serial.jobs = Some(1);
    let one = Site::load(dir.path(), &serial).unwrap().compile();
    let many = load(dir.path()).compile();
    let html = |c: &tfw_site::Compilation| -> Vec<String> {
        c.pages
            .iter()
            .map(|p| tfw_html::serialize(&p.page.body))
            .collect()
    };
    assert_eq!(html(&one), html(&many));
    assert_eq!(one.index, many.index);
}
