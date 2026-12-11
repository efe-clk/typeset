//! `typeset build` end to end.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn typeset(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_typeset"))
        .args(args)
        .current_dir(dir)
        .env("NO_COLOR", "1")
        .env_remove("TYPESET_ENV")
        .env_remove("TYPESET_ENV")
        .output()
        .unwrap()
}

fn site(pages: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("site.toml"),
        "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com\"\n",
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("content")).unwrap();
    for (path, source) in pages {
        fs::write(dir.path().join("content").join(path), source).unwrap();
    }
    dir
}

#[test]
fn builds_into_dist() {
    let dir = site(&[("index.typ", "Hello"), ("about.typ", "About")]);
    let out = typeset(dir.path(), &["build", "--offline"]);
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(0), "{stderr}");
    assert!(
        stderr.starts_with("built 2 pages: 0 errors, 0 warnings; wrote 21 files to dist in "),
        "{stderr}"
    );
    let home = fs::read_to_string(dir.path().join("dist/index.html")).unwrap();
    assert!(home.contains("<p>Hello</p>"), "{home}");
    assert!(dir.path().join("dist/about/index.html").is_file());
    assert!(dir.path().join("dist/sitemap.xml").is_file());
    assert!(dir.path().join("dist/robots.txt").is_file());
}

#[test]
fn a_failed_build_leaves_the_old_output() {
    let dir = site(&[("index.typ", "Hello")]);
    assert_eq!(
        typeset(dir.path(), &["build", "--offline"]).status.code(),
        Some(0)
    );
    fs::write(
        dir.path().join("content/index.typ"),
        "#link(\"/nowhere/\")[x]",
    )
    .unwrap();
    let out = typeset(dir.path(), &["build", "--offline"]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(
        stderr.contains("error: broken link `/nowhere/` (no such page or file), on /"),
        "{stderr}"
    );
    assert!(stderr.ends_with("; nothing was written\n"), "{stderr}");
    let home = fs::read_to_string(dir.path().join("dist/index.html")).unwrap();
    assert!(home.contains("<p>Hello</p>"));
}

#[test]
fn options_override_the_configuration() {
    let dir = site(&[("index.typ", "Hello")]);
    let out = typeset(
        dir.path(),
        &[
            "build",
            "--offline",
            "--base-url",
            "https://other.org/sub/",
            "--out",
            "public",
        ],
    );
    assert_eq!(out.status.code(), Some(0));
    let home = fs::read_to_string(dir.path().join("public/index.html")).unwrap();
    assert!(
        home.contains("<link rel=\"canonical\" href=\"https://other.org/sub/\">"),
        "{home}"
    );
    assert!(home.contains("<a href=\"/sub/\">T</a>"), "{home}");
}
