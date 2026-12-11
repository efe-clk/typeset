//! Taxonomies: terms, term pages, term links and `terms()` in Typst.

use std::fs;
use std::path::Path;

use typeset_site::{Compilation, LoadOptions, Rendering, Site, SiteOptions};

fn site(config: &str, files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("site.toml"),
        format!("schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com\"\n{config}\n[build]\nminify = false\n"),
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("content")).unwrap();
    for (path, source) in files {
        let path = dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, source).unwrap();
    }
    dir
}

fn build(root: &Path) -> (Compilation, Rendering) {
    let options = SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        offline: true,
        // 2027-01-01: after every date in these tests.
        now: Some(1_798_761_600),
        ..SiteOptions::default()
    };
    let site = Site::load(root, &options).unwrap_or_else(|err| panic!("{err}"));
    let compilation = site.compile();
    let rendering = site.render(&compilation);
    (compilation, rendering)
}

/// A page with a title, a day in December 2026 and tags.
fn post(title: &str, day: u8, tags: &str) -> String {
    format!(
        "#metadata((title: \"{title}\", date: datetime(year: 2026, month: 12, day: {day}), \
         tags: {tags}))<frontmatter>\n{title}"
    )
}

fn html<'a>(rendering: &'a Rendering, url: &str) -> &'a str {
    rendering
        .pages
        .iter()
        .find(|page| page.url == url)
        .unwrap_or_else(|| panic!("no page at {url}"))
        .html
        .as_ref()
}

/// `name: [titles]` for each term of `taxonomy` in `lang`.
fn terms(compilation: &Compilation, taxonomy: &str, lang: &str) -> Vec<String> {
    let taxonomy = compilation
        .taxonomies
        .iter()
        .find(|t| t.name == taxonomy && t.lang == lang)
        .unwrap();
    taxonomy
        .terms
        .iter()
        .map(|term| {
            let titles: Vec<String> = term
                .pages
                .iter()
                .map(|&i| compilation.index.pages[i].title.clone().unwrap_or_default())
                .collect();
            format!("{} {}: {}", term.name, term.url, titles.join(", "))
        })
        .collect()
}

#[test]
fn terms_are_collected_and_rendered() {
    let dir = site(
        "",
        &[
            ("content/a.typ", &post("A", 1, "(\"Typst\", \"Web Sites\")")),
            ("content/b.typ", &post("B", 3, "(\"typst\",)")),
            ("content/c.typ", &post("C", 2, "\"Rust\"")),
            (
                "content/d.typ",
                "#metadata((categories: \"notes\"))<frontmatter>",
            ),
        ],
    );
    let (compilation, rendering) = build(dir.path());
    assert!(compilation.succeeded(), "{:#?}", compilation.errors);
    assert!(rendering.errors.is_empty(), "{:#?}", rendering.errors);
    assert_eq!(
        terms(&compilation, "tags", "en"),
        [
            "Rust /tags/rust/: C",
            "Typst /tags/typst/: B, A",
            "Web Sites /tags/web-sites/: A",
        ]
    );
    assert_eq!(
        terms(&compilation, "categories", "en"),
        ["notes /categories/notes/: "]
    );

    let list = html(&rendering, "/tags/");
    assert!(list.contains("<title>tags · T</title>"), "{list}");
    assert!(
        list.contains("<li><a href=\"/tags/typst/\">Typst</a> <span class=\"count\">2</span></li>"),
        "{list}"
    );
    let term = html(&rendering, "/tags/typst/");
    assert!(term.contains("<h1>Typst</h1>"), "{term}");
    assert!(
        term.contains(
            "<li><a href=\"/b/\">B</a> <time datetime=\"2026-12-03\">2026-12-03</time></li>\n\
             <li><a href=\"/a/\">A</a>"
        ),
        "{term}"
    );
}

#[test]
fn pages_link_to_their_terms() {
    let dir = site(
        "",
        &[
            (
                "content/a.typ",
                &format!(
                    "{}\n#import \"@typeset/web:0.1.0\": page\n\
                     #for t in page().term_links.tags [#link(t.url, t.name) ]",
                    post("A", 1, "(\"Typst\", \"Web Sites\")")
                ),
            ),
            (
                "templates/page.html",
                "{% for t in page.term_links.tags %}{{ t.name }}={{ t.url }};{% endfor %}",
            ),
        ],
    );
    let (compilation, rendering) = build(dir.path());
    assert!(compilation.succeeded(), "{:#?}", compilation.errors);
    let page = &compilation.pages[0];
    assert_eq!(
        typeset_html::serialize(&page.page.body),
        "<p>A <a href=\"/tags/typst/\">Typst</a> <a href=\"/tags/web-sites/\">Web Sites</a></p>"
    );
    assert_eq!(
        html(&rendering, "/a/"),
        "Typst=/tags/typst/;Web Sites=/tags/web-sites/;"
    );
}

#[test]
fn term_pages_can_be_paginated() {
    let dir = site(
        "[taxonomies]\ntags = { paginate = 2 }",
        &[
            ("content/a.typ", &post("A", 1, "\"x\"")),
            ("content/b.typ", &post("B", 2, "\"x\"")),
            ("content/c.typ", &post("C", 3, "\"x\"")),
            (
                "templates/term.html",
                "{{ term.name }} {{ paginator.number }}/{{ paginator.total }} \
                 {% for p in paginator.pages %}{{ p.title }}{% endfor %} {{ paginator.next }}",
            ),
        ],
    );
    let (_, rendering) = build(dir.path());
    assert_eq!(html(&rendering, "/tags/x/"), "x 1/2 CB /tags/x/page/2/");
    assert_eq!(html(&rendering, "/tags/x/page/2/"), "x 2/2 A ");
}

