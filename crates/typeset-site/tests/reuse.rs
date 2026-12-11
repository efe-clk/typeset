//! `typeset dev` renders again only the pages whose inputs changed
//! ([`typeset_site::reuse`]); the output is always that of a full build.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use typeset_site::output::OutputFile;
use typeset_site::reuse::Reuse;
use typeset_site::site::SearchIndex;
use typeset_site::{LoadOptions, Site, SiteOptions};

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn post(title: &str, day: u8, body: &str) -> String {
    format!(
        "#metadata((title: \"{title}\", date: datetime(year: 2026, month: 12, day: {day}), \
         tags: (\"x\",)))<frontmatter>\n{body}"
    )
}

/// Every output file's bytes, by path.
fn files(site: &Site, reuse: Option<&Reuse>) -> BTreeMap<String, Vec<u8>> {
    let build = site.build_with(SearchIndex::Now, reuse);
    assert!(build.succeeded(), "{:#?}", build.errors);
    build
        .output
        .unwrap()
        .files
        .into_iter()
        .map(|(path, file)| {
            let bytes = match file {
                OutputFile::Page { html, .. } => html.as_bytes().to_vec(),
                OutputFile::Data(data) => data.to_vec(),
                OutputFile::Copy(source) => fs::read(source).unwrap(),
            };
            (path, bytes)
        })
        .collect()
}

fn load(root: &Path) -> Site {
    let options = SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        offline: true,
        now: Some(1_798_761_600),
        ..SiteOptions::default()
    };
    Site::load(root, &options).unwrap_or_else(|err| panic!("{err}"))
}

/// Builds with `reuse` and checks the output is a full build's; returns
/// how many pages were reused.
fn rebuild(root: &Path, reuse: &Reuse) -> usize {
    let site = load(root);
    let reused = files(&site, Some(reuse));
    assert_eq!(reused, files(&site, None), "different from a full build");
    reuse.reused()
}

#[test]
fn only_changed_pages_are_rendered_again() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "site.toml",
        "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/\"\n",
    );
    write(
        root,
        "content/index.typ",
        "#metadata((title: \"Home\"))<frontmatter>\nHome",
    );
    write(root, "content/news/a.typ", &post("A", 1, "First"));
    write(root, "content/news/b.typ", &post("B", 2, "Second"));
    write(root, "content/news/c.typ", &post("C", 3, "Third"));

    let reuse = Reuse::default();
    assert_eq!(rebuild(root, &reuse), 0);
    let pages = load(root)
        .build()
        .output
        .unwrap()
        .files
        .values()
        .filter(|f| matches!(f, OutputFile::Page { .. }))
        .count();

    // Nothing changed: no template runs.
    assert_eq!(rebuild(root, &reuse), pages);

    // Writing in one page renders only that page.
    write(root, "content/news/b.typ", &post("B", 2, "Second, longer"));
    assert_eq!(rebuild(root, &reuse), pages - 1);

    // A new title shows in the lists: they render again too.
    write(root, "content/news/c.typ", &post("C, renamed", 3, "Third"));
    let reused = rebuild(root, &reuse);
    assert!(reused < pages - 1, "{reused} of {pages}");

    // A template change renders every page.
    write(
        root,
        "templates/page.html",
        "{{ page.title }}: {{ page.content }}",
    );
    assert_eq!(rebuild(root, &reuse), 0);

    // So does a word of the interface and a setting.
    write(root, "i18n/en.toml", "skip = \"Skip!\"\n");
    assert_eq!(rebuild(root, &reuse), 0);
    write(
        root,
        "site.toml",
        "schema_version = 1\ntitle = \"T2\"\nbase_url = \"https://example.com/\"\n",
    );
    assert_eq!(rebuild(root, &reuse), 0);

    // A removed page is not kept.
    fs::remove_file(root.join("content/news/a.typ")).unwrap();
    rebuild(root, &reuse);
}

/// 14.7: a changed theme setting compiles again only the pages that read
/// the site's settings; the rest comes from the page cache.
#[test]
fn a_theme_setting_compiles_only_the_pages_that_read_it() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let site_toml = |accent: &str| {
        format!(
            "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/\"\n\n\
             [theme]\nname = \"docs\"\noptions = {{ accent = \"{accent}\" }}\n\n\
             [build]\nsearch = false\n"
        )
    };
    write(root, "site.toml", &site_toml("#111111"));
    write(
        root,
        "themes/docs/theme.toml",
        "schema_version = 1\nname = \"docs\"\nversion = \"1.0.0\"\n\n[options.accent]\ntype = \"color\"\n",
    );
    write(root, "content/a.typ", "A");
    write(root, "content/b.typ", "B");
    write(
        root,
        "content/index.typ",
        "#import \"@typeset/web:0.1.0\": site\n#site.theme.options.accent",
    );
    let build = || {
        let options = SiteOptions {
            config: LoadOptions {
                default_profile: "production".into(),
                ..LoadOptions::default()
            },
            offline: true,
            cache: true,
            ..SiteOptions::default()
        };
        let build = Site::load(root, &options).unwrap().build();
        assert!(build.succeeded(), "{:#?}", build.errors);
        let output = build.output.unwrap();
        let OutputFile::Page { html, .. } = &output.files["index.html"] else {
            panic!()
        };
        (build.cached, html.to_string())
    };
    assert_eq!(build().0, 0);
    assert_eq!(build().0, 3);
    write(root, "site.toml", &site_toml("#222222"));
    let (cached, html) = build();
    assert_eq!(cached, 2);
    assert!(html.contains("#222222"), "{html}");
}
