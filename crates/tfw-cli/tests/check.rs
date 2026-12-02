//! `tfw check` end to end.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn tfw(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tfw"))
        .args(args)
        .current_dir(dir)
        .env("NO_COLOR", "1")
        .env_remove("TFW_ENV")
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
fn a_good_site_passes() {
    let dir = site(&[("index.typ", "Hello"), ("about.typ", "About")]);
    let out = tfw(dir.path(), &["check", "--offline"]);
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(0), "{stderr}");
    assert_eq!(stderr, "checked 2 pages: 0 errors, 0 warnings\n");
    assert!(out.stdout.is_empty());
}

#[test]
fn errors_of_all_pages_are_reported() {
    let dir = site(&[
        ("a.typ", "#let x ="),
        ("b.typ", "#let y ="),
        ("index.typ", "ok"),
    ]);
    let out = tfw(dir.path(), &["check", "--offline", "-j", "2"]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("--> content/a.typ:1:9"), "{stderr}");
    assert!(stderr.contains("--> content/b.typ:1:9"), "{stderr}");
    assert!(
        stderr.ends_with("checked 3 pages: 2 errors, 0 warnings\n"),
        "{stderr}"
    );
}

#[test]
fn configuration_errors_exit_with_2() {
    let dir = site(&[("index.typ", "Hi")]);
    let out = tfw(dir.path(), &["check", "--offline", "--env", "staging"]);
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(
        stderr.contains("option --env: there is no profile `[env.staging]`"),
        "{stderr}"
    );
}

#[test]
fn left_out_pages_are_counted() {
    let dir = site(&[
        ("index.typ", "Hi"),
        ("draft.typ", "#metadata((draft: true))<frontmatter>"),
    ]);
    let out = tfw(dir.path(), &["check", "--offline"]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(out.stderr).unwrap(),
        "checked 2 pages: 0 errors, 0 warnings; left out: 1 drafts (--drafts), 0 future pages (--future)\n"
    );
    let out = tfw(
        dir.path(),
        &["check", "--offline", "--drafts", "--no-cache"],
    );
    assert_eq!(
        String::from_utf8(out.stderr).unwrap(),
        "checked 2 pages: 0 errors, 0 warnings\n"
    );
}