#[test]
fn terms_per_language() {
    let dir = site(
        "default_lang = \"tr\"\nlanguages = [\"tr\", \"en\"]",
        &[
            ("content/a.typ", &post("A", 1, "\"Haber\"")),
            ("content/en/a.typ", &post("A-en", 1, "\"News\"")),
        ],
    );
    let (compilation, rendering) = build(dir.path());
    assert_eq!(terms(&compilation, "tags", "tr"), ["Haber /tags/haber/: A"]);
    assert_eq!(
        terms(&compilation, "tags", "en"),
        ["News /en/tags/news/: A-en"]
    );
    assert!(html(&rendering, "/en/tags/").contains("href=\"/en/tags/news/\""));
}

#[test]
fn only_configured_taxonomies() {
    let dir = site(
        "[taxonomies]\nseries = {}",
        &[(
            "content/a.typ",
            "#metadata((title: \"A\", tags: \"ignored\", series: \"Intro\"))<frontmatter>",
        )],
    );
    let (compilation, rendering) = build(dir.path());
    assert_eq!(compilation.taxonomies.len(), 1);
    assert_eq!(
        terms(&compilation, "series", "en"),
        ["Intro /series/intro/: A"]
    );
    assert!(
        rendering
            .pages
            .iter()
            .all(|page| !page.url.starts_with("/tags/"))
    );
}

#[test]
fn terms_in_typst() {
    let dir = site(
        "",
        &[
            ("content/a.typ", &post("A", 1, "(\"Typst\", \"Rust\")")),
            ("content/b.typ", &post("B", 2, "\"Typst\"")),
            (
                "content/index.typ",
                "#import \"@typeset/web:0.1.0\": terms\n\
                 #for t in terms(\"tags\") [#t.name (#t.pages.map(p => p.title).join(\",\")) ]",
            ),
            (
                "content/bad.typ",
                "#import \"@typeset/web:0.1.0\": terms\n#terms(\"tag\")",
            ),
        ],
    );
    let (compilation, _) = build(dir.path());
    let home = compilation.pages.iter().find(|p| p.url == "/").unwrap();
    assert_eq!(
        typeset_html::serialize(&home.page.body),
        "<p>Rust (A) Typst (B,A)</p>"
    );
    assert_eq!(compilation.errors.len(), 1, "{:#?}", compilation.errors);
    assert!(
        compilation.errors[0]
            .message
            .contains("there is no taxonomy `tag`; taxonomies: categories, tags"),
        "{}",
        compilation.errors[0].message
    );
}

#[test]
fn problems() {
    let dir = site(
        "",
        &[
            ("content/a.typ", &post("A", 1, "\"!!!\"")),
            ("content/b.typ", &post("B", 1, "\"x\"")),
            ("content/tags.typ", "Tags"),
        ],
    );
    let (compilation, _) = build(dir.path());
    let messages: Vec<&str> = compilation
        .errors
        .iter()
        .map(|e| e.message.as_str())
        .collect();
    assert_eq!(
        messages,
        [
            "content/a.typ: the tags term `!!!` has no letters or digits to make a URL from",
            "several pages have the URL `/tags/`: content/tags.typ taxonomy `tags`",
        ]
    );
}

#[test]
fn taxonomies_have_titles() {
    let dir = site(
        "default_lang = \"tr\"\nlanguages = [\"tr\", \"en\"]\n\
         [taxonomies]\ntags = { title = { tr = \"Etiketler\", en = \"Tags\" } }\n\
         categories = { title = \"Kategoriler\" }\nseries = {}",
        &[
            (
                "content/a.typ",
                "#metadata((title: \"A\", tags: \"x\", categories: \"y\", series: \"z\"))<frontmatter>",
            ),
            ("content/en/a.typ", &post("A-en", 1, "\"News\"")),
            (
                "templates/taxonomy.html",
                "{{ page.title }}|{{ taxonomy.title }}|{{ taxonomies.tags.title }}",
            ),
        ],
    );
    let (_, rendering) = build(dir.path());
    assert!(rendering.errors.is_empty(), "{:#?}", rendering.errors);
    assert_eq!(html(&rendering, "/tags/"), "Etiketler|Etiketler|Etiketler");
    assert_eq!(html(&rendering, "/en/tags/"), "Tags|Tags|Tags");
    assert_eq!(
        html(&rendering, "/categories/"),
        "Kategoriler|Kategoriler|Etiketler"
    );
    // No title: its name.
    assert_eq!(html(&rendering, "/series/"), "series|series|Etiketler");
}

#[test]
fn wrong_taxonomy_titles_are_errors() {
    for (config, message) in [
        (
            "[taxonomies]\ntags = { title = { de = \"Schlagwörter\" } }",
            "taxonomy `tags`: `title` has `de`, which is not in `languages`",
        ),
        (
            "[taxonomies]\ntags = { title = \" \" }",
            "taxonomy `tags`: `title` must not be empty; leave it out instead",
        ),
    ] {
        let dir = site(config, &[]);
        let options = SiteOptions::default();
        let err = Site::load(dir.path(), &options).err().expect("an error");
        assert!(err.to_string().contains(message), "{err}");
    }
}
