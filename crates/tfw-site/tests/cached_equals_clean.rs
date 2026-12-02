//! The phase 4 acceptance test for the page cache: after every kind of
//! change to a site, a build that uses the cache gives exactly what a clean
//! build gives — every output byte, every error and every warning.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use tfw_site::build::Build;
use tfw_site::output::OutputFile;
use tfw_site::{LoadOptions, Site, SiteOptions};

/// 2027-01-01: after every date in the blog.
const NOW: i64 = 1_798_761_600;

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn build(root: &Path, cache: bool) -> Build {
    let options = SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        offline: true,
        now: Some(NOW),
        cache,
        ..SiteOptions::default()
    };
    match Site::load(root, &options) {
        Ok(site) => site.build(),
        Err(err) => panic!("{err}"),
    }
}

/// Everything a build produced: every output file's bytes, the errors and
/// the warnings.
fn everything(build: &Build) -> (BTreeMap<String, Vec<u8>>, Vec<String>, Vec<String>) {
    let mut files = BTreeMap::new();
    if let Some(output) = &build.output {
        for (path, file) in &output.files {
            let bytes = match file {
                OutputFile::Page { html, .. } => html.as_bytes().to_vec(),
                OutputFile::Data(data) => data.to_vec(),
                OutputFile::Copy(source) => fs::read(source).unwrap(),
            };
            files.insert(path.clone(), bytes);
        }
    }
    let messages = |diags: &[tfw_typst::Diagnostic]| -> Vec<String> {
        diags.iter().map(|d| format!("{d:?}")).collect()
    };
    (files, messages(&build.errors), messages(&build.warnings))
}

/// Builds with and without the cache and requires the same result; returns
/// how many pages came from the cache.
fn check(root: &Path, step: &str) -> u64 {
    let cached = build(root, true);
    let clean = build(root, false);
    let (cached_files, cached_errors, cached_warnings) = everything(&cached);
    let (clean_files, clean_errors, clean_warnings) = everything(&clean);
    assert_eq!(
        cached_files.keys().collect::<Vec<_>>(),
        clean_files.keys().collect::<Vec<_>>(),
        "{step}: different files"
    );
    for (path, bytes) in &clean_files {
        assert!(
            cached_files[path] == *bytes,
            "{step}: `{path}` differs\n--- cached:\n{}\n--- clean:\n{}",
            String::from_utf8_lossy(&cached_files[path]),
            String::from_utf8_lossy(bytes)
        );
    }
    assert_eq!(cached_errors, clean_errors, "{step}: errors");
    assert_eq!(cached_warnings, clean_warnings, "{step}: warnings");
    assert_eq!(clean.cached, 0);
    cached.cached
}

/// A change to the site at a root.
type Change = Box<dyn Fn(&Path)>;

fn edit(root: &Path, path: &str, change: impl FnOnce(String) -> String) {
    let path = root.join(path);
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, change(text)).unwrap();
}

#[test]
fn cached_builds_equal_clean_builds_after_every_change() {
    let dir = tempfile::tempdir().unwrap();
    let root: PathBuf = dir.path().join("blog");
    copy(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/sites/blog"),
        &root,
    );
    let root = root.as_path();
    // A page that reads the site settings and may be cached, so that a
    // change of the settings must invalidate it.
    fs::write(
        root.join("content/kunye.typ"),
        "#import \"@tfw/web:0.1.0\": site\n#metadata((title: \"Künye\"))<frontmatter>\n\
         #site.title — #site.extra.author",
    )
    .unwrap();

    // The first build fills the cache; the second uses it.
    assert_eq!(check(root, "first build"), 0);
    let all = check(root, "nothing changed");
    assert!(all >= 7, "the cache was not used: {all} pages");

    let steps: Vec<(&str, Change)> = vec![
        (
            "a page changes",
            Box::new(|root| edit(root, "content/hakkinda.typ", |t| t + "\nYeni paragraf.\n")),
        ),
        (
            "an imported helper changes",
            Box::new(|root| {
                edit(root, "content/_lib.typ", |t| {
                    t.replace("*Not:*", "*Dikkat:*")
                })
            }),
        ),
        (
            "an image changes",
            Box::new(|root| {
                edit(root, "content/haberler/logo.svg", |t| {
                    t.replace("2d6a4f", "b5179e")
                })
            }),
        ),
        (
            "a page is added",
            Box::new(|root| {
                fs::write(
                    root.join("content/haberler/yeni.typ"),
                    "#metadata((title: \"Yeni\", date: datetime(year: 2026, month: 12, day: 1), \
                     tags: \"Typst\"))<frontmatter>\nYeni haber.",
                )
                .unwrap();
            }),
        ),
        (
            "a page is removed",
            Box::new(|root| fs::remove_file(root.join("content/haberler/ucuncu.typ")).unwrap()),
        ),
        (
            "a page is renamed",
            Box::new(|root| {
                fs::rename(
                    root.join("content/haberler/kod.typ"),
                    root.join("content/haberler/kod-ornegi.typ"),
                )
                .unwrap();
            }),
        ),
        (
            "the site settings change",
            Box::new(|root| {
                edit(root, "site.toml", |t| {
                    t.replace("Deneme Blogu", "Yeni Ad")
                        .replace("Deneme Yazarı", "Yeni Yazar")
                })
            }),
        ),
        (
            "a template changes",
            Box::new(|root| {
                edit(root, "templates/post.html", |t| {
                    t.replace("class=\"meta\"", "class=\"info\"")
                })
            }),
        ),
        (
            "a collection's settings change",
            Box::new(|root| {
                edit(root, "content/haberler/_collection.toml", |t| {
                    t.replace("paginate = 2", "paginate = 1")
                })
            }),
        ),
        (
            "a page becomes a draft",
            Box::new(|root| {
                edit(root, "content/haberler/ilk-haber.typ", |t| {
                    t.replace(
                        "categories: \"genel\",",
                        "categories: \"genel\",\n  draft: true,",
                    )
                })
            }),
        ),
        (
            "a page breaks",
            Box::new(|root| edit(root, "content/hakkinda.typ", |t| t + "\n#let x =\n")),
        ),
        (
            "the page is fixed",
            Box::new(|root| {
                edit(root, "content/hakkinda.typ", |t| {
                    t.replace("\n#let x =\n", "\n")
                })
            }),
        ),
        (
            "an English page changes",
            Box::new(|root| {
                edit(root, "content/en/news/hello.typ", |t| {
                    t.replace("first", "very first")
                })
            }),
        ),
    ];
    for (step, change) in steps {
        change(root);
        check(root, step);
        // And again, now that the cache has seen the change.
        let reused = check(root, &format!("{step} (again)"));
        assert!(reused > 0, "{step}: the cache was not used");
    }
}
