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
    let out = typeset(dir.path(), &["create", "site", "--theme", "docs"]);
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
