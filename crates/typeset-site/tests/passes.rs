//! The site's passes over the HTML: site paths, published files and the
//! table of contents.

use std::fs;
use std::path::Path;

use typeset_site::{Compilation, LoadOptions, Rendering, Site, SiteOptions};

const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10"/></svg>"#;
const OTHER_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="20" height="10"/></svg>"#;

fn site(config: &str, files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let base = if config.contains("base_url") {
        ""
    } else {
        "base_url = \"https://example.com\"\n"
    };
    fs::write(
        dir.path().join("site.toml"),
        format!("schema_version = 1\ntitle = \"T\"\n{base}{config}"),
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
        now: Some(0),
        ..SiteOptions::default()
    };
    let site = Site::load(root, &options).unwrap_or_else(|err| panic!("{err}"));
    let compilation = site.compile();
    let rendering = site.render(&compilation);
    (compilation, rendering)
}

fn body(compilation: &Compilation, url: &str) -> String {
    let page = compilation.pages.iter().find(|p| p.url == url).unwrap();
    typeset_html::serialize(&page.page.body)
}

#[test]
fn site_paths_and_files_get_their_published_urls() {
    let dir = site(
        "base_url = \"https://example.com/blog/\"",
        &[
            (
                "content/news/a.typ",
                "#link(\"/about/\")[About] #link(\"https://typst.app\")[Typst] \
                 #image(\"photo.svg\", alt: \"P\") #image(\"/images/logo.svg\", alt: \"L\")",
            ),
            ("content/news/photo.svg", SVG),
            ("images/logo.svg", SVG),
            ("content/b.typ", "#image(\"news/photo.svg\", alt: \"P\")"),
        ],
    );
    let (compilation, _) = build(dir.path());
    assert!(compilation.succeeded(), "{:#?}", compilation.errors);
    let html = body(&compilation, "/news/a/");
    assert!(
        html.contains("<a href=\"/blog/about/\">About</a>"),
        "{html}"
    );
    assert!(
        html.contains("<a href=\"https://typst.app\">Typst</a>"),
        "{html}"
    );
    assert!(html.contains("src=\"/blog/news/photo.svg\""), "{html}");
    assert!(html.contains("src=\"/blog/images/logo.svg\""), "{html}");
    // Each file once, even when several pages use it.
    let urls: Vec<&str> = compilation.assets.iter().map(|a| a.url.as_str()).collect();
    assert_eq!(urls, ["/images/logo.svg", "/news/photo.svg"]);
    assert_eq!(&*compilation.assets[1].data, SVG.as_bytes());
}

#[test]
fn different_files_at_one_url_are_an_error() {
    let dir = site(
        "",
        &[
            ("content/a.typ", "#image(\"x.svg\", alt: \"X\")"),
            ("content/x.svg", SVG),
            ("content/b.typ", "#image(\"/x.svg\", alt: \"Y\")"),
            ("x.svg", OTHER_SVG),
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
        ["different files would be published at `/x.svg`, used by: content/b.typ"]
    );
}

#[test]
fn table_of_contents() {
    let dir = site(
        "",
        &[
            (
                "content/a.typ",
                "#set heading(numbering: \"1.1\")\n#outline()\n= Intro\n== Details $x^2$\n\
                 === Deep\n== More\n= Next <next>\n#heading(level: 7)[Very deep]",
            ),
            (
                "templates/page.html",
                "{% macro list(entries) %}{% for e in entries %}[{{ e.number }} {{ e.title }} \
                 #{{ e.id }} h{{ e.level }}{{ list(e.children) }}]{% endfor %}{% endmacro %}\
                 {{ list(page.toc) }}",
            ),
        ],
    );
    let (compilation, rendering) = build(dir.path());
    assert!(compilation.succeeded(), "{:#?}", compilation.errors);
    assert!(rendering.errors.is_empty(), "{:#?}", rendering.errors);
    assert_eq!(
        &*rendering.pages[0].html,
        "[1 Intro #intro h2[1.1 Details x2 #details-x2 h3[1.1.1 Deep #deep h4]]\
         [1.2 More #more h3]][2 Next #next h2[2.0.0.0.0.0.1 Very deep #very-deep h8]]"
    );
}
