//! Drafts and pages dated in the future.

use std::fs;
use std::path::{Path, PathBuf};

use typeset_site::config::Override;
use typeset_site::site::{ExcludedPage, Exclusion};
use typeset_site::{Compilation, LoadOptions, Site, SiteOptions};

/// 2026-12-01T12:00:00 UTC.
const NOON: i64 = 1_796_126_400;

fn site(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("site.toml"),
        "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com\"\n\
         [env.development]\nbuild = { drafts = true, future = true }\n",
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("content")).unwrap();
    for (path, source) in files {
        let path = dir.path().join("content").join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, source).unwrap();
    }
    dir
}

fn compile(root: &Path, profile: &str, overrides: Vec<Override>) -> Compilation {
    let options = SiteOptions {
        config: LoadOptions {
            default_profile: profile.into(),
            overrides,
            ..LoadOptions::default()
        },
        offline: true,
        now: Some(NOON),
        ..SiteOptions::default()
    };
    Site::load(root, &options).unwrap().compile()
}

fn urls(compilation: &Compilation) -> Vec<&str> {
    compilation.pages.iter().map(|p| p.url.as_str()).collect()
}

const FILES: &[(&str, &str)] = &[
    ("draft.typ", "#metadata((draft: true))<frontmatter>"),
    (
        "today.typ",
        "#metadata((date: datetime(year: 2026, month: 12, day: 1)))<frontmatter>",
    ),
    (
        "this-morning.typ",
        "#metadata((date: datetime(year: 2026, month: 12, day: 1, hour: 11, minute: 0, second: 0)))<frontmatter>",
    ),
    (
        "tonight.typ",
        "#metadata((date: datetime(year: 2026, month: 12, day: 1, hour: 20, minute: 0, second: 0)))<frontmatter>",
    ),
    (
        "tomorrow.typ",
        "#metadata((date: datetime(year: 2026, month: 12, day: 2)))<frontmatter>",
    ),
    (
        "index.typ",
        "#import \"@typeset/web:0.1.0\": pages\n#pages().map(p => p.url).join(\" \")",
    ),
];

#[test]
fn drafts_and_future_pages_are_left_out() {
    let dir = site(FILES);
    let compilation = compile(dir.path(), "production", vec![]);
    assert!(compilation.succeeded(), "{:#?}", compilation.errors);
    assert_eq!(urls(&compilation), ["/", "/this-morning/", "/today/"]);
    assert_eq!(
        compilation.excluded,
        [
            ExcludedPage {
                path: PathBuf::from("content/draft.typ"),
                reason: Exclusion::Draft
            },
            ExcludedPage {
                path: PathBuf::from("content/tomorrow.typ"),
                reason: Exclusion::Future
            },
            ExcludedPage {
                path: PathBuf::from("content/tonight.typ"),
                reason: Exclusion::Future
            },
        ]
    );
    // Not in the site data either.
    assert_eq!(compilation.index.pages.len(), 3);
    assert_eq!(
        typeset_html::serialize(&compilation.pages[0].page.body),
        "<p>/ /this-morning/ /today/</p>"
    );
}

#[test]
fn they_can_be_included() {
    let dir = site(FILES);
    let all = compile(dir.path(), "development", vec![]);
    assert_eq!(all.pages.len(), 6);
    assert!(all.excluded.is_empty());

    let drafts = compile(
        dir.path(),
        "production",
        vec![Override::new("--drafts", "build.drafts", true)],
    );
    assert!(urls(&drafts).contains(&"/draft/"));
    assert!(!urls(&drafts).contains(&"/tomorrow/"));
}

#[test]
fn links_to_left_out_pages_are_errors() {
    let dir = site(&[
        ("draft.typ", "#metadata((draft: true))<frontmatter>"),
        (
            "a.typ",
            "#import \"@typeset/web:0.1.0\": page-link\n#page-link(\"draft.typ\")[x]",
        ),
    ]);
    let compilation = compile(dir.path(), "production", vec![]);
    let messages: Vec<&str> = compilation
        .errors
        .iter()
        .map(|e| e.message.as_str())
        .collect();
    assert_eq!(
        messages,
        [
            "content/a.typ: page-link to `draft.typ`: `content/draft.typ` is a draft and not published"
        ]
    );
}

#[test]
fn left_out_pages_do_not_conflict() {
    let dir = site(&[
        ("a.typ", "A"),
        (
            "b.typ",
            "#metadata((draft: true, slug: \"a\"))<frontmatter>",
        ),
    ]);
    let compilation = compile(dir.path(), "production", vec![]);
    assert!(compilation.succeeded(), "{:#?}", compilation.errors);
}
