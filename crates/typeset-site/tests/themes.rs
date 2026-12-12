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

/// Builds the site and writes it to `out/`; panics on errors.
fn build_to(dir: &tempfile::TempDir) -> std::path::PathBuf {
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
    output
}

fn load_error(dir: &tempfile::TempDir) -> String {
    Site::load(dir.path(), &options())
        .err()
        .unwrap()
        .to_string()
}

const BASE_TOML: (&str, &str) = (
    "themes/base/theme.toml",
    "schema_version = 1\nname = \"base\"\nversion = \"1.0.0\"\n\n\
     [options.accent]\ntype = \"color\"\ndefault = \"#111111\"\nlabel = \"Accent\"\ncss = \"--accent\"\n\n\
     [options.wide]\ntype = \"bool\"\ndefault = false\n",
);
const DOCS_TOML: (&str, &str) = (
    "themes/docs/theme.toml",
    "schema_version = 1\nname = \"docs\"\nversion = \"1.0.0\"\nextends = \"base\"\n\n\
     [options.accent]\ntype = \"color\"\ndefault = \"#222222\"\n",
);

#[test]
fn a_theme_builds_on_the_one_it_extends() {
    let dir = site(&[
        PAGE,
        BASE_TOML,
        DOCS_TOML,
        (
            "themes/base/templates/page.html",
            "<!DOCTYPE html><html><head><title>t</title></head><body>{% block main %}BASE{% endblock %} \
             {{ t(\"hello\") }} {{ theme.options.accent }} {{ theme.options.wide }}</body></html>",
        ),
        (
            "themes/docs/templates/page.html",
            "{% extends \"@theme:base/page.html\" %}{% block main %}DOCS {{ page.content }}{% endblock %}",
        ),
        (
            "themes/base/i18n/en.toml",
            "hello = \"base hello\"\nbye = \"base bye\"\n",
        ),
        ("themes/docs/i18n/en.toml", "hello = \"docs hello\"\n"),
        ("themes/base/static/a.txt", "base a"),
        ("themes/base/static/b.txt", "base b"),
        ("themes/docs/static/b.txt", "docs b"),
        ("themes/base/static/c.txt", "base c"),
        ("static/c.txt", "site c"),
    ]);
    let site = Site::load(dir.path(), &options()).unwrap();
    let theme = site.theme.as_ref().unwrap();
    assert_eq!(theme.parents.len(), 1);
    assert_eq!(theme.options["accent"], "#222222");
    assert_eq!(theme.options["wide"], false);
    // A setting with another default keeps the rest of it.
    let (_, accent) = &theme.schema.fields[0];
    assert!(accent.label.is_some() && accent.extra.contains_key("css"));
    let out = build_to(&dir);
    let html = fs::read_to_string(out.join("index.html")).unwrap();
    assert!(html.contains("DOCS"), "{html}");
    assert!(!html.contains("BASE"), "{html}");
    assert!(html.contains("docs hello #222222 False"), "{html}");
    let read = |name: &str| fs::read_to_string(out.join(name)).unwrap();
    assert_eq!(read("a.txt"), "base a");
    assert_eq!(read("b.txt"), "docs b");
    assert_eq!(read("c.txt"), "site c");
}

#[test]
fn assets_come_from_the_nearest_layer() {
    let dir = site(&[
        PAGE,
        BASE_TOML,
        DOCS_TOML,
        (
            "themes/base/templates/page.html",
            "<!DOCTYPE html><html><head><title>t</title></head><body>{{ page.content }}</body></html>",
        ),
        ("themes/base/assets/a.css", "a{color:red}"),
        ("themes/base/assets/b.css", "b{width:1px}"),
        ("themes/docs/assets/b.css", "b{width:2px}"),
        ("themes/base/assets/c.css", "c{width:1px}"),
        ("assets/c.css", "c{width:3px}"),
    ]);
    let site = Site::load(dir.path(), &options()).unwrap();
    let build = site.build();
    assert!(build.succeeded(), "{:#?}", build.errors);
    let files = &build.output.as_ref().unwrap().files;
    let read = |name: &str| {
        let (_, file) = files
            .iter()
            .find(|(path, _)| path.starts_with(&format!("assets/{name}.")))
            .unwrap_or_else(|| panic!("assets/{name} is published"));
        let typeset_site::output::OutputFile::Data(data) = file else {
            panic!()
        };
        String::from_utf8(data.to_vec()).unwrap()
    };
    assert!(read("a").contains("red"));
    assert!(read("b").contains("2px"), "{}", read("b"));
    assert!(read("c").contains("3px"), "{}", read("c"));
}

