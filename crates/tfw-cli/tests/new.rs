//! `tfw new` and `tfw new-page` end to end.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn tfw(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tfw"))
        .args(args)
        .current_dir(dir)
        .env("NO_COLOR", "1")
        .env("SOURCE_DATE_EPOCH", "1796083200") // 2026-12-01
        .env_remove("TFW_ENV")
        .output()
        .unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

#[test]
fn new_sites_build_cleanly() {
    for (lang, post) in [
        ("tr", "content/yazilar/ilk-yazi.typ"),
        ("en", "content/posts/first-post.typ"),
        ("de", "content/posts/first-post.typ"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let out = tfw(dir.path(), &["new", "site", "--lang", lang]);
        assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
        let site = dir.path().join("site");
        assert!(site.join(post).is_file(), "{lang}");
        assert!(
            fs::read_to_string(site.join(post))
                .unwrap()
                .contains("date: datetime(year: 2026, month: 12, day: 1)")
        );
        assert!(
            fs::read_to_string(site.join("site.toml"))
                .unwrap()
                .contains(&format!("default_lang = \"{lang}\""))
        );

        let out = tfw(&site, &["build", "--offline"]);
        let message = stderr(&out);
        assert_eq!(out.status.code(), Some(0), "{lang}: {message}");
        assert!(
            message.starts_with("built 3 pages: 0 errors, 0 warnings"),
            "{lang}: {message}"
        );
        assert!(site.join("dist/index.html").is_file());
    }
}

#[test]
fn new_refuses_a_folder_with_files() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("site")).unwrap();
    fs::write(dir.path().join("site/notes.txt"), "mine").unwrap();
    let out = tfw(dir.path(), &["new", "site"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("already exists and is not empty"));
    assert!(!dir.path().join("site/site.toml").exists());

    let out = tfw(dir.path(), &["new", "other", "--lang", "Turkish"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(!dir.path().join("other").exists());
}

#[test]
fn new_pages_and_collections() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(tfw(dir.path(), &["new", "site"]).status.code(), Some(0));
    let site = dir.path().join("site");

    let out = tfw(&site, &["new-page", "posts/second-post"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        fs::read_to_string(site.join("content/posts/second-post.typ")).unwrap(),
        "#metadata((\n  title: \"second post\",\n  date: datetime(year: 2026, month: 12, day: 1),\n  \
         // Remove this line to publish the page.\n  draft: true,\n))<frontmatter>\n\n"
    );
    // Existing pages are never overwritten.
    let out = tfw(&site, &["new-page", "content/posts/second-post.typ"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("already exists"));

    let out = tfw(&site, &["new-page", "Notes", "--collection"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    fs::write(
        site.join("content/Notes/a.typ"),
        "#metadata((title: \"A\"))<frontmatter>",
    )
    .unwrap();

    // Drafts are left out, the collection lists its page.
    let out = tfw(&site, &["build", "--offline"]);
    let message = stderr(&out);
    assert_eq!(out.status.code(), Some(0), "{message}");
    assert!(message.contains("left out: 1 drafts"), "{message}");
    let notes = fs::read_to_string(site.join("dist/notes/index.html")).unwrap();
    assert!(notes.contains("<a href=\"/notes/a/\">A</a>"), "{notes}");
}

#[test]
fn new_page_needs_a_site_and_a_path_inside_it() {
    let dir = tempfile::tempdir().unwrap();
    let out = tfw(dir.path(), &["new-page", "a"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("has no site.toml"));

    assert_eq!(tfw(dir.path(), &["new", "site"]).status.code(), Some(0));
    let out = tfw(&dir.path().join("site"), &["new-page", "../escape"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(!dir.path().join("site/escape.typ").exists());
}
