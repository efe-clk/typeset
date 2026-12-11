//! `typeset clean` end to end.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn tfw(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_typeset"))
        .args(args)
        .current_dir(dir)
        .env("NO_COLOR", "1")
        .output()
        .unwrap()
}

fn site() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("site.toml"),
        "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com\"\n",
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("content")).unwrap();
    fs::write(dir.path().join("content/index.typ"), "Hello").unwrap();
    dir
}

#[test]
fn removes_the_output_and_the_cache() {
    let dir = site();
    let root = dir.path();
    assert!(tfw(root, &["build", "--offline"]).status.success());
    assert!(root.join("dist/index.html").is_file());
    assert!(root.join(".typeset/cache").is_dir());

    let out = tfw(root, &["clean"]);
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stderr).unwrap(),
        "removed dist, .typeset\n"
    );
    assert!(!root.join("dist").exists());
    assert!(!root.join(".typeset").exists());
    assert!(root.join("content/index.typ").is_file());

    let out = tfw(root, &["clean"]);
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stderr).unwrap(),
        "nothing to clean: no `dist` or `.typeset`\n"
    );
}

/// The old cache folder `.tfw/` becomes `.typeset/` on the first command
/// (until 0.6); `clean` removes both when both are there.
#[test]
fn the_old_cache_folder_is_renamed() {
    let dir = site();
    let root = dir.path();
    fs::create_dir_all(root.join(".tfw/cache")).unwrap();
    fs::write(root.join(".tfw/cache/marker"), "").unwrap();
    let out = tfw(root, &["check", "--offline"]);
    assert!(out.status.success());
    assert!(
        String::from_utf8(out.stderr).unwrap().starts_with(
            "warning: renamed the cache folder `.tfw/` to `.typeset/`, its new name\n"
        )
    );
    assert!(root.join(".typeset/cache/marker").is_file());
    assert!(!root.join(".tfw").exists());

    fs::create_dir_all(root.join(".tfw")).unwrap();
    let out = tfw(root, &["clean"]);
    assert_eq!(
        String::from_utf8(out.stderr).unwrap(),
        "removed .typeset, .tfw\n"
    );
}

#[test]
fn another_output_folder() {
    let dir = site();
    let root = dir.path();
    assert!(
        tfw(root, &["build", "--offline", "--out", "public"])
            .status
            .success()
    );
    assert!(tfw(root, &["clean", "--out", "public"]).status.success());
    assert!(!root.join("public").exists());
}

#[test]
fn refuses_to_remove_sources_or_folders_outside_the_site() {
    let dir = site();
    let root = dir.path().join("site");
    fs::create_dir_all(&root).unwrap();
    for entry in ["site.toml", "content"] {
        fs::rename(dir.path().join(entry), root.join(entry)).unwrap();
    }
    fs::create_dir_all(dir.path().join("elsewhere")).unwrap();
    fs::write(dir.path().join("elsewhere/keep.txt"), "keep").unwrap();

    for out in ["content", "..", "../elsewhere", "."] {
        let output = tfw(&root, &["clean", "--out", out]);
        assert_eq!(output.status.code(), Some(2), "{out}");
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(
            stderr.starts_with("error: refusing to remove"),
            "{out}: {stderr}"
        );
    }
    assert!(root.join("content/index.typ").is_file());
    assert!(dir.path().join("elsewhere/keep.txt").is_file());

    // Not a site folder at all.
    let output = tfw(dir.path(), &["clean"]);
    assert_eq!(output.status.code(), Some(2));
}
