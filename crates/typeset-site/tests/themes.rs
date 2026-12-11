//! Themes: `themes/<name>/` and its `theme.toml`.

use std::fs;

use typeset_site::{LoadOptions, Site, SiteOptions};

/// A site that uses the theme `docs`, with the given files.
fn site(files: &[(&str, &str)]) -> tempfile::TempDir {
    site_with("theme = \"docs\"\n", files)
}

/// A site whose `site.toml` has `theme` written as `theme_config`.
fn site_with(theme_config: &str, files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("site.toml"),
        format!(
            "schema_version = 1\ntitle = \"Site\"\nbase_url = \"https://example.com\"\n{theme_config}\
             [build]\nminify = false\nnot_found = false\n"
        ),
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

const WITH_OPTIONS: (&str, &str) = (
    "themes/docs/theme.toml",
    r##"schema_version = 1
name = "docs"
version = "1.0.0"

[options.accent]
type = "color"
default = "#6B3FE7"
css = "--accent"

[options.sidebar]
type = "enum"
values = ["left", "right"]
default = "left"

[options.toc]
type = "bool"
default = true
renamed_from = "show_toc"
"##,
);

#[test]
fn settings_get_their_defaults() {
    let dir = site(&[PAGE, WITH_OPTIONS]);
    let site = Site::load(dir.path(), &options()).unwrap();
    let theme = site.theme.as_ref().unwrap();
    assert_eq!(theme.options["accent"], "#6B3FE7");
    assert_eq!(theme.options["sidebar"], "left");
    assert_eq!(
        theme.css_properties(),
        [("--accent".to_owned(), "#6B3FE7".to_owned())]
    );
}

#[test]
fn site_settings_are_checked_with_their_line() {
    let dir = site_with(
        "[theme]\nname = \"docs\"\n\n[theme.options]\naccent = \"#0F766E\"\nsidebar = \"top\"\ncolour = 1\n",
        &[PAGE, WITH_OPTIONS],
    );
    let err = Site::load(dir.path(), &options())
        .err()
        .unwrap()
        .to_string();
    let lines: Vec<&str> = err.lines().collect();
    assert_eq!(lines.len(), 2, "{err}");
    assert!(
        lines[0].starts_with("site.toml:10:1: `theme.options.colour`: unknown setting"),
        "{err}"
    );
    assert!(
        lines[1]
            .starts_with("site.toml:9:1: `theme.options.sidebar`: expected one of `left`, `right`"),
        "{err}"
    );
}

#[test]
fn site_settings_are_used_and_old_names_warn() {
    let dir = site_with(
        "[theme]\nname = \"docs\"\n\n[theme.options]\naccent = \"#0F766E\"\nshow_toc = false\n",
        &[PAGE, WITH_OPTIONS],
    );
    let site = Site::load(dir.path(), &options()).unwrap();
    let theme = site.theme.as_ref().unwrap();
    assert_eq!(theme.options["accent"], "#0F766E");
    assert_eq!(theme.options["toc"], false);
    let build = site.build();
    assert!(build.succeeded(), "{:#?}", build.errors);
    let warnings: Vec<_> = build.warnings.iter().map(|w| w.message.clone()).collect();
    assert_eq!(
        warnings,
        ["site.toml:9:1: `theme.options.show_toc`: has been renamed to `toc`"]
    );
}

#[test]
fn settings_need_a_theme_toml() {
    let dir = site_with(
        "[theme]\nname = \"docs\"\noptions = { accent = \"#000\" }\n",
        &[PAGE],
    );
    let err = Site::load(dir.path(), &options())
        .err()
        .unwrap()
        .to_string();
    assert!(err.contains("the theme `docs` has no settings"), "{err}");
}

#[test]
fn a_bad_setting_in_theme_toml_names_its_line() {
    let dir = site(&[
        PAGE,
        (
            "themes/docs/theme.toml",
            "schema_version = 1\nname = \"docs\"\nversion = \"1.0.0\"\n\n[options.accent]\ntype = \"colour\"\n",
        ),
    ]);
    let err = Site::load(dir.path(), &options())
        .err()
        .unwrap()
        .to_string();
    assert!(
        err.starts_with(
            "themes/docs/theme.toml:6:1: `options.accent.type`: `colour` is not a type"
        ),
        "{err}"
    );
    let dir = site(&[
        PAGE,
        (
            "themes/docs/theme.toml",
            "schema_version = 1\nname = \"docs\"\nversion = \"1.0.0\"\n\n[options.accent]\ntype = \"color\"\ncss = \"accent\"\n",
        ),
    ]);
    let err = Site::load(dir.path(), &options())
        .err()
        .unwrap()
        .to_string();
    assert!(
        err.starts_with("themes/docs/theme.toml:7:1: `options.accent.css`: `accent` is not a CSS custom property"),
        "{err}"
    );
}

#[test]
fn settings_reach_templates_pages_and_css() {
    let dir = site_with(
        "[theme]\nname = \"docs\"\n\n[theme.options]\naccent = \"#0F766E\"\n",
        &[
            WITH_OPTIONS,
            (
                "content/index.typ",
                "#import \"@typeset/web:0.1.0\": site\n= Home\nSide #site.theme.options.sidebar\n",
            ),
            (
                "themes/docs/templates/page.html",
                "<!DOCTYPE html><html><head>{% include \"typeset/head.html\" %}</head><body>\
                 <p id=\"t\">{{ theme.name }} {{ theme.version }} {{ theme.options.accent }}</p>\
                 {{ page.content }}</body></html>",
            ),
        ],
    );
    let site = Site::load(dir.path(), &options()).unwrap();
    let build = site.build();
    assert!(build.succeeded(), "{:#?}", build.errors);
    let output = dir.path().join("out");
    build
        .output
        .as_ref()
        .unwrap()
        .write(&site, &output)
        .unwrap();
    let html = fs::read_to_string(output.join("index.html")).unwrap();
    assert!(
        html.contains("<p id=\"t\">docs 1.0.0 #0F766E</p>"),
        "{html}"
    );
    assert!(html.contains("Side left"), "{html}");
    let css_link = html
        .split("<link rel=\"stylesheet\" href=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .unwrap();
    assert!(css_link.starts_with("/assets/typeset/theme."), "{css_link}");
    let css = fs::read_to_string(output.join(css_link.trim_start_matches('/'))).unwrap();
    assert_eq!(css, "html:root{--accent:#0F766E}\n");
}

#[test]
fn no_css_settings_no_stylesheet() {
    let dir = site(&[
        PAGE,
        (
            "themes/docs/templates/page.html",
            "<!DOCTYPE html><html><head>{% include \"typeset/head.html\" %}</head><body>{{ page.content }}</body></html>",
        ),
    ]);
    let site = Site::load(dir.path(), &options()).unwrap();
    let build = site.build();
    assert!(build.succeeded(), "{:#?}", build.errors);
    let output = dir.path().join("out");
    build
        .output
        .as_ref()
        .unwrap()
        .write(&site, &output)
        .unwrap();
    let html = fs::read_to_string(output.join("index.html")).unwrap();
    assert!(!html.contains("assets/typeset/theme."), "{html}");
}
