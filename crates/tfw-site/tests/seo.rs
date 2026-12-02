//! Open Graph and Twitter cards (and, later, JSON-LD).

use std::fs;
use std::path::Path;

use tfw_site::output::{Output, OutputFile};
use tfw_site::{LoadOptions, Site, SiteOptions};

fn site(config: &str, files: &[(&str, &[u8])]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("site.toml"),
        format!(
            "schema_version = 1\ntitle = \"Site & Co\"\nbase_url = \"https://example.com/blog/\"\n\
             {config}\n"
        ),
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("content")).unwrap();
    fs::write(dir.path().join("content/index.typ"), "Home").unwrap();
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
        .push(tfw_site::config::Override::new(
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
        other => panic!("`{path}`: {other:?}"),
    }
}

/// The `<meta>` lines of a page's head that are about previews.
fn previews(html: &str) -> Vec<&str> {
    html.lines()
        .filter(|line| {
            line.contains("property=\"og:")
                || line.contains("property=\"article:")
                || line.contains("name=\"twitter:")
                || line.contains("name=\"author\"")
        })
        .collect()
}

const POST: &str = "#metadata((title: \"Post\", summary: \"About <it>\", \
    date: datetime(year: 2026, month: 12, day: 1), updated: datetime(year: 2026, month: 12, day: 2), \
    tags: (\"Typst\", \"web\"), categories: \"web\", author: (\"Ada\", \"Can\"), \
    image: \"card.png\"))<frontmatter>\nText.";

#[test]
fn an_article_with_its_own_image() {
    let dir = site(
        "default_lang = \"en-US\"\n[seo]\ntwitter = \"tfw_site\"\n",
        &[
            ("content/news/post.typ", POST.as_bytes()),
            ("content/news/card.png", b"not really a png"),
        ],
    );
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    let html = text(&output, "news/post/index.html");
    assert_eq!(
        previews(&html),
        [
            "<meta name=\"author\" content=\"Ada, Can\">",
            "<meta property=\"og:type\" content=\"article\">",
            "<meta property=\"og:title\" content=\"Post\">",
            "<meta property=\"og:url\" content=\"https://example.com/blog/news/post/\">",
            "<meta property=\"og:site_name\" content=\"Site &amp; Co\">",
            "<meta property=\"og:description\" content=\"About &lt;it&gt;\">",
            "<meta property=\"og:locale\" content=\"en_US\">",
            "<meta property=\"og:image\" content=\"https://example.com/blog/news/card.png\">",
            "<meta property=\"article:published_time\" content=\"2026-12-01T00:00:00Z\">",
            "<meta property=\"article:modified_time\" content=\"2026-12-02T00:00:00Z\">",
            "<meta property=\"article:author\" content=\"Ada\">",
            "<meta property=\"article:author\" content=\"Can\">",
            "<meta property=\"article:tag\" content=\"web\">",
            "<meta property=\"article:tag\" content=\"Typst\">",
            "<meta name=\"twitter:card\" content=\"summary_large_image\">",
            "<meta name=\"twitter:site\" content=\"@tfw_site\">",
        ]
    );
    // The image is published as it is, next to the page.
    match output.files.get("news/card.png") {
        Some(OutputFile::Data(data)) => assert_eq!(&data[..], b"not really a png"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn other_pages_are_websites_with_the_default_image() {
    let dir = site(
        "author = \"Ada\"\n[seo]\nimage = \"/card.png\"\n",
        &[("static/card.png", b"png"), ("content/about.typ", b"About")],
    );
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    let html = text(&output, "about/index.html");
    assert_eq!(
        previews(&html),
        [
            "<meta name=\"author\" content=\"Ada\">",
            "<meta property=\"og:type\" content=\"website\">",
            "<meta property=\"og:title\" content=\"Site &amp; Co\">",
            "<meta property=\"og:url\" content=\"https://example.com/blog/about/\">",
            "<meta property=\"og:site_name\" content=\"Site &amp; Co\">",
            "<meta property=\"og:image\" content=\"https://example.com/blog/card.png\">",
            "<meta name=\"twitter:card\" content=\"summary_large_image\">",
        ]
    );
}

#[test]
fn images_must_exist() {
    // A site path is checked like a link; a file must be readable.
    let dir = site(
        "[seo]\nimage = \"/missing.png\"\n",
        &[(
            "content/a.typ",
            b"#metadata((image: \"nope.jpg\"))<frontmatter>\nA",
        )],
    );
    let errors = build(dir.path()).unwrap_err();
    assert!(
        errors
            .iter()
            .any(|e| e.contains("content/a.typ") && e.contains("cannot read `content/nope.jpg`")),
        "{errors:#?}"
    );
    let dir = site("[seo]\nimage = \"/missing.png\"\n", &[]);
    let errors = build(dir.path()).unwrap_err();
    assert!(
        errors
            .iter()
            .any(|e| e.contains("broken link `https://example.com/blog/missing.png`")),
        "{errors:#?}"
    );
}

#[test]
fn bad_images_are_errors() {
    for image in ["//cdn.org/a.png", "ftp://x.org/a.png", "../../../a.png"] {
        let source = format!("#metadata((image: \"{image}\"))<frontmatter>\nA");
        let dir = site("", &[("content/a.typ", source.as_bytes())]);
        let errors = build(dir.path()).unwrap_err();
        assert!(
            errors
                .iter()
                .any(|e| e.contains("content/a.typ") && e.contains("field `image` must be")),
            "{image}: {errors:#?}"
        );
    }
}

#[test]
fn bad_settings_are_errors() {
    for (config, message) in [
        ("[seo]\nimage = \"card.png\"\n", "seo: `image` must be"),
        ("[seo]\ntwitter = \"@a b\"\n", "seo: `twitter` must be"),
        ("[seo]\ntwitter = \"@\"\n", "seo: `twitter` must be"),
        ("[seo]\nfacebook = \"x\"\n", "facebook"),
    ] {
        let dir = site(config, &[]);
        let errors = build(dir.path()).unwrap_err();
        assert!(
            errors.iter().any(|e| e.contains(message)),
            "{config}: {errors:#?}"
        );
    }
}
