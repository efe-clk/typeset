//! Multilingual sites: translations (`page.translations`, `hreflang`, the
//! sitemap) and the page's language in Typst.

use std::fs;
use std::path::Path;

use typeset_site::output::{Output, OutputFile};
use typeset_site::{LoadOptions, Site, SiteOptions};

const LANGUAGES: &str = "default_lang = \"tr\"\nlanguages = [\"tr\", \"en\", \"de\"]\n";

fn site(config: &str, files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("site.toml"),
        format!(
            "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/blog/\"\n{config}\n"
        ),
    )
    .unwrap();
    for (path, data) in files {
        let path = dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, data).unwrap();
    }
    dir
}

fn build(root: &Path) -> Result<Output, Vec<String>> {
    let mut options = SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        offline: true,
        now: Some(1_798_761_600),
        ..SiteOptions::default()
    };
    options
        .config
        .overrides
        .push(typeset_site::config::Override::new(
            "test",
            "build.minify",
            false,
        ));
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
        Some(OutputFile::Page { html, .. }) => html.to_string(),
        Some(OutputFile::Data(data)) => String::from_utf8(data.to_vec()).unwrap(),
        other => panic!("`{path}`: {other:?}"),
    }
}

/// The `hreflang` links of a page's head, as `lang url`.
fn hreflang(html: &str) -> Vec<String> {
    html.lines()
        .filter_map(|line| {
            let rest = line.strip_prefix("<link rel=\"alternate\" hreflang=\"")?;
            let (lang, rest) = rest.split_once("\" href=\"")?;
            let url = rest.strip_suffix("\">")?;
            Some(format!("{lang} {url}"))
        })
        .collect()
}

/// A template that lists `page.translations`.
const LIST: &str = "{% for t in page.translations %}[{{ t.lang }} {{ t.url }} {{ t.title }}]\
    {% endfor %}";

fn titled(title: &str) -> String {
    format!("#metadata((title: \"{title}\"))<frontmatter>\nText")
}

#[test]
fn pages_are_linked_by_path_and_by_translation_key() {
    let dir = site(
        LANGUAGES,
        &[
            ("templates/page.html", LIST),
            ("content/index.typ", &titled("Ana sayfa")),
            ("content/en/index.typ", &titled("Home")),
            // The same path: a language folder and a file name suffix.
            ("content/notes/x.typ", &titled("X tr")),
            ("content/en/notes/x.typ", &titled("X en")),
            ("content/notes/x.de.typ", &titled("X de")),
            // Different names, one key.
            (
                "content/hakkinda.typ",
                "#metadata((title: \"Hakkında\", translation_key: \"about\"))<frontmatter>\nA",
            ),
            (
                "content/en/about.typ",
                "#metadata((title: \"About\", translation_key: \"about\"))<frontmatter>\nA",
            ),
            // No translation.
            ("content/only.typ", &titled("Only")),
        ],
    );
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    assert_eq!(text(&output, "index.html"), "[en /blog/en/ Home]");
    // In the order of `languages`.
    assert_eq!(
        text(&output, "en/notes/x/index.html"),
        "[tr /blog/notes/x/ X tr][de /blog/de/notes/x/ X de]"
    );
    assert_eq!(
        text(&output, "en/about/index.html"),
        "[tr /blog/hakkinda/ Hakkında]"
    );
    assert_eq!(text(&output, "only/index.html"), "");
}

#[test]
fn hreflang_lists_every_language_and_the_default() {
    let dir = site(
        LANGUAGES,
        &[
            ("content/index.typ", &titled("Ana sayfa")),
            ("content/x.typ", &titled("X")),
            ("content/en/x.typ", &titled("X")),
            ("content/de/x.typ", &titled("X")),
            ("content/y.typ", &titled("Y")),
            // A translation kept out of search engines is no alternate.
            (
                "content/en/y.typ",
                "#metadata((title: \"Y\", noindex: true))<frontmatter>\nY",
            ),
            ("content/z.typ", &titled("Z")),
        ],
    );
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    let expected = [
        "tr https://example.com/blog/x/",
        "en https://example.com/blog/en/x/",
        "de https://example.com/blog/de/x/",
        "x-default https://example.com/blog/x/",
    ];
    assert_eq!(hreflang(&text(&output, "x/index.html")), expected);
    assert_eq!(hreflang(&text(&output, "de/x/index.html")), expected);
    assert!(hreflang(&text(&output, "y/index.html")).is_empty());
    assert!(hreflang(&text(&output, "en/y/index.html")).is_empty());
    assert!(hreflang(&text(&output, "z/index.html")).is_empty());

    let sitemap = text(&output, "sitemap.xml");
    assert!(sitemap.contains(" xmlns:xhtml=\"http://www.w3.org/1999/xhtml\""));
    assert!(sitemap.contains(
        "<url><loc>https://example.com/blog/en/x/</loc>\
         <xhtml:link rel=\"alternate\" hreflang=\"tr\" href=\"https://example.com/blog/x/\"/>\
         <xhtml:link rel=\"alternate\" hreflang=\"en\" href=\"https://example.com/blog/en/x/\"/>\
         <xhtml:link rel=\"alternate\" hreflang=\"de\" href=\"https://example.com/blog/de/x/\"/>\
         <xhtml:link rel=\"alternate\" hreflang=\"x-default\" href=\"https://example.com/blog/x/\"/>\
         </url>"
    ));
    assert!(sitemap.contains("<url><loc>https://example.com/blog/z/</loc></url>"));
}

