//! `typeset doctor` end to end.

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

/// The report lines with their level and topic, without the header.
fn report(out: &Output) -> Vec<String> {
    String::from_utf8(out.stdout.clone())
        .unwrap()
        .lines()
        .skip(2)
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect()
}

#[test]
fn a_healthy_site() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("site.toml"),
        "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com\"\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("content")).unwrap();
    fs::write(root.join("content/index.typ"), "Hello").unwrap();

    let out = typeset(root, &["doctor"]);
    assert_eq!(out.status.code(), Some(0));
    let header = String::from_utf8(out.stdout.clone()).unwrap();
    assert!(header.starts_with("typeset "), "{header}");
    assert!(header.contains("(Typst 0.15.1)"), "{header}");
    let lines = report(&out);
    assert!(
        lines.contains(&"ok site \"T\" at https://example.com/ (profile `production`)".into()),
        "{lines:#?}"
    );
    assert!(
        lines.contains(&"ok content 1 pages in 1 language (en), 0 collections".into()),
        "{lines:#?}"
    );
    assert!(lines.contains(&"ok cache empty; the next build fills it".into()));
    assert!(lines.last().unwrap().starts_with("no problems found"));
}

#[test]
fn problems_are_reported_and_fail() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("site.toml"),
        "schema_version = 1\ntitle = \"T\"\nbase_url = \"http://example.com\"\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("content")).unwrap();
    fs::create_dir_all(root.join("fonts")).unwrap();

    let out = typeset(root, &["doctor", "--out", "content"]);
    assert_eq!(out.status.code(), Some(1));
    let lines = report(&out);
    for expected in [
        "warning site `base_url` uses http; browsers warn on sites without https",
        "warning content no pages in `content/`; `typeset new page` creates one",
        "ok fonts `fonts/` has no font files; pages use only the fonts built into typeset",
        "1 error, 2 warnings",
    ] {
        assert!(lines.contains(&expected.into()), "{expected}\n{lines:#?}");
    }
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("error output refusing to write the site into")),
        "{lines:#?}"
    );

    // A broken `site.toml` is reported; the rest is still checked.
    fs::write(root.join("site.toml"), "nonsense").unwrap();
    let out = typeset(root, &["doctor"]);
    assert_eq!(out.status.code(), Some(1));
    let lines = report(&out);
    assert!(lines.iter().any(|line| line.starts_with("error site ")));
    assert!(lines.iter().any(|line| line.starts_with("ok packages ")));
}
