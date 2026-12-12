//! The dogfood documentation site (`examples/docs`) builds cleanly with the
//! built-in `docs` theme in both English and Turkish and emits valid HTML.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn typeset(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_typeset"))
        .args(args)
        .current_dir(dir)
        .env("NO_COLOR", "1")
        .env_remove("TYPESET_ENV")
        .env("SOURCE_DATE_EPOCH", "1798761600")
        .output()
        .unwrap()
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        if name == ".typeset" || name == "dist" || name == "node_modules" {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            copy(&path, &to.join(&name));
        } else {
            fs::copy(&path, to.join(&name)).unwrap();
        }
    }
}

fn collect_html(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect_html(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("html") {
            out.push(path);
        }
    }
}

fn read(dir: &Path, path: &str) -> String {
    fs::read_to_string(dir.join("dist").join(path)).unwrap_or_else(|err| panic!("`{path}`: {err}"))
}

#[test]
fn the_docs_site_builds_cleanly() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/docs");
    let dir = tempfile::tempdir().unwrap();
    copy(&source, dir.path());

    let out = typeset(dir.path(), &["build", "--offline", "--strict"]);
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(0), "{stderr}");
    assert!(stderr.contains(": 0 errors, 0 warnings;"), "{stderr}");

    let root = dir.path();
    let exists = |path: &str| root.join("dist").join(path).is_file();
    for path in [
        "index.html",
        "404.html",
        "sitemap.xml",
        "robots.txt",
        "pagefind/pagefind.js",
        "guide/index.html",
        "guide/getting-started/index.html",
        "guide/content/index.html",
        "guide/templates-and-themes/index.html",
        "guide/scripts-and-islands/index.html",
        "guide/deployment/index.html",
        "reference/index.html",
        "reference/configuration/index.html",
        "reference/commands/index.html",
        "reference/compatibility/index.html",
        "tr/index.html",
        "tr/404.html",
        "tr/kilavuz/index.html",
        "tr/kilavuz/baslarken/index.html",
        "tr/kilavuz/icerik/index.html",
        "tr/kilavuz/sablonlar-ve-temalar/index.html",
        "tr/kilavuz/betikler-ve-parcalar/index.html",
        "tr/kilavuz/yayin/index.html",
        "tr/basvuru/index.html",
        "tr/basvuru/yapilandirma/index.html",
        "tr/basvuru/komutlar/index.html",
        "tr/basvuru/uyumluluk/index.html",
    ] {
        assert!(exists(path), "missing `{path}`");
    }

    // English getting-started page: docs theme chrome, sidebar, edit link,
    // repository link, callouts, and hreflang link to Turkish translation.
    let started = read(root, "guide/getting-started/index.html");
    for part in [
        "<h1>Getting Started</h1>",
        "https://github.com/efe-clk/typeset",
        "https://github.com/efe-clk/typeset/edit/main/examples/docs/content/guide/getting-started.typ",
        "hreflang=\"tr\"",
        "/tr/kilavuz/baslarken/",
        "Drafts in development",
    ] {
        assert!(
            started.contains(part),
            "missing `{part}` in getting-started"
        );
    }

    // Math page renders native MathML.
    let content = read(root, "guide/content/index.html");
    assert!(
        content.contains("<math"),
        "expected MathML on guide/content"
    );

    // Shared data/commands.toml renders into both EN and TR command tables.
    let en_cmds = read(root, "reference/commands/index.html");
    assert!(en_cmds.contains("typeset doctor"));
    assert!(en_cmds.contains("Audit configuration, theme lockfile"));

    let tr_cmds = read(root, "tr/basvuru/komutlar/index.html");
    assert!(tr_cmds.contains("typeset doctor"));
    assert!(tr_cmds.contains("tema kilidini"));

    // Every generated HTML page passes the HTML/accessibility validator.
    let mut html_files = Vec::new();
    collect_html(&root.join("dist"), &mut html_files);
    assert!(html_files.len() >= 22);
    for file in html_files {
        let html = fs::read_to_string(&file).unwrap();
        let problems = typeset_site::theme_check::html_problems(&html);
        assert!(
            problems.is_empty(),
            "{} had HTML problems: {problems:?}",
            file.display()
        );
    }
}
