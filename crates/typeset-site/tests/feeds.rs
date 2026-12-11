//! Feeds of collections and terms: Atom, RSS and JSON Feed.

use std::fs;
use std::path::Path;

use typeset_site::output::{Output, OutputFile};
use typeset_site::{LoadOptions, Site, SiteOptions};

fn site(config: &str, files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let base = if config.contains("base_url") {
        ""
    } else {
        "base_url = \"https://example.com/blog/\"\n"
    };
    fs::write(
        dir.path().join("site.toml"),
        format!("schema_version = 1\ntitle = \"Site & Co\"\n{base}{config}\n"),
    )
    .unwrap();
    // The home page, which the built-in templates link to.
    fs::create_dir_all(dir.path().join("content")).unwrap();
    fs::write(dir.path().join("content/index.typ"), "Home").unwrap();
    for (path, source) in files {
        let path = dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, source).unwrap();
    }
    dir
}

fn load(root: &Path) -> Result<Site, String> {
    let options = SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        offline: true,
        // 2027-01-01T00:00:00
        now: Some(1_798_761_600),
        ..SiteOptions::default()
    };
    Site::load(root, &options).map_err(|err| err.to_string())
}

/// Builds the site; the output files by path, or every error.
fn build(root: &Path) -> Result<Output, Vec<String>> {
    let site = load(root).map_err(|err| vec![err])?;
    let build = site.build();
    if build.succeeded() {
        Ok(build.output.unwrap())
    } else {
        Err(build.errors.into_iter().map(|e| e.message).collect())
    }
}

fn text(output: &Output, path: &str) -> String {
    match output.files.get(path) {
        Some(OutputFile::Data(data)) => String::from_utf8(data.to_vec()).unwrap(),
        Some(OutputFile::Page { html, .. }) => html.to_string(),
        other => panic!("`{path}`: {other:?}"),
    }
}

fn post(title: &str, date: &str, extra: &str, body: &str) -> String {
    format!("#metadata((title: \"{title}\", date: datetime({date}){extra}))<frontmatter>\n{body}\n")
}

/// A blog at `https://example.com/blog/` with a feed of `news`.
fn blog(config: &str) -> tempfile::TempDir {
    site(
        config,
        &[
            (
                "content/news/_collection.toml",
                "title = \"News\"\nfeed = true\nsort_by = \"title\"\n",
            ),
            (
                "content/news/first.typ",
                &post(
                    "First & <best>",
                    "year: 2026, month: 11, day: 1",
                    ", summary: \"The first.\", tags: (\"Typst\", \"web\")",
                    "Hello _world_. See #link(\"/about/\")[about] and #link(<end>)[the end].\n\n\
                     = The end <end>\nBye.",
                ),
            ),
            (
                "content/news/second.typ",
                &post(
                    "Second",
                    "year: 2026, month: 12, day: 1, hour: 9, minute: 30, second: 0",
                    ", updated: datetime(year: 2026, month: 12, day: 2), tags: \"typst\", \
                     author: (\"Bob\", \" Cy \")",
                    "Two  spaces\n\n```rust\nfn main() {}\n```",
                ),
            ),
            ("content/about.typ", "About."),
        ],
    )
}

#[test]
fn collection_feeds_in_every_format() {
    let dir = blog("author = \"Ada\"\n[taxonomies]\ntags = {}\n");
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    insta::assert_snapshot!("atom", text(&output, "news/atom.xml"));
    insta::assert_snapshot!("rss", text(&output, "news/rss.xml"));
    insta::assert_snapshot!("json", text(&output, "news/feed.json"));
    // No term feeds without `feed = true`.
    assert!(!output.files.contains_key("tags/typst/atom.xml"));
}

