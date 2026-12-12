//! Collections: membership, sorting, pagination, list pages and
//! `collection()` in Typst.

use std::fs;
use std::path::Path;

use typeset_site::{Compilation, LoadOptions, Rendering, Site, SiteOptions};

/// A site with `site.toml` (plus `config`) and the given files, relative to
/// the site root.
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

fn options() -> SiteOptions {
    SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        offline: true,
        // 2027-01-01: after every date in these tests.
        now: Some(1_798_761_600),
        ..SiteOptions::default()
    }
}

fn build(root: &Path) -> (Compilation, Rendering) {
    let site = Site::load(root, &options()).unwrap_or_else(|err| panic!("{err}"));
    let compilation = site.compile();
    let rendering = site.render(&compilation);
    (compilation, rendering)
}

/// A page with a title and an optional date (`y-m-d`) and weight.
fn post(title: &str, date: Option<(i32, u8, u8)>, weight: Option<i64>) -> String {
    let mut fields = format!("title: \"{title}\"");
    if let Some((y, m, d)) = date {
        fields += &format!(", date: datetime(year: {y}, month: {m}, day: {d})");
    }
    if let Some(weight) = weight {
        fields += &format!(", weight: {weight}");
    }
    format!("#metadata(({fields}))<frontmatter>\n{title}")
}

/// The titles of a collection's pages, in order.
fn titles(compilation: &Compilation, name: &str, lang: &str) -> Vec<String> {
    let collection = compilation
        .collections
        .iter()
        .find(|c| c.name == name && c.lang == lang)
        .unwrap_or_else(|| panic!("no collection {name} ({lang})"));
    collection
        .pages
        .iter()
        .map(|&i| compilation.index.pages[i].title.clone().unwrap_or_default())
        .collect()
}

/// The rendered page at `url`.
fn html<'a>(rendering: &'a Rendering, url: &str) -> &'a str {
    rendering
        .pages
        .iter()
        .find(|page| page.url == url)
        .unwrap_or_else(|| panic!("no page at {url}"))
        .html
        .as_ref()
}

#[test]
fn sorting() {
    let files = |config: &str| {
        vec![
            (
                "content/news/_collection.toml".to_owned(),
                config.to_owned(),
            ),
            (
                "content/news/a.typ".to_owned(),
                post("Beta", Some((2026, 1, 5)), Some(2)),
            ),
            (
                "content/news/b.typ".to_owned(),
                post("alpha", Some((2026, 3, 1)), Some(1)),
            ),
            (
                "content/news/c.typ".to_owned(),
                post("Gamma", None, Some(1)),
            ),
            (
                "content/news/d.typ".to_owned(),
                post("Delta", Some((2026, 1, 5)), None),
            ),
        ]
    };
    let cases = [
        ("", ["alpha", "Beta", "Delta", "Gamma"]),
        ("order = \"asc\"", ["Beta", "Delta", "alpha", "Gamma"]),
        ("sort_by = \"weight\"", ["Delta", "alpha", "Gamma", "Beta"]),
        ("sort_by = \"title\"", ["alpha", "Beta", "Delta", "Gamma"]),
        (
            "sort_by = \"title\"\norder = \"desc\"",
            ["Gamma", "Delta", "Beta", "alpha"],
        ),
    ];
    for (config, expected) in cases {
        let files = files(config);
        let refs: Vec<(&str, &str)> = files
            .iter()
            .map(|(p, s)| (p.as_str(), s.as_str()))
            .collect();
        let dir = site("", &refs);
        let (compilation, _) = build(dir.path());
        assert_eq!(titles(&compilation, "news", "en"), expected, "{config}");
    }
}

