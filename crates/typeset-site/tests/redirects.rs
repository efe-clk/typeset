//! The 404 page and redirects of `aliases`.

use std::fs;
use std::path::Path;

use typeset_site::output::{Output, OutputFile};
use typeset_site::{LoadOptions, Site, SiteOptions};

fn site(config: &str, files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("site.toml"),
        format!(
            "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/blog/\"\n{config}\n"
        ),
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("content")).unwrap();
    fs::write(dir.path().join("content/index.typ"), "Home").unwrap();
    for (path, source) in files {
        let path = dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, source).unwrap();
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

#[test]
fn a_built_in_404_page() {
    let dir = site("default_lang = \"tr\"\n", &[]);
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    let html = text(&output, "404.html");
    assert!(
        html.contains("<title>Sayfa bulunamadı · T</title>"),
        "{html}"
    );
    assert!(
        html.contains("<meta name=\"robots\" content=\"noindex\">"),
        "{html}"
    );
    assert!(
        html.contains("<a href=\"/blog/\">Ana sayfaya dön</a>"),
        "{html}"
    );
    assert!(!html.contains("ld+json"), "{html}");
    let sitemap = text(&output, "sitemap.xml");
    assert!(!sitemap.contains("404"), "{sitemap}");

    let dir = site("[build]\nnot_found = false\n", &[]);
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    assert!(!output.files.contains_key("404.html"));

    // A file in `static/` wins.
    let dir = site("", &[("static/404.html", "mine")]);
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    assert!(matches!(
        output.files.get("404.html"),
        Some(OutputFile::Copy(_))
    ));
}

#[test]
fn the_sites_own_404_pages() {
    let dir = site(
        "languages = [\"en\", \"tr\"]\n",
        &[
            ("content/_collection.toml", ""),
            (
                "content/404.typ",
                "#metadata((title: \"Lost\"))<frontmatter>\nNothing here.",
            ),
            ("content/tr/index.typ", "Ev"),
            ("content/tr/404.typ", "Yok."),
            ("content/a.typ", "A"),
        ],
    );
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    let html = text(&output, "404.html");
    assert!(html.contains("<title>Lost · T</title>"), "{html}");
    assert!(html.contains("<p>Nothing here.</p>"), "{html}");
    assert!(html.contains("content=\"noindex\""), "{html}");
    assert!(text(&output, "tr/404.html").contains("<p>Yok.</p>"));
    // Not a member of the root collection, not in the sitemap.
    let list = text(&output, "index.html");
    assert!(list.contains("/blog/a/") && !list.contains("404"), "{list}");
    assert!(!text(&output, "sitemap.xml").contains("404"));

    let dir = site(
        "",
        &[(
            "content/404.typ",
            "#metadata((slug: \"lost\"))<frontmatter>\nX",
        )],
    );
    let errors = build(dir.path()).unwrap_err();
    assert!(
        errors
            .iter()
            .any(|e| e.contains("content/404.typ") && e.contains("`slug` cannot be used")),
        "{errors:#?}"
    );
}

#[test]
fn aliases_redirect() {
    let dir = site(
        "",
        &[(
            "content/news/post.typ",
            "#metadata((aliases: (\"/old/post\", \"/2020/post.html\")))<frontmatter>\nPost",
        )],
    );
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    let html = text(&output, "old/post/index.html");
    let target = "https://example.com/blog/news/post/";
    assert!(
        html.contains(&format!(
            "<meta http-equiv=\"refresh\" content=\"0; url={target}\">"
        )),
        "{html}"
    );
    assert!(html.contains(&format!("<link rel=\"canonical\" href=\"{target}\">")));
    assert!(html.contains("<meta name=\"robots\" content=\"noindex\">"));
    assert!(text(&output, "2020/post.html").contains(target));
    assert_eq!(
        text(&output, "_redirects.caddy"),
        "redir /blog/old/post/ /blog/news/post/ permanent\n\
         redir /blog/2020/post.html /blog/news/post/ permanent\n"
    );
    // Redirects are not pages: not in the sitemap.
    assert!(!text(&output, "sitemap.xml").contains("old"));

    // Without aliases there is no Caddy file.
    let dir = site("", &[]);
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    assert!(!output.files.contains_key("_redirects.caddy"));
}

#[test]
fn bad_aliases_are_errors() {
    for (aliases, message) in [
        ("\"old/\"", "does not start with `/`"),
        ("\"/a/../b/\"", "contains `.` or `..`"),
        ("\"/news/post/\"", "is the page's own URL"),
    ] {
        let source = format!("#metadata((aliases: {aliases}))<frontmatter>\nPost");
        let dir = site("", &[("content/news/post.typ", &source)]);
        let errors = build(dir.path()).unwrap_err();
        assert!(
            errors
                .iter()
                .any(|e| e.contains("content/news/post.typ") && e.contains(message)),
            "{aliases}: {errors:#?}"
        );
    }
    // An alias where a page is.
    let dir = site(
        "",
        &[
            (
                "content/a.typ",
                "#metadata((aliases: \"/b/\"))<frontmatter>\nA",
            ),
            ("content/b.typ", "B"),
        ],
    );
    let errors = build(dir.path()).unwrap_err();
    assert!(
        errors.iter().any(|e| e.contains("b/index.html")
            && e.contains("alias `/b/` of content/a.typ")
            && e.contains("content/b.typ")),
        "{errors:#?}"
    );
}
