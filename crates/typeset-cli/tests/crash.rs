//! A crash (a Rust panic) in any part of a build becomes the error of the
//! page or file it happened in; `typeset build` reports it like any other error
//! and does not stop with a panic. `TEST_TYPESET_CRASH` (debug builds only)
//! makes the guarded call whose description contains it crash.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn build(dir: &Path, crash: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_typeset"))
        .args(["build", "--no-cache"])
        .current_dir(dir)
        .env("NO_COLOR", "1")
        .env("TEST_TYPESET_CRASH", crash)
        .env_remove("TYPESET_ENV")
        .env_remove("TYPESET_ENV")
        .output()
        .unwrap()
}

/// A site with a page, a stylesheet, an image and a script entry.
fn site() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("site.toml"),
        "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com\"\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("content")).unwrap();
    fs::write(
        root.join("content/index.typ"),
        "Hello #image(\"photo.png\", alt: \"A pixel\")",
    )
    .unwrap();
    fs::write(
        root.join("content/photo.png"),
        include_bytes!("../../typeset-typst/tests/elements/assets/pixel.png"),
    )
    .unwrap();
    fs::write(root.join("content/about.typ"), "About").unwrap();
    fs::create_dir_all(root.join("assets/css")).unwrap();
    fs::write(root.join("assets/css/site.css"), "p { margin: 7px }").unwrap();
    fs::create_dir_all(root.join("assets/js")).unwrap();
    fs::write(root.join("assets/js/main.ts"), "console.log(1);\n").unwrap();
    dir
}

/// Builds with a crash in `crash`; checks that the build reports it as a
/// problem of `file`, with the request to report it, and no panic.
fn crashes(crash: &str, file: &str, code: i32) -> String {
    let dir = site();
    let out = build(dir.path(), crash);
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(code), "{crash}: {stderr}");
    assert!(!stderr.contains("panicked"), "{crash}: {stderr}");
    let line = stderr
        .lines()
        .find(|line| line.contains("typeset crashed"))
        .unwrap_or_else(|| panic!("{crash}: no crash reported: {stderr}"));
    assert!(line.contains(file), "{crash}: {line}");
    assert!(stderr.contains("please report it"), "{crash}: {stderr}");
    stderr
}

#[test]
fn without_a_crash_the_site_builds() {
    let dir = site();
    let out = build(dir.path(), "");
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(0), "{stderr}");
    assert!(stderr.contains("0 errors, 0 warnings"), "{stderr}");
}

#[test]
fn a_crash_in_a_page_is_its_error() {
    let stderr = crashes("compiling `content/about.typ`", "about.typ", 1);
    assert!(stderr.contains("1 error"), "{stderr}");
}

#[test]
fn a_crash_in_a_template_is_the_pages_error() {
    crashes("rendering `content/about.typ`", "content/about.typ", 1);
}

#[test]
fn a_crash_in_a_stylesheet_is_its_error() {
    crashes("processing `assets/css/site.css`", "assets/css/site.css", 1);
}

#[test]
fn a_crash_in_the_scripts_is_their_error() {
    crashes("compiling the scripts", "assets/js/main.ts", 1);
}

#[test]
fn a_crash_in_an_image_is_a_warning() {
    // The image is published as it is, without smaller versions.
    crashes("resizing", "photo.png", 0);
}

#[test]
fn a_crash_in_the_search_index_is_an_error() {
    crashes("building the search index", "search index", 1);
}
