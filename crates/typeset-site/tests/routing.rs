//! Finding pages in `content/` and giving them URLs.

use std::fs;
use std::path::{Path, PathBuf};

use typeset_site::config::{Config, LoadOptions};
use typeset_site::discover::{CollectionDir, Content, DiscoverError, discover};
use typeset_site::route::{conflicts, url};

fn config(languages: &str) -> Config {
    let text = format!(
        "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com\"\n{languages}"
    );
    let options = LoadOptions {
        default_profile: "production".into(),
        ..LoadOptions::default()
    };
    Config::parse(&text, &options).unwrap()
}

/// A site with the given files (empty), relative to `content/`.
fn site(files: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for file in files {
        let path = dir.path().join("content").join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "").unwrap();
    }
    fs::create_dir_all(dir.path().join("content")).unwrap();
    dir
}

/// `(path below content/, language, URL)` of every page.
fn routes(root: &Path, config: &Config) -> Vec<(String, String, String)> {
    let content = discover(root, config).unwrap();
    content
        .pages
        .iter()
        .map(|source| {
            let path = source.path.strip_prefix("content").unwrap();
            (
                typeset_site::site::slash_path(path),
                source.lang.clone(),
                url(source, None, config).unwrap(),
            )
        })
        .collect()
}

fn route(path: &str, lang: &str, url: &str) -> (String, String, String) {
    (path.into(), lang.into(), url.into())
}

#[test]
fn folders_become_urls() {
    let dir = site(&[
        "index.typ",
        "about.typ",
        "news/index.typ",
        "news/first.typ",
        "news/2026/Second Post.typ",
        "Ünlü Yazılar/İlk.typ",
    ]);
    assert_eq!(
        routes(dir.path(), &config("")),
        [
            route("about.typ", "en", "/about/"),
            route("index.typ", "en", "/"),
            route("news/2026/Second Post.typ", "en", "/news/2026/second-post/"),
            route("news/first.typ", "en", "/news/first/"),
            route("news/index.typ", "en", "/news/"),
            route("Ünlü Yazılar/İlk.typ", "en", "/unlu-yazilar/ilk/"),
        ]
    );
}

#[test]
fn helpers_hidden_files_and_other_files_are_skipped() {
    let dir = site(&[
        "page.typ",
        "_lib.typ",
        "_partials/header.typ",
        ".hidden.typ",
        ".git/x.typ",
        "photo.jpg",
        "notes.txt",
        "news/_collection.toml",
        "news/a.typ",
    ]);
    let content = discover(dir.path(), &config("")).unwrap();
    let paths: Vec<&Path> = content.pages.iter().map(|s| s.path.as_path()).collect();
    assert_eq!(
        paths,
        [
            Path::new("content/news/a.typ"),
            Path::new("content/page.typ")
        ]
    );
    assert_eq!(
        content.collections,
        [CollectionDir {
            path: PathBuf::from("content/news"),
            dirs: vec!["news".into()],
            lang: None,
        }]
    );
}

#[test]
fn languages_from_folders_and_suffixes() {
    let dir = site(&[
        "index.typ",
        "about.typ",
        "about.en.typ",
        "en/index.typ",
        "en/news/first.typ",
        "de/x.de.typ",
    ]);
    let config = config("default_lang = \"tr\"\nlanguages = [\"tr\", \"en\", \"de\"]");
    assert_eq!(
        routes(dir.path(), &config),
        [
            route("about.en.typ", "en", "/en/about/"),
            route("about.typ", "tr", "/about/"),
            route("de/x.de.typ", "de", "/de/x/"),
            route("en/index.typ", "en", "/en/"),
            route("en/news/first.typ", "en", "/en/news/first/"),
            route("index.typ", "tr", "/"),
        ]
    );
}

#[test]
fn a_single_language_site_has_no_language_rules() {
    let dir = site(&["en/about.en.typ"]);
    assert_eq!(
        routes(dir.path(), &config("")),
        [route("en/about.en.typ", "en", "/en/about-en/")]
    );
}

#[test]
fn problems_are_all_reported() {
    let dir = site(&["en/x.de.typ", "!!!.typ", "ok.typ", "---/y.typ"]);
    let config = config("languages = [\"en\", \"de\"]");
    let errors: Vec<String> = discover(dir.path(), &config)
        .unwrap_err()
        .iter()
        .map(DiscoverError::to_string)
        .collect();
    assert_eq!(
        errors,
        [
            "content/!!!.typ: `!!!` has no letters or digits to make a URL from",
            "content/---/y.typ: `---` has no letters or digits to make a URL from",
            "content/en/x.de.typ: the file name says `de`, but it is in the `en` language folder",
        ]
    );
}

#[test]
fn missing_content_folder() {
    let dir = tempfile::tempdir().unwrap();
    let errors = discover(dir.path(), &config("")).unwrap_err();
    assert_eq!(errors[0].path, Path::new("content"));
}

#[cfg(unix)]
#[test]
fn symbolic_links_must_stay_inside_content() {
    let dir = site(&["a/page.typ"]);
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret.typ"), "").unwrap();
    std::os::unix::fs::symlink(outside.path(), dir.path().join("content/out")).unwrap();
    std::os::unix::fs::symlink(dir.path().join("content/a"), dir.path().join("content/b")).unwrap();
    std::os::unix::fs::symlink(
        dir.path().join("content"),
        dir.path().join("content/a/loop"),
    )
    .unwrap();
    let errors: Vec<String> = discover(dir.path(), &config(""))
        .unwrap_err()
        .iter()
        .map(DiscoverError::to_string)
        .collect();
    assert!(
        errors.contains(
            &"content/out: a symbolic link that leads outside the content folder".to_owned()
        ),
        "{errors:?}"
    );
    assert!(
        errors.iter().any(|e| e.ends_with("a symbolic link loop")),
        "{errors:?}"
    );
}

#[test]
fn slugs() {
    let dir = site(&["news/first.typ", "news/index.typ"]);
    let config = config("");
    let Content { pages, .. } = discover(dir.path(), &config).unwrap();
    let (first, index) = (&pages[0], &pages[1]);
    assert_eq!(
        url(first, Some("renamed"), &config).unwrap(),
        "/news/renamed/"
    );
    assert_eq!(
        url(first, Some("Not OK"), &config).unwrap_err(),
        "the slug `Not OK` is not URL-friendly; use `not-ok`"
    );
    assert_eq!(
        url(first, Some("a/b"), &config).unwrap_err(),
        "the slug `a/b` is not URL-friendly; use `a-b`"
    );
    assert!(url(index, Some("x"), &config).is_err());
}

#[test]
fn conflicting_urls() {
    let dir = site(&[
        "news.typ",
        "news/index.typ",
        "a b.typ",
        "a-b.typ",
        "unique.typ",
    ]);
    let config = config("");
    let content = discover(dir.path(), &config).unwrap();
    let urls: Vec<(String, &PathBuf)> = content
        .pages
        .iter()
        .map(|source| (url(source, None, &config).unwrap(), &source.path))
        .collect();
    let found = conflicts(urls.iter().map(|(url, path)| (url.as_str(), *path)));
    let messages: Vec<String> = found.iter().map(ToString::to_string).collect();
    assert_eq!(
        messages,
        [
            "several pages have the URL `/a-b/`: content/a b.typ content/a-b.typ",
            "several pages have the URL `/news/`: content/news/index.typ content/news.typ",
        ]
    );
}