/// Titles are in the order of the language's alphabet (`ç` after `c`, not
/// after `z`) wherever the site sorts them: in a collection, a menu and the
/// `sections`, and in `pages()` of templates and of Typst.
#[test]
fn titles_are_in_the_order_of_the_language() {
    let languages: [(&str, &[&str]); 3] = [
        (
            "tr",
            &[
                "Cebir",
                "çerçeve",
                "Dizgi",
                "Isı",
                "İplik",
                "Sayı",
                "şiir",
                "Ünlü",
                "Zarf",
            ],
        ),
        ("de", &["Angel", "Ängste", "Igel", "Öl", "Zebra"]),
        ("sv", &["Angel", "Igel", "Zebra", "Ängel", "Öl"]),
    ];
    let mut files = vec![
        (
            "content/words/_collection.toml".to_owned(),
            "title = \"0\"\nsort_by = \"title\"".to_owned(),
        ),
        (
            "templates/page.html".to_owned(),
            "{% macro list(items) %}{{ items | map(attribute=\"title\") | join(\" \") }}{% endmacro %}\
             {{ list(site.menus.words) }}|{{ list(sections) }}|\
             {{ list(pages(collection=\"words\", sort=\"title\")) }}|\
             {{ list(pages(collection=\"words\", sort=\"-title\")) }}|{{ page.content }}"
                .to_owned(),
        ),
    ];
    for (lang, words) in languages {
        files.push((
            format!("content/{lang}/index.typ"),
            "#import \"@typeset/web:0.1.0\": pages\n\
             #let list(sort) = pages(collection: \"words\", sort: sort).map(p => p.title).join(\" \")\n\
             #list(\"title\")|#list(\"-title\")"
                .to_owned(),
        ));
        for (i, word) in words.iter().enumerate() {
            // The paths are in the opposite order.
            let n = words.len() - i;
            files.push((
                format!("content/{lang}/words/{n}.typ"),
                format!("#metadata((title: \"{word}\", menu: \"words\"))<frontmatter>"),
            ));
            files.push((
                format!("content/{lang}/s{n}/_collection.toml"),
                format!("title = \"{word}\""),
            ));
            files.push((format!("content/{lang}/s{n}/a.typ"), "A".to_owned()));
        }
    }
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(path, text)| (path.as_str(), text.as_str()))
        .collect();
    let dir = site("languages = [\"en\", \"tr\", \"de\", \"sv\"]", &files);
    let (compilation, rendering) = build(dir.path());
    assert!(compilation.errors.is_empty(), "{:#?}", compilation.errors);
    assert!(rendering.errors.is_empty(), "{:#?}", rendering.errors);
    for (lang, words) in languages {
        assert_eq!(titles(&compilation, "words", lang), words, "{lang}");
        let up = words.join(" ");
        let down: Vec<&str> = words.iter().rev().copied().collect();
        let down = down.join(" ");
        assert_eq!(
            html(&rendering, &format!("/{lang}/")).trim_end(),
            format!("{up}|0 {up}|{up}|{down}|<p>{up}|{down}</p>"),
            "{lang}: menu|sections|pages()|pages(-)|Typst"
        );
    }
}

#[test]
fn members_and_list_pages() {
    let dir = site(
        "",
        &[
            ("content/news/_collection.toml", "sort_by = \"title\""),
            (
                "content/news/index.typ",
                "#metadata((title: \"News\"))<frontmatter>\nLatest news.",
            ),
            ("content/news/a.typ", &post("A", None, None)),
            ("content/news/2026/b.typ", &post("B", None, None)),
            ("content/news/2026/index.typ", &post("Year", None, None)),
            ("content/news/notes/_collection.toml", ""),
            ("content/news/notes/n.typ", &post("N", None, None)),
            ("content/about.typ", &post("About", None, None)),
        ],
    );
    let (compilation, rendering) = build(dir.path());
    assert!(compilation.succeeded(), "{:#?}", compilation.errors);
    assert!(rendering.errors.is_empty(), "{:#?}", rendering.errors);
    assert_eq!(titles(&compilation, "news", "en"), ["A", "B", "Year"]);
    assert_eq!(titles(&compilation, "news/notes", "en"), ["N"]);

    assert_eq!(
        html(&rendering, "/news/"),
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>News · T</title>\n<link rel=\"canonical\" href=\"https://example.com/news/\">\n\
         <meta property=\"og:type\" content=\"website\">\n\
         <meta property=\"og:title\" content=\"News\">\n\
         <meta property=\"og:url\" content=\"https://example.com/news/\">\n\
         <meta property=\"og:site_name\" content=\"T\">\n\
         <meta name=\"twitter:card\" content=\"summary\">\n\
         <script type=\"application/ld+json\">{\"@context\":\"https://schema.org\",\"@graph\":[\
         {\"@type\":\"BreadcrumbList\",\"itemListElement\":[{\"@type\":\"ListItem\",\
         \"position\":1,\"name\":\"T\",\"item\":\"https://example.com/\"},\
         {\"@type\":\"ListItem\",\"position\":2,\"name\":\"News\",\
         \"item\":\"https://example.com/news/\"}]}]}</script>\n\n\
         </head>\n<body>\n<header>\n<a href=\"/\">T</a>\n\
         <link rel=\"stylesheet\" href=\"/pagefind/pagefind-component-ui.css\">\n\
         <script src=\"/pagefind/pagefind-component-ui.js\" type=\"module\"></script>\n\
         <pagefind-searchbox></pagefind-searchbox>\n\
         </header>\n<main id=\"main\" data-pagefind-body>\n\n\
         <section class=\"collection\">\n<h1>News</h1>\n<p>Latest news.</p>\n\
         <ul class=\"collection-pages\">\n\
         <li><a href=\"/news/a/\">A</a></li>\n\
         <li><a href=\"/news/2026/b/\">B</a></li>\n\
         <li><a href=\"/news/2026/\">Year</a></li>\n\
         </ul>\n</section>\n\n</main>\n</body>\n</html>"
    );
    // The nested collection has no index.typ: its list page is generated.
    assert!(html(&rendering, "/news/notes/").contains("<li><a href=\"/news/notes/n/\">N</a></li>"));
}

