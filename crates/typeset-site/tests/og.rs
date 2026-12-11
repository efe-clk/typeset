//! Open Graph images: `[build] og_images` and `templates/og.typ`.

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
            "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/\"\n\
             {config}\n[seo]\nimage = \"/card.png\"\n"
        ),
    );
    write(dir.path(), "static/card.png", "png");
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

/// The preview image of the page at `url`.
fn image<'a>(compilation: &'a Compilation, url: &str) -> Option<&'a str> {
    let page = compilation
        .pages
        .iter()
        .find(|page| page.url == url)
        .unwrap();
    page.image.as_deref()
}

/// The published file at the full URL `image`.
fn asset<'a>(compilation: &'a Compilation, image: &str) -> &'a [u8] {
    let url = image.strip_prefix("https://example.com").unwrap();
    &compilation
        .assets
        .iter()
        .find(|asset| asset.url == url)
        .unwrap_or_else(|| panic!("no asset `{url}`"))
        .data
}

/// Width and height of a PNG, from its header.
fn size(png: &[u8]) -> (u32, u32) {
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    let number = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
    (number(16), number(20))
}

const PAGES: &[(&str, &str)] = &[
    (
        "content/index.typ",
        "#metadata((title: \"Ana\"))<frontmatter>",
    ),
    (
        "content/news/first.typ",
        "#metadata((title: \"İlk\", summary: \"Özet\"))<frontmatter>",
    ),
    (
        "content/news/own.typ",
        "#metadata((title: \"Own\", image: \"/card.png\"))<frontmatter>",
    ),
    ("content/404.typ", "Yok"),
];

#[test]
fn off_by_default() {
    let dir = site("", PAGES);
    let compilation = compile(dir.path(), false);
    assert_eq!(
        image(&compilation, "/news/first/"),
        Some("https://example.com/card.png")
    );
    assert!(
        compilation
            .assets
            .iter()
            .all(|a| !a.url.starts_with("/og/"))
    );
}

#[test]
fn pages_without_their_own_image_get_one() {
    let dir = site("[build]\nog_images = true", PAGES);
    let compilation = compile(dir.path(), false);
    let first = image(&compilation, "/news/first/").unwrap();
    assert!(
        first.starts_with("https://example.com/og/news/first.") && first.ends_with(".png"),
        "{first}"
    );
    assert_eq!(size(asset(&compilation, first)), (1200, 630));
    let home = image(&compilation, "/").unwrap();
    assert!(home.starts_with("https://example.com/og/index."), "{home}");
    // A page's own image, and the 404 page, are left as they are.
    assert_eq!(
        image(&compilation, "/news/own/"),
        Some("https://example.com/card.png")
    );
    assert_eq!(
        image(&compilation, "/404.html"),
        Some("https://example.com/card.png")
    );
    let made = compilation
        .assets
        .iter()
        .filter(|a| a.url.starts_with("/og/"))
        .count();
    assert_eq!(made, 2);
}

#[test]
fn the_site_template_wins_over_the_theme_one() {
    let template = |width: u32| {
        format!(
            "#import \"@typeset/web:0.1.0\" as typeset\n#set page(width: {width}pt, height: 10pt)\n\
             #typeset.page().title"
        )
    };
    let mut files = PAGES.to_vec();
    let theme = template(100);
    files.push(("themes/plain/templates/og.typ", &theme));
    files.push(("themes/plain/templates/page.html", "{{ page.seo.image }}"));
    let dir = site("theme = \"plain\"\n[build]\nog_images = true", &files);
    let compilation = compile(dir.path(), false);
    let first = image(&compilation, "/news/first/").unwrap();
    assert_eq!(size(asset(&compilation, first)), (200, 20));

    write(dir.path(), "templates/og.typ", &template(50));
    let compilation = compile(dir.path(), false);
    let first = image(&compilation, "/news/first/").unwrap();
    assert_eq!(size(asset(&compilation, first)), (100, 20));
}

#[test]
fn a_broken_template_is_reported_once() {
    let mut files = PAGES.to_vec();
    files.push(("templates/og.typ", "#let x = ("));
    let dir = site("[build]\nog_images = true", &files);
    let compilation = load(dir.path(), false).compile();
    let messages: Vec<_> = compilation
        .errors
        .iter()
        .filter(|error| error.message.starts_with("Open Graph image of "))
        .collect();
    assert_eq!(messages.len(), 1, "{:#?}", compilation.errors);
    assert_eq!(
        messages[0].location.as_ref().unwrap().file,
        "templates/og.typ"
    );
}

#[test]
fn images_are_cached_until_what_they_read_changes() {
    let mut files = PAGES.to_vec();
    files.push(("templates/colour.txt", "#ff0000"));
    files.push((
        "templates/og.typ",
        "#import \"@typeset/web:0.1.0\" as typeset\n#set page(fill: rgb(read(\"colour.txt\").trim()))\n\
         #typeset.page().title",
    ));
    let dir = site("[build]\nog_images = true", &files);
    let clean = compile(dir.path(), false);
    let first = compile(dir.path(), true);
    let records = || {
        fs::read_dir(dir.path().join(CACHE_DIR).join("og"))
            .unwrap()
            .count()
    };
    assert_eq!(records(), 2);
    let again = compile(dir.path(), true);
    assert_eq!(clean.assets, first.assets);
    assert_eq!(first.assets, again.assets);

    // A file the template read changed: every image is made again.
    write(dir.path(), "templates/colour.txt", "#0000ff");
    let blue = compile(dir.path(), true);
    assert_ne!(image(&first, "/news/first/"), image(&blue, "/news/first/"));
    assert_eq!(blue.assets, compile(dir.path(), false).assets);

    // A page's data changed: its image is made again; the old record goes.
    write(
        dir.path(),
        "content/news/first.typ",
        "#metadata((title: \"Yeni\"))<frontmatter>",
    );
    let renamed = compile(dir.path(), true);
    assert_ne!(
        image(&blue, "/news/first/"),
        image(&renamed, "/news/first/")
    );
    assert_eq!(image(&blue, "/"), image(&renamed, "/"));
    assert_eq!(records(), 2);
}
