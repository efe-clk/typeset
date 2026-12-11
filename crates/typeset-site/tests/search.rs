//! The search index (Pagefind).

use std::fs;
use std::io::Read as _;
use std::path::Path;

use std::sync::Arc;
use typeset_site::output::{Output, OutputFile};

use typeset_site::site::{SearchIndex, SiteAsset};
use typeset_site::{LoadOptions, Site, SiteOptions};

fn site(config: &str, files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("site.toml"),
        format!(
            "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/blog/\"\n\
             default_lang = \"tr\"\nlanguages = [\"tr\", \"en\"]\n{config}\n"
        ),
    )
    .unwrap();
    for (path, data) in files {
        let path = dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, data).unwrap();
    }
    dir
}

fn build(root: &Path) -> Output {
    let options = SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        offline: true,
        now: Some(1_798_761_600),
        ..SiteOptions::default()
    };
    let site = Site::load(root, &options).unwrap();
    let build = site.build();
    assert!(build.succeeded(), "{:#?}", build.errors);
    build.output.unwrap()
}

fn bytes(output: &Output, path: &str) -> Vec<u8> {
    match output.files.get(path) {
        Some(OutputFile::Data(data)) => data.to_vec(),
        Some(OutputFile::Page { html, .. }) => html.as_bytes().to_vec(),
        other => panic!("`{path}`: {other:?}"),
    }
}