#[test]
fn pagination() {
    let mut files: Vec<(String, String)> = vec![(
        "content/blog/_collection.toml".into(),
        "paginate = 2\nsort_by = \"title\"\ntitle = \"Blog\"".into(),
    )];
    for i in 1..=5 {
        files.push((
            format!("content/blog/p{i}.typ"),
            post(&format!("P{i}"), None, None),
        ));
    }
    files.push((
        "templates/collection.html".into(),
        "{{ page.url }} {{ page.title }} {{ paginator.number }}/{{ paginator.total }} \
         [{% for p in paginator.pages %}{{ p.title }} {% endfor %}] \
         {{ paginator.previous }} {{ paginator.next }} {{ paginator.urls | join(',') }} \
         {{ collection.pages | length }}"
            .into(),
    ));
    let refs: Vec<(&str, &str)> = files
        .iter()
        .map(|(p, s)| (p.as_str(), s.as_str()))
        .collect();
    let dir = site("", &refs);
    let (compilation, rendering) = build(dir.path());
    assert!(compilation.succeeded(), "{:#?}", compilation.errors);
    let urls = "/blog/,/blog/page/2/,/blog/page/3/";
    assert_eq!(
        html(&rendering, "/blog/"),
        format!("/blog/ Blog 1/3 [P1 P2 ]  /blog/page/2/ {urls} 5")
    );
    assert_eq!(
        html(&rendering, "/blog/page/2/"),
        format!("/blog/page/2/ Blog 2/3 [P3 P4 ] /blog/ /blog/page/3/ {urls} 5")
    );
    assert_eq!(
        html(&rendering, "/blog/page/3/"),
        format!("/blog/page/3/ Blog 3/3 [P5 ] /blog/page/2/  {urls} 5")
    );
}