#[test]
fn theme_typst_helpers_are_a_package() {
    let dir = site(&[
        BASE_TOML,
        DOCS_TOML,
        ("themes/base/typst/lib.typ", "#let hello = [Merhaba]\n"),
        (
            "themes/docs/typst/lib.typ",
            "#import \"@typeset/theme-base:0.1.0\": hello\n#let hi = [Selam]\n",
        ),
        (
            "content/index.typ",
            "#import \"@typeset/theme:0.1.0\": hello, hi\n= Home\n#hello #hi\n",
        ),
    ]);
    let out = build_to(&dir);
    let html = fs::read_to_string(out.join("index.html")).unwrap();
    assert!(html.contains("Merhaba Selam"), "{html}");

    let dir = site(&[(
        "content/index.typ",
        "#import \"@typeset/theme:0.1.0\": hello\n= Home\n",
    )]);
    let site = Site::load(dir.path(), &options()).unwrap();
    let build = site.build();
    let errors: Vec<_> = build.errors.iter().map(|e| e.message.clone()).collect();
    assert!(
        errors
            .iter()
            .any(|e| e.contains("the site's theme has no Typst helpers")),
        "{errors:#?}"
    );
}

#[test]
fn extending_errors_name_the_line() {
    let dir = site(&[
        PAGE,
        (
            "themes/docs/theme.toml",
            "schema_version = 1\nname = \"docs\"\nversion = \"1.0.0\"\nextends = \"nope\"\n",
        ),
    ]);
    let err = load_error(&dir);
    assert!(
        err.starts_with("themes/docs/theme.toml:4:1: `extends`: the theme `nope` does not exist"),
        "{err}"
    );

    let dir = site(&[
        PAGE,
        DOCS_TOML,
        (
            "themes/base/theme.toml",
            "schema_version = 1\nname = \"base\"\nversion = \"1.0.0\"\nextends = \"docs\"\n",
        ),
    ]);
    let err = load_error(&dir);
    assert!(err.starts_with("themes/base/theme.toml:4:1: "), "{err}");
    assert!(
        err.contains("in a circle: `docs` → `base` → `docs`"),
        "{err}"
    );

    let theme = |name: &str, parent: &str| {
        (
            format!("themes/{name}/theme.toml"),
            format!(
                "schema_version = 1\nname = \"{name}\"\nversion = \"1.0.0\"\nextends = \"{parent}\"\n"
            ),
        )
    };
    let files = [
        theme("docs", "b"),
        theme("b", "c"),
        theme("c", "d"),
        ("themes/d/x".into(), String::new()),
    ];
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .chain([PAGE])
        .collect();
    let dir = site(&files);
    let err = load_error(&dir);
    assert!(err.contains("at most 3 themes can be stacked"), "{err}");
}

#[test]
fn an_extending_theme_cannot_change_a_settings_type() {
    let dir = site(&[
        PAGE,
        BASE_TOML,
        (
            "themes/docs/theme.toml",
            "schema_version = 1\nname = \"docs\"\nversion = \"1.0.0\"\nextends = \"base\"\n\n\
             [options.accent]\ntype = \"string\"\n",
        ),
    ]);
    let err = load_error(&dir);
    assert!(
        err.starts_with("themes/docs/theme.toml:7:1: `options.accent` is a `string`, but the theme it extends has it as a `color`"),
        "{err}"
    );
}