#[test]
fn lists_and_terms_are_linked_across_languages() {
    let post = |tag: &str| {
        format!(
            "#metadata((title: \"P\", date: datetime(year: 2026, month: 1, day: 1), \
             tags: \"{tag}\"))<frontmatter>\nP"
        )
    };
    let dir = site(
        &format!("{LANGUAGES}[taxonomies]\ntags = {{}}\n"),
        &[
            ("templates/collection.html", LIST),
            ("templates/taxonomy.html", LIST),
            ("templates/term.html", LIST),
            ("content/index.typ", "Home"),
            ("content/news/_collection.toml", "title = \"Haberler\"\n"),
            ("content/news/a.typ", &post("Typst")),
            ("content/en/news/a.typ", &post("Typst")),
            ("content/en/news/b.typ", &post("Web")),
        ],
    );
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    assert_eq!(
        text(&output, "news/index.html"),
        "[en /blog/en/news/ Haberler]"
    );
    assert_eq!(text(&output, "tags/index.html"), "[en /blog/en/tags/ tags]");
    assert_eq!(
        text(&output, "en/tags/typst/index.html"),
        "[tr /blog/tags/typst/ Typst]"
    );
    assert_eq!(text(&output, "en/tags/web/index.html"), "");
}

#[test]
fn typst_pages_see_their_translations() {
    let dir = site(
        LANGUAGES,
        &[
            (
                "content/index.typ",
                "#import \"@typeset/web:0.1.0\": page\n\
                 #context for t in page().translations [#t.lang #t.url]",
            ),
            ("content/en/index.typ", "Home"),
        ],
    );
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    assert!(text(&output, "index.html").contains("en /blog/en/"));
}

#[test]
fn one_key_twice_in_a_language_is_an_error() {
    let keyed = "#metadata((translation_key: \"k\"))<frontmatter>\nA";
    let dir = site(
        LANGUAGES,
        &[
            ("content/index.typ", "Home"),
            ("content/a.typ", keyed),
            ("content/b.typ", keyed),
        ],
    );
    let errors = build(dir.path()).unwrap_err();
    assert_eq!(
        errors,
        [
            "`content/a.typ`, `content/b.typ` have the same `translation_key` (`k`) in one \
             language (`tr`); a page has at most one translation per language"
        ]
    );
}

#[test]
fn a_site_with_one_language_has_no_translations() {
    let dir = site(
        "",
        &[
            ("templates/page.html", LIST),
            ("content/index.typ", "Home"),
            ("content/en/index.typ", "Home"),
        ],
    );
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    assert_eq!(text(&output, "en/index.html"), "");
    assert!(!text(&output, "sitemap.xml").contains("xhtml"));
}

#[test]
fn typst_gets_the_language_of_the_page() {
    let body = "#context [#text.lang/#repr(text.region)] \"quoted\"";
    let dir = site(
        "default_lang = \"tr\"\nlanguages = [\"tr\", \"de\", \"en-GB\"]\n",
        &[
            ("templates/page.html", "{{ page.content }}"),
            ("content/index.typ", body),
            ("content/de/index.typ", body),
            ("content/en-GB/index.typ", body),
            // The page's own setting wins.
            (
                "content/x.typ",
                "#set text(lang: \"fr\")\n#context text.lang",
            ),
        ],
    );
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    assert_eq!(text(&output, "index.html"), "<p>tr/none “quoted”</p>");
    assert_eq!(text(&output, "de/index.html"), "<p>de/none „quoted“</p>");
    assert_eq!(
        text(&output, "en-GB/index.html"),
        "<p>en/\"GB\" “quoted”</p>"
    );
    // The page's `<html lang>` stays the site's; the text is marked French.
    assert_eq!(
        text(&output, "x/index.html"),
        "<p><span lang=\"fr\">fr</span></p>"
    );
}

#[test]
fn each_language_has_its_own_title_and_menus() {
    let config = "default_lang = \"tr\"\nlanguages = [\"tr\", \"en\"]\n\
        menu.main = [{ title = \"Yazılar\", url = \"/\" }]\n\
        menu.footer = [{ title = \"Künye\", url = \"/\" }]\n\
        [lang.en]\ntitle = \"Showroom\"\n\
        menu.main = [{ title = \"Posts\", url = \"/en/posts/\" }]\n";
    let template = "{{ site.title }}|{% for name, items in site.menus | items %}{{ name }}:\
        {% for item in items %}{{ item.title }} {% endfor %}{% endfor %}";
    let typst = "#import \"@typeset/web:0.1.0\": site\n#site.title";
    let dir = site(
        config,
        &[
            ("templates/page.html", template),
            (
                "templates/collection.html",
                "{% include \"typeset/head.html\" %}",
            ),
            ("content/index.typ", typst),
            ("content/en/index.typ", typst),
            ("content/en/posts/_collection.toml", "feed = true\n"),
            (
                "content/en/posts/a.typ",
                "#metadata((title: \"A\", date: datetime(year: 2026, month: 1, day: 1)))\
                 <frontmatter>\nA",
            ),
        ],
    );
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    assert_eq!(text(&output, "index.html"), "T|footer:Künye main:Yazılar ");
    // The language's menu replaces the one of the same name only.
    assert_eq!(
        text(&output, "en/index.html"),
        "Showroom|footer:Künye main:Posts "
    );
    assert!(text(&output, "en/posts/atom.xml").contains("<title>Showroom – posts</title>"));
    let head = text(&output, "en/posts/index.html");
    assert!(head.contains("<meta property=\"og:site_name\" content=\"Showroom\">"));
    assert!(head.contains("\"name\":\"Showroom\""), "{head}");
}
