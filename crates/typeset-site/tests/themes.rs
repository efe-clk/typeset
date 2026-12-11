//! Themes: `themes/<name>/` and its `theme.toml`.

use std::fs;

use typeset_site::{LoadOptions, Site, SiteOptions};

/// A site that uses the theme `docs`, with the given files.
fn site(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("site.toml"),
        "schema_version = 1\ntitle = \"Site\"\nbase_url = \"https://example.com\"\ntheme = \"docs\"\n\
         [build]\nminify = false\nnot_found = false\n",
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("content")).unwrap();
    fs::create_dir_all(dir.path().join("themes/docs/templates")).unwrap();
    for (path, source) in files {
        let path = dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, source).unwrap();
    }
    dir
}

fn options() -> SiteOptions {
    SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        offline: true,
        ..SiteOptions::default()
    }
}

const PAGE: (&str, &str) = ("content/index.typ", "= Home\n");

#[test]
fn a_theme_without_theme_toml_still_works() {
    let dir = site(&[PAGE]);
    let site = Site::load(dir.path(), &options()).unwrap();
    let theme = site.theme.as_ref().unwrap();
    assert_eq!(theme.name, "docs");
    assert!(theme.manifest.is_none());
    let build = site.build();
    assert!(build.succeeded(), "{:#?}", build.errors);
}

#[test]
fn theme_toml_is_read() {
    let dir = site(&[
        PAGE,
        (
            "themes/docs/theme.toml",
            "schema_version = 1\nname = \"docs\"\nversion = \"1.2.0\"\ntypeset = \">=0.1\"\n",
        ),
    ]);
    let site = Site::load(dir.path(), &options()).unwrap();
    assert_eq!(site.theme.as_ref().unwrap().to_string(), "docs 1.2.0");
    let build = site.build();
    assert!(build.succeeded(), "{:#?}", build.errors);
    assert!(build.warnings.is_empty(), "{:#?}", build.warnings);
}

#[test]
fn a_bad_theme_toml_stops_the_build_with_its_line() {
    let dir = site(&[
        PAGE,
        (
            "themes/docs/theme.toml",
            "schema_version = 1\nname = \"docs\"\nversion = \"1.2.0\"\ncolor = \"red\"\n",
        ),
    ]);
    let err = Site::load(dir.path(), &options())
        .err()
        .unwrap()
        .to_string();
    assert!(err.starts_with("themes/docs/theme.toml:4:1: "), "{err}");
}

#[test]
fn an_incompatible_theme_is_a_warning() {
    let dir = site(&[
        PAGE,
        (
            "themes/docs/theme.toml",
            "schema_version = 1\nname = \"docs\"\nversion = \"1.2.0\"\ntypeset = \"<0.1\"\n",
        ),
    ]);
    let build = Site::load(dir.path(), &options()).unwrap().build();
    assert!(build.succeeded(), "{:#?}", build.errors);
    let warnings: Vec<_> = build.warnings.iter().map(|w| w.message.clone()).collect();
    assert!(
        warnings.iter().any(|w| w.contains("works with typeset")),
        "{warnings:#?}"
    );
}

#[test]
fn a_missing_theme_is_an_error() {
    let dir = site(&[PAGE]);
    fs::remove_dir_all(dir.path().join("themes/docs")).unwrap();
    let err = Site::load(dir.path(), &options())
        .err()
        .unwrap()
        .to_string();
    assert_eq!(
        err,
        "the theme `docs` does not exist; expected the folder `themes/docs`"
    );
}
