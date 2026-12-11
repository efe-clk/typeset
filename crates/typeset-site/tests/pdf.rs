//! PDF versions of pages: `[build] pdf`, frontmatter `pdf` and
//! `templates/pdf.typ`.

use std::fs;
use std::path::Path;

use typeset_site::cache::CACHE_DIR;
use typeset_site::{Compilation, LoadOptions, Site, SiteOptions};

fn site(config: &str, files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "site.toml",
        &format!(
            "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/blog/\"\n\
             default_lang = \"tr\"\n{config}\n"
        ),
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

fn load(root: &Path, cache: bool) -> Site {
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
    Site::load(root, &options).unwrap()
}

fn compile(root: &Path, cache: bool) -> Compilation {
    let compilation = load(root, cache).compile();
    assert!(compilation.succeeded(), "{:#?}", compilation.errors);
    compilation
}

/// Where the page at `url` has its PDF.
fn pdf_url<'a>(compilation: &'a Compilation, url: &str) -> Option<&'a str> {
    let page = compilation
        .pages
        .iter()
        .find(|page| page.url == url)
        .unwrap_or_else(|| panic!("no page `{url}`"));
    page.pdf.as_deref()
}

fn asset<'a>(compilation: &'a Compilation, url: &str) -> &'a [u8] {
    &compilation
        .assets
        .iter()
        .find(|asset| asset.url == url)
        .unwrap_or_else(|| panic!("no asset `{url}`"))
        .data
}

fn pdfs(compilation: &Compilation) -> Vec<&str> {
    let mut urls: Vec<&str> = compilation
        .assets
        .iter()
        .map(|asset| asset.url.as_str())
        .filter(|url| url.ends_with(".pdf"))
        .collect();
    urls.sort_unstable();
    urls
}

const PAGES: &[(&str, &str)] = &[
    (
        "content/index.typ",
        "#metadata((title: \"Ana\"))<frontmatter>\nMerhaba.",
    ),
    (
        "content/news/first.typ",
        "#metadata((title: \"İlk\", summary: \"Özet\"))<frontmatter>\n\
         #import \"@typeset/web:0.1.0\": page-link\n\
         = Giriş\n#page-link(\"second.typ\")[İkinci] ve yine #page-link(\"second.typ\")[o].",
    ),
    (
        "content/news/second.typ",
        "#metadata((title: \"İkinci\", pdf: false))<frontmatter>\nİki.",
    ),
    ("content/404.typ", "Yok"),
];

#[test]
fn off_by_default() {
    let dir = site("", PAGES);
    let compilation = compile(dir.path(), false);
    assert!(pdfs(&compilation).is_empty());
    assert_eq!(pdf_url(&compilation, "/news/first/"), None);
}

#[test]
fn pages_get_a_pdf_next_to_them() {
    let dir = site("[build]\npdf = true", PAGES);
    let compilation = compile(dir.path(), false);
    // Not the 404 page, not a page with `pdf: false`.
    assert_eq!(pdfs(&compilation), ["/index.pdf", "/news/first/first.pdf"]);
    assert_eq!(
        pdf_url(&compilation, "/news/first/"),
        Some("/news/first/first.pdf")
    );
    assert_eq!(pdf_url(&compilation, "/news/second/"), None);
    let pdf = asset(&compilation, "/news/first/first.pdf");
    assert!(pdf.starts_with(b"%PDF-"));
    let text = String::from_utf8_lossy(pdf);
    assert!(
        text.contains("https://example.com/blog/news/second/"),
        "the page-link is a full URL"
    );

    // The built-in page template links to it, under `base_url`'s path.
    let rendering = load(dir.path(), false).render(&compilation);
    let html = &rendering
        .pages
        .iter()
        .find(|page| page.url == "/news/first/")
        .unwrap()
        .html;
    assert!(
        html.contains("href=\"/blog/news/first/first.pdf\""),
        "{html}"
    );
    assert!(html.contains("PDF olarak"), "{html}");
}

#[test]
fn a_page_can_ask_for_one() {
    let mut files = PAGES.to_vec();
    files.push((
        "content/news/third.typ",
        "#metadata((title: \"Üç\", pdf: true))<frontmatter>\nÜç.",
    ));
    let dir = site("", &files);
    let compilation = compile(dir.path(), false);
    assert_eq!(pdfs(&compilation), ["/news/third/third.pdf"]);
}

#[test]
fn the_site_template_wins_over_the_theme_one() {
    let template = |width: u32| {
        format!("#let template(body) = {{ set page(width: {width}pt, height: 100pt); body }}")
    };
    let mut files = PAGES.to_vec();
    let theme = template(200);
    files.push(("themes/plain/templates/pdf.typ", &theme));
    files.push(("themes/plain/templates/page.html", "{{ page.content }}"));
    let dir = site("theme = \"plain\"\n[build]\npdf = true", &files);
    let width = |compilation: &Compilation| {
        let text = String::from_utf8_lossy(asset(compilation, "/index.pdf")).into_owned();
        let at = text.find("/MediaBox[").expect("a media box") + "/MediaBox[".len();
        text[at..].split(']').next().unwrap().to_owned()
    };
    let compilation = compile(dir.path(), false);
    assert_eq!(width(&compilation), "0 0 200 100");

    write(dir.path(), "templates/pdf.typ", &template(150));
    let compilation = compile(dir.path(), false);
    assert_eq!(width(&compilation), "0 0 150 100");
}

#[test]
fn a_broken_template_is_reported_once() {
    let mut files = PAGES.to_vec();
    files.push(("templates/pdf.typ", "#let x = ("));
    let dir = site("[build]\npdf = true", &files);
    let compilation = load(dir.path(), false).compile();
    let messages: Vec<_> = compilation
        .errors
        .iter()
        .filter(|error| error.message.starts_with("PDF of "))
        .collect();
    assert_eq!(messages.len(), 1, "{:#?}", compilation.errors);
    assert_eq!(
        messages[0].location.as_ref().unwrap().file,
        "templates/pdf.typ"
    );
}

#[test]
fn pdfs_are_cached_until_what_they_read_changes() {
    let dir = site("[build]\npdf = true", PAGES);
    let clean = compile(dir.path(), false);
    let first = compile(dir.path(), true);
    let records = || {
        fs::read_dir(dir.path().join(CACHE_DIR).join("pdf"))
            .unwrap()
            .count()
    };
    assert_eq!(records(), 2);
    let again = compile(dir.path(), true);
    assert_eq!(clean.assets, first.assets);
    assert_eq!(first.assets, again.assets);

    // The page changed: its PDF is made again; the old record goes.
    write(
        dir.path(),
        "content/index.typ",
        "#metadata((title: \"Ana\"))<frontmatter>\nYeni metin.",
    );
    let changed = compile(dir.path(), true);
    assert_ne!(asset(&first, "/index.pdf"), asset(&changed, "/index.pdf"));
    assert_eq!(changed.assets, compile(dir.path(), false).assets);
    assert_eq!(records(), 2);
}