#[test]
fn pagination_urls_can_conflict_with_pages() {
    let dir = site(
        "",
        &[
            ("content/blog/_collection.toml", "paginate = 1"),
            ("content/blog/a.typ", "A"),
            ("content/blog/b.typ", "B"),
            ("content/blog/page/2.typ", "Two"),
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
        ["several pages have the URL `/blog/page/2/`: content/blog content/blog/page/2.typ"]
    );
}

#[test]
fn collections_in_typst() {
    let dir = site(
        "",
        &[
            ("content/news/_collection.toml", ""),
            ("content/news/a.typ", &post("Old", Some((2025, 1, 1)), None)),
            ("content/news/b.typ", &post("New", Some((2026, 1, 1)), None)),
            (
                "content/index.typ",
                "#import \"@typeset/web:0.1.0\": collection\n\
                 #for p in collection(\"news\") [#p.title (#p.date.year()) ]",
            ),
            (
                "content/bad.typ",
                "#import \"@typeset/web:0.1.0\": collection\n#collection(\"nws\")",
            ),
        ],
    );
    let (compilation, _) = build(dir.path());
    let home = compilation
        .pages
        .iter()
        .find(|p| p.url == "/")
        .expect("home page");
    assert_eq!(
        typeset_html::serialize(&home.page.body),
        "<p>New (2026) Old (2025)</p>"
    );
    assert_eq!(compilation.errors.len(), 1, "{:#?}", compilation.errors);
    assert!(
        compilation.errors[0]
            .message
            .contains("there is no collection `nws`; collections: news"),
        "{}",
        compilation.errors[0].message
    );
}

/// A page that reads the site data in a way that fails in pass 1 (dates
/// are still `none` there) is still listed, with its own data, on the
/// pages that read the index.
#[test]
fn pages_failing_in_pass_one_are_in_the_index() {
    let reader = "#import \"@typeset/web:0.1.0\": collection, page\n\
                  #for p in collection(\"news\") [#p.title (#p.date.year()) ]\n\
                  #page().url";
    let dir = site(
        "",
        &[
            ("content/news/_collection.toml", ""),
            ("content/news/a.typ", &post("Old", Some((2025, 1, 1)), None)),
            (
                "content/news/b.typ",
                &format!(
                    "#metadata((title: \"Reader\", date: datetime(year: 2026, month: 1, day: 1), \
                     slug: \"r\"))<frontmatter>\n{reader}"
                ),
            ),
            ("content/index.typ", reader),
        ],
    );
    let (compilation, _) = build(dir.path());
    assert!(compilation.errors.is_empty(), "{:#?}", compilation.errors);
    assert_eq!(titles(&compilation, "news", "en"), ["Reader", "Old"]);
    let body = |url: &str| {
        let page = compilation.pages.iter().find(|p| p.url == url).unwrap();
        typeset_html::serialize(&page.page.body)
    };
    assert_eq!(body("/"), "<p>Reader (2026) Old (2025) /</p>");
    // The page sees itself, with its final URL.
    assert_eq!(body("/news/r/"), "<p>Reader (2026) Old (2025) /news/r/</p>");
}

#[test]
fn collections_per_language() {
    let dir = site(
        "default_lang = \"tr\"\nlanguages = [\"tr\", \"en\"]",
        &[
            ("content/news/_collection.toml", "sort_by = \"title\""),
            (
                "content/en/news/_collection.toml",
                "sort_by = \"title\"\norder = \"desc\"",
            ),
            ("content/news/a.typ", &post("A-tr", None, None)),
            ("content/news/b.typ", &post("B-tr", None, None)),
            ("content/news/a.en.typ", &post("A-en", None, None)),
            ("content/en/news/b.typ", &post("B-en", None, None)),
            (
                "content/en/index.typ",
                "#import \"@typeset/web:0.1.0\": collection\n\
                 #collection(\"news\").map(p => p.title).join(\", \") / \
                 #collection(\"news\", lang: \"tr\").map(p => p.title).join(\", \")",
            ),
        ],
    );
    let (compilation, rendering) = build(dir.path());
    assert!(compilation.succeeded(), "{:#?}", compilation.errors);
    assert_eq!(titles(&compilation, "news", "tr"), ["A-tr", "B-tr"]);
    assert_eq!(titles(&compilation, "news", "en"), ["B-en", "A-en"]);
    let home = compilation.pages.iter().find(|p| p.url == "/en/").unwrap();
    assert_eq!(
        typeset_html::serialize(&home.page.body),
        "<p>B-en, A-en / A-tr, B-tr</p>"
    );
    assert!(html(&rendering, "/en/news/").contains("<a href=\"/en/news/b/\">B-en</a>"));
    assert!(html(&rendering, "/news/").contains("<a href=\"/news/a/\">A-tr</a>"));
}

#[test]
fn broken_collection_files() {
    let dir = site(
        "",
        &[
            ("content/a/_collection.toml", "sort = \"date\""),
            ("content/b/_collection.toml", "paginate = 0"),
            ("content/c/_collection.toml", "sort_by = \"size\""),
        ],
    );
    let err = Site::load(dir.path(), &options())
        .err()
        .unwrap()
        .to_string();
    let lines: Vec<&str> = err.lines().collect();
    assert_eq!(lines.len(), 3, "{err}");
    assert!(
        lines[0].starts_with("content/a/_collection.toml:1:1: unknown field `sort`"),
        "{err}"
    );
    assert_eq!(
        lines[1],
        "content/b/_collection.toml: `paginate` must be at least 1"
    );
    assert!(
        lines[2].starts_with("content/c/_collection.toml:1:11: unknown variant `size`"),
        "{err}"
    );
}
