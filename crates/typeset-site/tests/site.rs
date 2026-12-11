//! Compiling every page of a site and building the site index.

use std::fs;
use std::path::Path;

use typeset_site::{LoadError, LoadOptions, Site, SiteOptions};

/// A site with `site.toml` (plus `config`) and the given pages.
fn site(config: &str, pages: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("site.toml"),
        if config.contains("base_url") {
            format!("schema_version = 1\ntitle = \"T\"\n{config}")
        } else {
            format!(
                "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com\"\n{config}"
            )
        },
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
        // 2027-01-01: after every date in these tests.
        now: Some(1_798_761_600),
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
        typeset_html::serialize(&compilation.pages[0].page.body),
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
    let html = |c: &typeset_site::Compilation| -> Vec<String> {
        c.pages
            .iter()
            .map(|p| typeset_html::serialize(&p.page.body))
            .collect()
    };
    assert_eq!(html(&one), html(&many));
    assert_eq!(one.index, many.index);
}

const IMPORT: &str = "#import \"@typeset/web:0.1.0\": site, page, pages, page-link\n";

/// The HTML body of the page compiled from `content/<path>`.
fn body(compilation: &typeset_site::Compilation, path: &str) -> String {
    let page = compilation
        .pages
        .iter()
        .find(|p| p.source.path == Path::new("content").join(path))
        .unwrap_or_else(|| panic!("no page {path}: {:#?}", compilation.errors));
    typeset_html::serialize(&page.page.body)
}

#[test]
fn pages_can_list_the_site() {
    let dir = site(
        "",
        &[
            (
                "index.typ",
                &format!(
                    "{IMPORT}#site.title: #for p in pages() [#p.url (#p.title) ]\n\n\
                     #let first = pages().find(p => p.title == \"First\")\n\
                     #if first != none [#first.date.display(\"[day].[month].[year]\")]"
                ),
            ),
            (
                "news/first.typ",
                "#metadata((title: \"First\", slug: \"one\", \
                 date: datetime(year: 2026, month: 12, day: 1)))<frontmatter>",
            ),
            ("about.typ", "#metadata((title: \"About\"))<frontmatter>"),
        ],
    );
    let compilation = load(dir.path()).compile();
    assert!(compilation.succeeded(), "{:#?}", compilation.errors);
    assert_eq!(
        body(&compilation, "index.typ"),
        "<p>T: / () /about/ (About) /news/one/ (First)</p>\n<p>01.12.2026</p>"
    );
}

#[test]
fn a_page_knows_itself() {
    let dir = site(
        "base_url = \"https://example.com/blog\"",
        &[(
            "news/first.typ",
            &format!(
                "#metadata((title: \"First\", slug: \"one\"))<frontmatter>\n{IMPORT}\
                 #let me = page()\n#me.url #me.path #me.lang #me.title"
            ),
        )],
    );
    let compilation = load(dir.path()).compile();
    assert!(compilation.succeeded(), "{:#?}", compilation.errors);
    assert_eq!(
        body(&compilation, "news/first.typ"),
        "<p>/blog/news/one/ /content/news/first.typ en First</p>"
    );
    // The site index itself stays relative to `base_url`.
    assert_eq!(compilation.index.pages[0].url, "/news/one/");
}

#[test]
fn pages_have_authors() {
    let dir = site(
        "author = \"Ada\"\n",
        &[
            (
                "index.typ",
                &format!("{IMPORT}#for p in pages() [#p.url: #p.authors.join(\", \"). ]"),
            ),
            ("a.typ", "#metadata((author: \"Bob\"))<frontmatter>"),
            (
                "b.typ",
                "#metadata((author: (\"Bob\", \"Cy\")))<frontmatter>",
            ),
        ],
    );
    let compilation = load(dir.path()).compile();
    assert!(compilation.succeeded(), "{:#?}", compilation.errors);
    assert_eq!(
        body(&compilation, "index.typ"),
        "<p>/: Ada. /a/: Bob. /b/: Bob, Cy.</p>"
    );
}

#[test]
fn page_links_become_urls() {
    let dir = site(
        "base_url = \"https://example.com/blog/\"",
        &[
            (
                "news/a.typ",
                &format!(
                    "{IMPORT}#page-link(\"b.typ\")[B] #page-link(\"../about.typ#team\")[Team] \
                     #page-link(\"/content/index.typ\")[Home] #page-link(\"b.typ\")"
                ),
            ),
            ("news/b.typ", "#metadata((slug: \"bee\"))<frontmatter>"),
            ("about.typ", "About"),
            ("index.typ", "Home"),
        ],
    );
    let compilation = load(dir.path()).compile();
    assert!(compilation.succeeded(), "{:#?}", compilation.errors);
    assert_eq!(
        body(&compilation, "news/a.typ"),
        "<p><a href=\"/blog/news/bee/\">B</a> <a href=\"/blog/about/#team\">Team</a> \
         <a href=\"/blog/\">Home</a> <a href=\"/blog/news/bee/\">b.typ</a></p>"
    );
}

#[test]
fn broken_page_links_are_errors() {
    let dir = site(
        "",
        &[(
            "a.typ",
            &format!("{IMPORT}#page-link(\"missing.typ\")[x] #page-link(\"../../x.typ\")[y]"),
        )],
    );
    let compilation = load(dir.path()).compile();
    let messages: Vec<&str> = compilation
        .errors
        .iter()
        .map(|e| e.message.as_str())
        .collect();
    assert_eq!(
        messages,
        [
            "content/a.typ: page-link to `missing.typ`: there is no page compiled from \
             `content/missing.typ`",
            "content/a.typ: page-link to `../../x.typ`: there is no page compiled from \
             `../../x.typ`",
        ]
    );
}

#[test]
fn a_frontmatter_must_not_depend_on_the_site_data() {
    let dir = site(
        "",
        &[
            (
                "a.typ",
                &format!(
                    "{IMPORT}#metadata((title: \"x\", other: pages().map(p => p.title)))<frontmatter>"
                ),
            ),
            ("b.typ", "#metadata((title: \"B\"))<frontmatter>"),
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
        [
            "content/a.typ: the frontmatter changes with the site data; it must not use \
             `page()` or `pages()`"
        ]
    );
}

#[test]
fn a_page_failing_without_site_data_gets_a_second_chance() {
    let dir = site(
        "",
        &[
            (
                "index.typ",
                &format!("{IMPORT}#pages().filter(p => p.title != none).first().title"),
            ),
            ("b.typ", "#metadata((title: \"B\"))<frontmatter>"),
        ],
    );
    let compilation = load(dir.path()).compile();
    assert!(compilation.succeeded(), "{:#?}", compilation.errors);
    assert_eq!(body(&compilation, "index.typ"), "<p>B</p>");
}
