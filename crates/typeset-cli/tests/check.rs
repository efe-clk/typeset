//! `typeset check` end to end.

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
fn a_good_site_passes() {
    let dir = site(&[("index.typ", "Hello"), ("about.typ", "About")]);
    let out = typeset(dir.path(), &["check", "--offline"]);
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
    let out = typeset(dir.path(), &["check", "--offline", "-j", "2"]);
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
    let out = typeset(dir.path(), &["check", "--offline", "--env", "staging"]);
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
    let out = typeset(dir.path(), &["check", "--offline"]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(out.stderr).unwrap(),
        "checked 2 pages: 0 errors, 0 warnings; left out: 1 drafts (--drafts), 0 future pages (--future)\n"
    );
    let out = typeset(
        dir.path(),
        &["check", "--offline", "--drafts", "--no-cache"],
    );
    assert_eq!(
        String::from_utf8(out.stderr).unwrap(),
        "checked 2 pages: 0 errors, 0 warnings\n"
    );
}

#[test]
fn strict_fails_on_warnings() {
    let dir = site(&[("index.typ", "#figure.caption[x]")]);
    let out = typeset(dir.path(), &["check", "--offline"]);
    assert_eq!(out.status.code(), Some(0));
    let out = typeset(dir.path(), &["check", "--offline", "--strict"]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(
        stderr.ends_with(
            "checked 1 pages: 0 errors, 1 warnings (1 from the cache); \
             warnings fail the build (--strict)\n"
        ),
        "{stderr}"
    );
}

#[test]
fn json_reports_on_stdout() {
    let dir = site(&[
        ("index.typ", "#figure.caption[x]"),
        ("bad.typ", "#let x ="),
        (
            "draft.typ",
            "#metadata((title: \"D\", draft: true))<frontmatter>",
        ),
    ]);
    let out = typeset(dir.path(), &["check", "--offline", "--format", "json"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stderr.is_empty());
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["status"], "failed");
    assert_eq!(report["pages"], 3);
    assert_eq!(
        report["excluded"],
        serde_json::json!([{ "path": "content/draft.typ", "reason": "draft" }])
    );
    let error = &report["errors"][0];
    assert_eq!(error["severity"], "error");
    assert_eq!(error["location"]["file"], "content/bad.typ");
    assert_eq!(error["location"]["line"], 1);
    assert_eq!(report["warnings"][0]["severity"], "warning");
    assert!(report.get("timings").is_none());
    assert!(report.get("output").is_none());

    // Setup errors too.
    fs::write(dir.path().join("site.toml"), "nonsense").unwrap();
    let out = typeset(dir.path(), &["check", "--format", "json"]);
    assert_eq!(out.status.code(), Some(2));
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["status"], "setup-error");
    assert!(report["errors"][0]["message"].is_string());
}

#[test]
fn timings_list_phases_and_pages() {
    let dir = site(&[("index.typ", "Hello"), ("about.typ", "About")]);
    let out = typeset(dir.path(), &["check", "--offline", "--timings"]);
    let stderr = String::from_utf8(out.stderr).unwrap();
    for phase in [
        "load",
        "compile: pass 1",
        "templates",
        "search index",
        "total",
    ] {
        assert!(stderr.contains(&format!("  {phase} ")), "{stderr}");
    }
    assert!(stderr.contains("slowest pages (2 of 2):"), "{stderr}");
    assert!(stderr.contains(" ms  content/about.typ\n"), "{stderr}");

    let out = typeset(
        dir.path(),
        &["build", "--offline", "--timings", "--format", "json"],
    );
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        report["output"],
        serde_json::json!({ "dir": "dist", "files": 21 })
    );
    let phases: Vec<&str> = report["timings"]["phases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|phase| phase["name"].as_str().unwrap())
        .collect();
    assert_eq!(phases.first(), Some(&"load"));
    assert_eq!(phases.last(), Some(&"write"));
    assert_eq!(report["timings"]["pages"].as_array().unwrap().len(), 2);
    assert!(report["timings"]["total_ms"].as_f64().unwrap() > 0.0);
}

#[test]
fn external_needs_the_network() {
    let dir = site(&[("index.typ", "Hello")]);
    let out = typeset(dir.path(), &["check", "--external", "--offline"]);
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("--external needs the network"), "{stderr}");
}
