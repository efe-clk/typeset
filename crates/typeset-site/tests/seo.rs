//! Open Graph and Twitter cards (and, later, JSON-LD).

use std::fs;
use std::path::Path;

use typeset_site::output::{Output, OutputFile};
use typeset_site::{LoadOptions, Site, SiteOptions};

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
        "default_lang = \"en-US\"\n[seo]\ntwitter = \"typeset_site\"\n",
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
            "<meta name=\"twitter:site\" content=\"@typeset_site\">",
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

/// The JSON-LD of a page, parsed.
fn json_ld(html: &str) -> serde_json::Value {
    let start = html
        .find("<script type=\"application/ld+json\">")
        .unwrap_or_else(|| panic!("no JSON-LD: {html}"));
    let rest = &html[start + "<script type=\"application/ld+json\">".len()..];
    serde_json::from_str(&rest[..rest.find("</script>").unwrap()]).unwrap()
}

#[test]
fn json_ld_of_homes_articles_and_other_pages() {
    let dir = site(
        "default_lang = \"tr\"\nlanguages = [\"tr\", \"en\"]\n",
        &[
            ("content/news/_collection.toml", b"title = \"News\"\n"),
            ("content/news/post.typ", POST.as_bytes()),
            ("content/news/card.png", b"png"),
            (
                "content/news/2026/old.typ",
                b"#metadata((title: \"Old\"))<frontmatter>\nOld",
            ),
            (
                "content/en/index.typ",
                b"#metadata((summary: \"Hi\"))<frontmatter>\nHome",
            ),
            (
                "content/en/about.typ",
                b"#metadata((title: \"About\"))<frontmatter>\nA",
            ),
        ],
    );
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));

    let home = json_ld(&text(&output, "en/index.html"));
    assert_eq!(
        home["@graph"],
        serde_json::json!([{
            "@type": "WebSite",
            "name": "Site & Co",
            "url": "https://example.com/blog/en/",
            "inLanguage": "en",
            "description": "Hi",
        }])
    );

    let post = json_ld(&text(&output, "news/post/index.html"));
    let article = &post["@graph"][0];
    assert_eq!(article["@type"], "Article");
    assert_eq!(article["headline"], "Post");
    assert_eq!(article["datePublished"], "2026-12-01T00:00:00Z");
    assert_eq!(article["dateModified"], "2026-12-02T00:00:00Z");
    assert_eq!(
        article["author"],
        serde_json::json!([
            { "@type": "Person", "name": "Ada" },
            { "@type": "Person", "name": "Can" }
        ])
    );
    assert_eq!(
        article["image"],
        serde_json::json!(["https://example.com/blog/news/card.png"])
    );
    assert_eq!(article["keywords"], serde_json::json!(["web", "Typst"]));
    let names = |value: &serde_json::Value| -> Vec<(String, String)> {
        value["@graph"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["@type"] == "BreadcrumbList")
            .unwrap()["itemListElement"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| {
                (
                    item["name"].as_str().unwrap().to_owned(),
                    item["item"].as_str().unwrap().to_owned(),
                )
            })
            .collect()
    };
    let pair = |name: &str, url: &str| (name.to_owned(), format!("https://example.com/blog{url}"));
    assert_eq!(
        names(&post),
        [
            pair("Site & Co", "/"),
            pair("News", "/news/"),
            pair("Post", "/news/post/")
        ]
    );
    // A folder that is no page is left out.
    let old = json_ld(&text(&output, "news/2026/old/index.html"));
    assert_eq!(old["@graph"].as_array().unwrap().len(), 1);
    assert_eq!(
        names(&old),
        [
            pair("Site & Co", "/"),
            pair("News", "/news/"),
            pair("Old", "/news/2026/old/")
        ]
    );
    // Other languages start at their own home page.
    assert_eq!(
        names(&json_ld(&text(&output, "en/about/index.html"))),
        [pair("Site & Co", "/en/"), pair("About", "/en/about/")]
    );
}
