//! `typeset theme add/list/remove` and `typeset create --theme` end to end.

use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn typeset(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_typeset"))
        .args(args)
        .current_dir(dir)
        .env("NO_COLOR", "1")
        .env_remove("TYPESET_ENV")
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

/// A theme `docs` in `dir/docs`.
fn theme(dir: &Path) {
    let theme = dir.join("docs");
    fs::create_dir_all(theme.join("templates")).unwrap();
    fs::write(
        theme.join("theme.toml"),
        "schema_version = 1\nname = \"docs\"\nversion = \"0.3.0\"\n",
    )
    .unwrap();
    fs::write(
        theme.join("templates/page.html"),
        "{% extends \"@typeset/page.html\" %}{% block main %}DOCS {{ page.content }}{% endblock %}",
    )
    .unwrap();
}

#[test]
fn themes_are_added_listed_and_removed() {
    let dir = tempfile::tempdir().unwrap();
    theme(dir.path());
    let out = typeset(dir.path(), &["create", "site"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let site = dir.path().join("site");

    // Without a terminal and `--yes`, site.toml is left alone.
    let out = typeset(&site, &["theme", "add", "../docs"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(
        text(&out).contains("installed the theme `docs` 0.3.0"),
        "{}",
        text(&out)
    );
    assert!(
        text(&out).contains("write `theme = \"docs\"`"),
        "{}",
        text(&out)
    );
    assert!(
        !fs::read_to_string(site.join("site.toml"))
            .unwrap()
            .contains("theme")
    );
    assert!(site.join("typeset.lock").is_file());

    let out = typeset(&site, &["theme", "remove", "docs"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let out = typeset(&site, &["theme", "add", "../docs", "--yes"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(text(&out).contains("the site now uses the theme `docs`"));

    let out = typeset(&site, &["theme", "list"]);
    let list = text(&out);
    assert!(list.contains("docs  0.3.0  ../docs  in use"), "{list}");

    let out = typeset(&site, &["build"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let html = fs::read_to_string(site.join("dist/index.html")).unwrap();
    assert!(html.contains("DOCS"), "{html}");

    // In use: refused without `--yes`.
    let out = typeset(&site, &["theme", "remove", "docs"]);
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert!(text(&out).contains("is in use"), "{}", text(&out));
    assert!(site.join("themes/docs").is_dir());
    let out = typeset(&site, &["theme", "remove", "docs", "--yes"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(
        text(&out).contains("site.toml still names it"),
        "{}",
        text(&out)
    );
    assert!(!site.join("themes/docs").exists());
    assert!(!site.join("typeset.lock").exists());
}

#[test]
fn create_installs_a_theme() {
    let dir = tempfile::tempdir().unwrap();
    theme(dir.path());
    let out = typeset(dir.path(), &["create", "site", "--theme", "./docs"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let site = dir.path().join("site");
    assert!(site.join("themes/docs/theme.toml").is_file());
    assert!(
        fs::read_to_string(site.join("site.toml"))
            .unwrap()
            .contains("theme = \"docs\"")
    );
    let out = typeset(&site, &["build"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
}

#[test]
fn themes_are_upgraded_and_ejected() {
    let dir = tempfile::tempdir().unwrap();
    theme(dir.path());
    let out = typeset(dir.path(), &["create", "site", "--theme", "./docs"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let site = dir.path().join("site");

    let out = typeset(&site, &["theme", "eject", "docs", "templates/page.html"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(site.join("templates/page.html").is_file());

    let theme = dir.path().join("docs");
    fs::write(
        theme.join("theme.toml"),
        "schema_version = 1\nname = \"docs\"\nversion = \"0.4.0\"\n",
    )
    .unwrap();
    fs::write(
        theme.join("templates/page.html"),
        "{% extends \"@typeset/page.html\" %}{% block main %}NEW {{ page.content }}{% endblock %}",
    )
    .unwrap();

    let out = typeset(&site, &["theme", "upgrade", "docs", "--dry-run"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let report = text(&out);
    assert!(report.contains("0.3.0 -> 0.4.0"), "{report}");
    assert!(report.contains("changed  templates/page.html"), "{report}");
    assert!(report.contains("+{% extends"), "{report}");
    assert!(report.contains("nothing was written"), "{report}");
    assert!(
        fs::read_to_string(site.join("themes/docs/theme.toml"))
            .unwrap()
            .contains("0.3.0")
    );

    // Without a terminal, only `--yes` upgrades.
    let out = typeset(&site, &["theme", "upgrade", "docs"]);
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    let out = typeset(&site, &["theme", "upgrade", "docs", "--yes"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(text(&out).contains("upgraded the theme `docs` to 0.4.0"));
    let out = typeset(&site, &["theme", "upgrade", "docs"]);
    assert!(
        text(&out).contains("is up to date (0.4.0)"),
        "{}",
        text(&out)
    );
}

#[test]
fn new_themes_pass_the_check_and_work() {
    let dir = tempfile::tempdir().unwrap();
    let out = typeset(dir.path(), &["theme", "new", "mine"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let mine = dir.path().join("mine");
    let out = typeset(&mine, &["theme", "check", "--offline"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(
        text(&out).contains("0 errors, 0 warnings"),
        "{}",
        text(&out)
    );

    // The table in the README is the one `theme info` prints.
    let out = typeset(&mine, &["theme", "info"]);
    let table = String::from_utf8(out.stdout).unwrap();
    let readme = fs::read_to_string(mine.join("README.md")).unwrap();
    assert!(readme.contains(&table), "{table}\n{readme}");

    let out = typeset(dir.path(), &["theme", "new", "mine"]);
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
    let out = typeset(dir.path(), &["theme", "new", "../x"]);
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));

    // In a site, it goes into `themes/`, and `check` finds it by name.
    let out = typeset(dir.path(), &["create", "site"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let site = dir.path().join("site");
    let out = typeset(&site, &["theme", "new", "own"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(site.join("themes/own/theme.toml").is_file());
    let out = typeset(&site, &["theme", "info", "own", "--format", "json"]);
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["name"], "own");
    fs::write(
        site.join("themes/own/templates/extra.html"),
        "{{ theme.options.acent }}",
    )
    .unwrap();
    let out = typeset(&site, &["theme", "check", "own", "--offline"]);
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert!(
        text(&out).contains("did you mean `accent`"),
        "{}",
        text(&out)
    );
}

#[test]
fn the_themes_of_the_example_site_pass_the_check() {
    let site = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/showcase");
    for theme in ["default", "docs", "guide"] {
        let out = typeset(&site, &["theme", "check", theme]);
        assert_eq!(out.status.code(), Some(0), "{}", text(&out));
        assert!(
            text(&out).contains("0 errors, 0 warnings"),
            "{}",
            text(&out)
        );
    }
}

/// `typeset create --theme docs`, without network access, in both languages
/// of the example texts.
#[test]
fn a_site_is_created_with_a_built_in_theme() {
    for (theme, lang) in [("docs", "tr"), ("default", "en")] {
        let dir = tempfile::tempdir().unwrap();
        let out = typeset(
            dir.path(),
            &["create", "site", "--lang", lang, "--theme", theme],
        );
        assert_eq!(out.status.code(), Some(0), "{}", text(&out));
        let site = dir.path().join("site");
        let out = typeset(&site, &["build", "--strict"]);
        assert_eq!(out.status.code(), Some(0), "{}", text(&out));
        let home = fs::read_to_string(site.join("dist/index.html")).unwrap();
        assert!(home.contains("data-font=\"sans\""), "{home}");
        assert_eq!(home.contains("id=\"sidebar\""), theme == "docs", "{home}");
    }
}