/// The indexed pages: URL and text of each fragment, by URL.
fn indexed(output: &Output) -> Vec<(String, String)> {
    let mut pages: Vec<(String, String)> = output
        .files
        .keys()
        .filter(|path| path.starts_with("pagefind/fragment/"))
        .map(|path| {
            let mut text = String::new();
            flate2::read::GzDecoder::new(&bytes(output, path)[..])
                .read_to_string(&mut text)
                .unwrap();
            let json: serde_json::Value =
                serde_json::from_str(text.strip_prefix("pagefind_dcd").unwrap()).unwrap();
            (
                json["url"].as_str().unwrap().to_owned(),
                json["content"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    pages.sort();
    pages
}

fn page(title: &str, extra: &str) -> String {
    format!("#metadata((title: \"{title}\"{extra}))<frontmatter>\n{title} metni.")
}

#[test]
fn compiled_pages_that_search_engines_see_are_indexed() {
    let dir = site(
        "",
        &[
            ("content/index.typ", &page("Ana", "")),
            ("content/en/index.typ", &page("Home", "")),
            ("content/news/_collection.toml", ""),
            ("content/news/a.typ", &page("Haber", "")),
            ("content/gizli.typ", &page("Gizli", ", noindex: true")),
            (
                "content/kopya.typ",
                &page("Kopya", ", canonical: \"/news/a/\""),
            ),
            ("content/404.typ", &page("Yok", "")),
        ],
    );
    let output = build(dir.path());
    let urls: Vec<String> = indexed(&output).into_iter().map(|(url, _)| url).collect();
    // With the path of `base_url`; no list, noindex, copy or 404 page.
    assert_eq!(urls, ["/blog/", "/blog/en/", "/blog/news/a/"]);

    // One index per language, from `<html lang>`.
    let entry: serde_json::Value =
        serde_json::from_slice(&bytes(&output, "pagefind/pagefind-entry.json")).unwrap();
    assert_eq!(entry["languages"]["tr"]["page_count"], 2);
    assert_eq!(entry["languages"]["en"]["page_count"], 1);
    for file in [
        "pagefind.js",
        "pagefind-component-ui.js",
        "wasm.tr.pagefind",
    ] {
        assert!(
            output.files.contains_key(&format!("pagefind/{file}")),
            "{file}"
        );
    }

    // The built-in templates show the search box, with the path of
    // `base_url`.
    let home = String::from_utf8(bytes(&output, "index.html")).unwrap();
    assert!(
        home.contains("<script src=\"/blog/pagefind/pagefind-component-ui.js\" type=\"module\">")
    );
    assert!(home.contains("<pagefind-searchbox></pagefind-searchbox>"));
}

#[test]
fn only_the_main_part_is_indexed() {
    let dir = site(
        "",
        &[
            (
                "templates/page.html",
                "<html lang=\"{{ lang }}\"><body><nav>Menü</nav>\
                 <main data-pagefind-body>{{ page.content }}\
                 <p data-pagefind-ignore>Paylaş</p></main></body></html>",
            ),
            ("content/index.typ", "Aranan metin."),
        ],
    );
    let output = build(dir.path());
    assert_eq!(
        indexed(&output),
        [("/blog/".to_owned(), "Aranan metin.".to_owned())]
    );
}

#[test]
fn search_can_be_turned_off() {
    let dir = site("[build]\nsearch = false", &[("content/index.typ", "Ana")]);
    let output = build(dir.path());
    assert!(
        !output
            .files
            .keys()
            .any(|path| path.starts_with("pagefind/"))
    );
    let home = String::from_utf8(bytes(&output, "index.html")).unwrap();
    assert!(!home.contains("pagefind-searchbox"), "{home}");
}

fn load(root: &Path, cache: bool) -> Site {
    let options = SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        offline: true,
        now: Some(1_798_761_600),
        cache,
        ..SiteOptions::default()
    };
    Site::load(root, &options).unwrap()
}

/// The search files of an output, by path.
fn search_files(output: &Output) -> Vec<(String, Vec<u8>)> {
    let mut files: Vec<(String, Vec<u8>)> = output
        .files
        .keys()
        .filter(|path| typeset_site::search::is_search_file(path))
        .map(|path| (path.clone(), bytes(output, path)))
        .collect();
    files.sort();
    files
}

#[test]
fn the_index_of_the_same_pages_is_stored() {
    let dir = site("", &[("content/a.typ", &page("Bir", ""))]);
    let first = load(dir.path(), true).build();
    let stored = dir.path().join(".typeset/cache/search.bin");
    assert!(stored.is_file());
    let first = search_files(first.output.as_ref().unwrap());

    // A broken record is ignored.
    fs::write(&stored, b"broken").unwrap();
    let again = load(dir.path(), true).build();
    assert_eq!(search_files(again.output.as_ref().unwrap()), first);

    // A stored index is used only for the same pages.
    let marked = |output: &Output| {
        indexed(output)
            .into_iter()
            .map(|(_, text)| text)
            .collect::<Vec<_>>()
    };
    fs::write(dir.path().join("content/a.typ"), page("İki", "")).unwrap();
    let changed = load(dir.path(), true).build();
    assert_eq!(
        marked(changed.output.as_ref().unwrap()),
        ["İki. İki metni."]
    );
}

#[test]
fn the_index_can_be_made_later() {
    let dir = site(
        "",
        &[
            ("content/index.typ", &page("Ana", "")),
            ("content/a.typ", &page("Bir", "")),
        ],
    );
    let before = load(dir.path(), false).build();
    let previous: Vec<SiteAsset> = search_files(before.output.as_ref().unwrap())
        .into_iter()
        .map(|(path, data)| SiteAsset {
            url: format!("/{path}"),
            data: Arc::from(data),
        })
        .collect();
    fs::write(dir.path().join("content/a.typ"), page("İki", "")).unwrap();
    let site = load(dir.path(), false);
    let now = site.build();
    assert!(now.pending_search.is_none());
    let expected = search_files(now.output.as_ref().unwrap());

    // The files of the last index are published meanwhile.
    let mut later = site.build_with(SearchIndex::Later(previous.clone()), None);
    assert!(later.succeeded(), "{:#?}", later.errors);
    let output = later.output.as_ref().unwrap();
    assert_eq!(
        search_files(output),
        search_files(before.output.as_ref().unwrap())
    );
    let mut made: Vec<(String, Vec<u8>)> = later
        .pending_search
        .take()
        .expect("pending")
        .run()
        .unwrap()
        .into_iter()
        .map(|file| {
            (
                file.url.trim_start_matches('/').to_owned(),
                file.data.to_vec(),
            )
        })
        .collect();
    made.sort();
    assert_eq!(made, expected);

    // Without a last index (the first build), it is made now.
    let first = site.build_with(SearchIndex::Later(Vec::new()), None);
    assert!(first.pending_search.is_none());
    assert_eq!(search_files(first.output.as_ref().unwrap()), expected);
}
