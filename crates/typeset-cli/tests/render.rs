//! `typeset util render` end to end: output, diagnostics and exit codes.

use std::fs;
use std::process::{Command, Output};

fn typeset(dir: &std::path::Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_typeset"))
        .args(args)
        .current_dir(dir)
        .env("NO_COLOR", "1")
        .output()
        .unwrap()
}

#[test]
fn renders_html_to_stdout() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.typ"), "= Title\n\nSome *bold* text.").unwrap();
    let out = typeset(dir.path(), &["util", "render", "a.typ", "--offline"]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "<h2 id=\"title\">Title</h2>\n<p>Some <strong>bold</strong> text.</p>\n"
    );
}

/// The file named through a symbolic link to the root: still inside it
/// (like Windows' short names, `C:\Users\RUNNER~1`, of a long path).
#[cfg(unix)]
#[test]
fn a_file_through_a_symbolic_link_is_inside_the_root() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.typ"), "Hi").unwrap();
    let links = tempfile::tempdir().unwrap();
    let link = links.path().join("site");
    std::os::unix::fs::symlink(dir.path(), &link).unwrap();
    let file = link.join("a.typ");
    let out = typeset(
        links.path(),
        &[
            "util",
            "render",
            file.to_str().unwrap(),
            "--root",
            link.to_str().unwrap(),
            "--offline",
        ],
    );
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(0), "{stderr}");
    assert_eq!(String::from_utf8(out.stdout).unwrap(), "<p>Hi</p>\n");
}

#[test]
fn compile_error_exits_with_1_and_points_at_the_source() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("bad.typ"), "ok\n#let x = ").unwrap();
    let out = typeset(dir.path(), &["util", "render", "bad.typ", "--offline"]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("error: "), "{stderr}");
    assert!(stderr.contains("--> bad.typ:2:9"), "{stderr}");
    assert!(out.stdout.is_empty());
}

#[test]
fn missing_root_exits_with_2() {
    let dir = tempfile::tempdir().unwrap();
    let out = typeset(
        dir.path(),
        &["util", "render", "a.typ", "--root", "does-not-exist"],
    );
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn invalid_source_date_epoch_exits_with_2() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.typ"), "x").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_typeset"))
        .args(["util", "render", "a.typ", "--offline"])
        .current_dir(dir.path())
        .env("SOURCE_DATE_EPOCH", "yesterday")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}
