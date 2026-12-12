//! `typeset create`, `typeset new page` and `typeset new collection` end to end.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn typeset(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_typeset"))
        .args(args)
        .current_dir(dir)
        .env("NO_COLOR", "1")
        .env("SOURCE_DATE_EPOCH", "1796083200") // 2026-12-01
        .env_remove("TYPESET_ENV")
        .env_remove("TYPESET_ENV")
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
        let out = typeset(dir.path(), &["create", "site", "--lang", lang]);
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

        let out = typeset(&site, &["build", "--offline"]);
        let message = stderr(&out);
        assert_eq!(out.status.code(), Some(0), "{lang}: {message}");
        assert!(
            message.starts_with("built 3 pages: 0 errors, 0 warnings"),
            "{lang}: {message}"
        );
        assert!(site.join("dist/index.html").is_file());
    }
}

/// The starter `tsconfig.json` compiles scripts in `typeset build`, and an
/// editor reading it (`tsc` in the site folder) knows `import.meta.env`.
#[test]
fn new_sites_are_ready_for_typescript() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    assert_eq!(
        typeset(dir.path(), &["create", "site"]).status.code(),
        Some(0)
    );
    let site = dir.path().join("site");
    fs::create_dir_all(site.join("assets/js")).unwrap();
    fs::write(
        site.join("assets/js/main.ts"),
        "import { twice } from \"./_util.ts\";\n\
         const dev: boolean = import.meta.env.DEV;\n\
         console.log(twice(dev ? 1 : 2));\n",
    )
    .unwrap();
    fs::write(
        site.join("assets/js/_util.ts"),
        "export const twice = (n: number): number => n * 2;\n",
    )
    .unwrap();

    // A relative `--root` too: `tsc` and the bundler run in `.typeset/scripts`.
    let out = typeset(dir.path(), &["build", "--root", "site"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let cache = std::env::var_os("XDG_CACHE_HOME").map_or_else(
        || Path::new(&std::env::var_os("HOME").unwrap()).join(".cache"),
        Into::into,
    );
    let editor = Command::new(cache.join("typeset/typescript/7.0.2/lib/tsc"))
        .args(["-p", "tsconfig.json", "--pretty", "false"])
        .current_dir(&site)
        .output()
        .unwrap();
    assert!(
        editor.status.success(),
        "{}",
        String::from_utf8_lossy(&editor.stdout)
    );

    // A type error stops `typeset check`, but not `typeset dev`'s build (tested
    // with the server).
    fs::write(
        site.join("assets/js/_util.ts"),
        "export const twice = (n: number): string => n * 2;\n",
    )
    .unwrap();
    let out = typeset(&site, &["check"]);
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert!(
        stderr(&out).contains("assets/js/_util.ts:1:"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn new_refuses_a_folder_with_files() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("site")).unwrap();
    fs::write(dir.path().join("site/notes.txt"), "mine").unwrap();
    let out = typeset(dir.path(), &["create", "site"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("already exists and is not empty"));
    assert!(!dir.path().join("site/site.toml").exists());

    let out = typeset(dir.path(), &["create", "other", "--lang", "Turkish"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(!dir.path().join("other").exists());
}

#[test]
fn new_pages_and_collections() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        typeset(dir.path(), &["create", "site"]).status.code(),
        Some(0)
    );
    let site = dir.path().join("site");

    let out = typeset(&site, &["new", "page", "posts/second-post"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        fs::read_to_string(site.join("content/posts/second-post.typ")).unwrap(),
        "#metadata((\n  title: \"second post\",\n  date: datetime(year: 2026, month: 12, day: 1),\n  \
         // Remove this line to publish the page.\n  draft: true,\n))<frontmatter>\n\n"
    );
    // Existing pages are never overwritten.
    let out = typeset(&site, &["new", "page", "content/posts/second-post.typ"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("already exists"));

    let out = typeset(&site, &["new", "collection", "Notes"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    fs::write(
        site.join("content/Notes/a.typ"),
        "#metadata((title: \"A\"))<frontmatter>",
    )
    .unwrap();

    // Drafts are left out, the collection lists its page.
    let out = typeset(&site, &["build", "--offline"]);
    let message = stderr(&out);
    assert_eq!(out.status.code(), Some(0), "{message}");
    assert!(message.contains("left out: 1 drafts"), "{message}");
    let notes = fs::read_to_string(site.join("dist/notes/index.html")).unwrap();
    assert!(notes.contains("<a href=\"/notes/a/\">A</a>"), "{notes}");
}

/// A new page has the fields its collection requires.
#[test]
fn new_pages_follow_the_schema() {
    let dir = tempfile::tempdir().unwrap();
    typeset(dir.path(), &["create", "site"]);
    let site = dir.path().join("site");
    fs::write(
        site.join("content/posts/_collection.toml"),
        "[schema]\nlevel = { type = \"enum\", values = [\"basic\", \"expert\"], required = true }\n\
         note = \"string\"\n",
    )
    .unwrap();
    // The starter's post lacks the field.
    fs::remove_file(site.join("content/posts/first-post.typ")).unwrap();
    let out = typeset(&site, &["new", "page", "posts/second-post"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let text = fs::read_to_string(site.join("content/posts/second-post.typ")).unwrap();
    assert!(
        text.contains("\n  level: \"basic\", // one of: basic, expert\n"),
        "{text}"
    );
    let out = typeset(&site, &["build", "--offline", "--drafts"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));

    // A broken schema is shown instead of making half a page.
    fs::write(
        site.join("content/posts/_collection.toml"),
        "[schema]\nlevel = 3\n",
    )
    .unwrap();
    let out = typeset(&site, &["new", "page", "posts/third-post"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        stderr(&out).contains("content/posts/_collection.toml:2:1: `schema.level`"),
        "{}",
        stderr(&out)
    );
    assert!(!site.join("content/posts/third-post.typ").exists());
}

#[test]
fn new_page_needs_a_site_and_a_path_inside_it() {
    let dir = tempfile::tempdir().unwrap();
    let out = typeset(dir.path(), &["new", "page", "a"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("has no site.toml"));

    assert_eq!(
        typeset(dir.path(), &["create", "site"]).status.code(),
        Some(0)
    );
    let out = typeset(&dir.path().join("site"), &["new", "page", "../escape"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(!dir.path().join("site/escape.typ").exists());
}