#[test]
fn feeds_are_valid_xml_and_json() {
    let dir = blog("[taxonomies]\ntags = { feed = true }\n");
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    for path in ["news/atom.xml", "news/rss.xml", "tags/typst/atom.xml"] {
        let xml = text(&output, path);
        let document = roxmltree::Document::parse(&xml)
            .unwrap_or_else(|err| panic!("`{path}` is not XML: {err}\n{xml}"));
        // The content is the escaped body, not minified.
        let content = document
            .descendants()
            .find(|node| matches!(node.tag_name().name(), "content" | "encoded"))
            .and_then(|node| node.text())
            .unwrap();
        assert!(content.contains("<pre"), "{content}");
    }
    for path in ["news/feed.json", "tags/web/feed.json"] {
        let json: serde_json::Value = serde_json::from_str(&text(&output, path)).unwrap();
        assert_eq!(json["version"], "https://jsonfeed.org/version/1.1");
    }
    // Typst and typst are one term, with both pages, newest first.
    let json: serde_json::Value =
        serde_json::from_str(&text(&output, "tags/typst/feed.json")).unwrap();
    let urls: Vec<&str> = json["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["url"].as_str().unwrap())
        .collect();
    assert_eq!(
        urls,
        [
            "https://example.com/blog/news/second/",
            "https://example.com/blog/news/first/"
        ]
    );
    // Without `author`, feeds name the site.
    assert_eq!(json["authors"][0]["name"], "Site & Co");
}

#[test]
fn pages_link_to_feeds() {
    let dir = blog("[taxonomies]\ntags = { feed = true }\n[build]\nminify = false\n");
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    let atom = "<link rel=\"alternate\" type=\"application/atom+xml\" \
                title=\"Site &amp; Co – News\" href=\"/blog/news/atom.xml\">";
    let term = "href=\"/blog/tags/typst/atom.xml\"";
    // Every page links to the collections' feeds; a term page also to its own.
    let about = text(&output, "about/index.html");
    assert!(about.contains(atom), "{about}");
    assert!(about.contains("href=\"/blog/news/feed.json\""), "{about}");
    assert!(!about.contains(term), "{about}");
    let typst = text(&output, "tags/typst/index.html");
    assert!(typst.contains(atom), "{typst}");
    assert!(typst.contains(term), "{typst}");
}

#[test]
fn limit_and_formats() {
    let dir = blog("[feeds]\nformats = [\"json\", \"json\"]\nlimit = 1\n");
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    assert!(!output.files.contains_key("news/atom.xml"));
    assert!(!output.files.contains_key("news/rss.xml"));
    let json: serde_json::Value = serde_json::from_str(&text(&output, "news/feed.json")).unwrap();
    let items = json["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["title"], "Second");
}

#[test]
fn feeds_per_language() {
    let dir = site(
        "default_lang = \"tr\"\nlanguages = [\"tr\", \"en\"]\n",
        &[
            ("content/news/_collection.toml", "feed = true\n"),
            (
                "content/news/a.typ",
                &post("A", "year: 2026, month: 1, day: 1", "", "a"),
            ),
            (
                "content/en/news/b.typ",
                &post("B", "year: 2026, month: 1, day: 2", "", "b"),
            ),
        ],
    );
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    let tr = text(&output, "news/atom.xml");
    assert!(tr.contains("xml:lang=\"tr\""), "{tr}");
    assert!(tr.contains("<title type=\"text\">A</title>"), "{tr}");
    assert!(!tr.contains(">B<"), "{tr}");
    let en = text(&output, "en/news/rss.xml");
    assert!(en.contains("<language>en</language>"), "{en}");
    assert!(
        en.contains("<link>https://example.com/blog/en/news/b/</link>"),
        "{en}"
    );
}

#[test]
fn a_feed_and_a_static_file_at_one_path_are_an_error() {
    let dir = blog("");
    fs::create_dir_all(dir.path().join("static/news")).unwrap();
    fs::write(dir.path().join("static/news/rss.xml"), "x").unwrap();
    let errors = build(dir.path()).unwrap_err();
    assert!(
        errors.iter().any(|e| e.contains("news/rss.xml")
            && e.contains("rss.xml feed of collection `news` (en)")
            && e.contains("static/news/rss.xml")),
        "{errors:#?}"
    );
}

#[test]
fn undated_pages_come_last_and_the_feed_dates_from_the_build() {
    let dir = site(
        "",
        &[
            ("content/notes/_collection.toml", "feed = true\n"),
            (
                "content/notes/a.typ",
                "#metadata((title: \"Undated\"))<frontmatter>\nA",
            ),
        ],
    );
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    let atom = text(&output, "notes/atom.xml");
    assert!(
        atom.contains("<updated>2027-01-01T00:00:00Z</updated>"),
        "{atom}"
    );
    assert!(!atom.contains("<published>"), "{atom}");
    let rss = text(&output, "notes/rss.xml");
    assert!(!rss.contains("<pubDate>"), "{rss}");
    assert!(
        rss.contains("<lastBuildDate>Fri, 01 Jan 2027 00:00:00 +0000</lastBuildDate>"),
        "{rss}"
    );
}

#[test]
fn bad_settings_are_errors() {
    for (config, message) in [
        ("[feeds]\nlimit = 0\n", "feeds: `limit` must be at least 1"),
        (
            "[feeds]\nformats = []\n",
            "feeds: `formats` must name at least one",
        ),
        ("[feeds]\nformats = [\"rdf\"]\n", "unknown variant `rdf`"),
        ("author = \" \"\n", "`author` must not be empty"),
    ] {
        let dir = site(config, &[]);
        let Err(error) = load(dir.path()) else {
            panic!("{config}: no error");
        };
        assert!(error.contains(message), "{config}: {error}");
    }
}

#[test]
fn pages_name_their_own_authors() {
    let dir = blog("author = \"Ada\"\n");
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    // The second page names its authors, trimmed; the first has the site's,
    // which is the feed's, so it names none.
    let atom = text(&output, "news/atom.xml");
    assert_eq!(atom.matches("<author>").count(), 3, "{atom}");
    assert!(atom.contains("<author><name>Ada</name></author>\n<generator>"));
    assert!(atom.contains("<author><name>Bob</name></author>\n<author><name>Cy</name></author>"));
    let rss = text(&output, "news/rss.xml");
    assert!(rss.contains("<dc:creator>Bob</dc:creator>\n<dc:creator>Cy</dc:creator>"));
    assert_eq!(rss.matches("<dc:creator>").count(), 2, "{rss}");
    let json: serde_json::Value = serde_json::from_str(&text(&output, "news/feed.json")).unwrap();
    assert_eq!(
        json["items"][0]["authors"],
        serde_json::json!([{ "name": "Bob" }, { "name": "Cy" }])
    );
    assert!(json["items"][1].get("authors").is_none());
}

#[test]
fn an_empty_author_is_an_error() {
    let dir = blog("");
    fs::write(
        dir.path().join("content/about.typ"),
        "#metadata((author: (\"A\", \" \")))<frontmatter>\nAbout.",
    )
    .unwrap();
    let errors = build(dir.path()).unwrap_err();
    assert!(
        errors
            .iter()
            .any(|e| e.contains("about.typ")
                && e.contains("`author` must not contain an empty name")),
        "{errors:#?}"
    );
}
