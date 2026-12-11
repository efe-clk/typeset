//! The old names (until 0.6): the `tfw` binary and the old command names
//! work as before, after one warning on stderr.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn run(program: &str, dir: &Path, args: &[&str]) -> Output {
    Command::new(program)
        .args(args)
        .current_dir(dir)
        .env("NO_COLOR", "1")
        .env("SOURCE_DATE_EPOCH", "1796083200") // 2026-12-01
        .output()
        .unwrap()
}

fn typeset(dir: &Path, args: &[&str]) -> Output {
    run(env!("CARGO_BIN_EXE_typeset"), dir, args)
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

/// The output of an old name: the new name's output, after one warning.
fn assert_same(old: &Output, new: &Output, warning: &str) {
    assert_eq!(old.status.code(), new.status.code());
    assert_eq!(old.stdout, new.stdout);
    assert_eq!(stderr(old), format!("warning: {warning}\n{}", stderr(new)));
}

#[test]
fn tfw_runs_typeset() {
    let dir = tempfile::tempdir().unwrap();
    let old = run(env!("CARGO_BIN_EXE_tfw"), dir.path(), &["--version"]);
    let new = typeset(dir.path(), &["--version"]);
    assert_same(
        &old,
        &new,
        "`tfw` was renamed to `typeset`; the old name stops working in 0.6",
    );
    assert!(String::from_utf8_lossy(&new.stdout).starts_with("typeset "));
}

#[test]
fn old_tool_commands() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.typ"), "= Title\n\nSome *bold* text.").unwrap();
    for (old, new) in [
        (
            &["render", "a.typ", "--offline"][..],
            &["util", "render", "a.typ", "--offline"][..],
        ),
        (&["highlight-css"], &["util", "highlight-css"]),
    ] {
        assert_same(
            &typeset(dir.path(), old),
            &typeset(dir.path(), new),
            &format!(
                "`typeset {}` was renamed to `typeset {}`; the old name stops working in 0.6",
                old[0],
                new[..2].join(" ")
            ),
        );
    }
}

#[test]
fn old_content_commands() {
    let dir = tempfile::tempdir().unwrap();
    let out = typeset(dir.path(), &["new", "site", "--lang", "en"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert!(stderr(&out).starts_with(
        "warning: `typeset new <folder>` was renamed to `typeset create <folder>`; \
         the old name stops working in 0.6\n"
    ));
    let site = dir.path().join("site");
    assert!(site.join("site.toml").is_file());

    let out = typeset(&site, &["new-page", "posts/second"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert!(stderr(&out).starts_with(
        "warning: `typeset new-page` was renamed to `typeset new page`; \
         the old name stops working in 0.6\n"
    ));
    assert!(site.join("content/posts/second.typ").is_file());

    let out = typeset(&site, &["new-page", "--collection", "notes"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert!(stderr(&out).starts_with(
        "warning: `typeset new-page --collection` was renamed to `typeset new collection`; \
         the old name stops working in 0.6\n"
    ));
    assert!(site.join("content/notes/_collection.toml").is_file());
}

#[test]
fn old_variables_warn() {
    let dir = tempfile::tempdir().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_typeset"))
        .arg("--version")
        .env("NO_COLOR", "1")
        .env("TFW_ENV", "production")
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert!(
        stderr(&out).starts_with(
            "warning: environment variables starting with `TFW_` were renamed to `TYPESET_` \
             (set: `TFW_ENV`)"
        ),
        "{}",
        stderr(&out)
    );
}
