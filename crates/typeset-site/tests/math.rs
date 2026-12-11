//! Math: MathML with typeset's font and stylesheet, or SVG (`[build] math`).

use std::fs;
use std::path::Path;

use typeset_site::output::{Output, OutputFile};
use typeset_site::{LoadOptions, Site, SiteOptions};

fn site(config: &str, files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("site.toml"),
        format!(
            "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/blog/\"\n\
             [build]\nsearch = false\n{config}\n"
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
        now: Some(0),
        ..SiteOptions::default()
    };
    let build = Site::load(root, &options).unwrap().build();
    assert!(build.succeeded(), "{:#?}", build.errors);
    build.output.unwrap()
}

fn page<'a>(output: &'a Output, path: &str) -> &'a str {
    match output.files.get(path) {
        Some(OutputFile::Page { html, .. }) => html,
        other => panic!("`{path}`: {other:?}"),
    }
}

fn data<'a>(output: &'a Output, path: &str) -> &'a [u8] {
    match output.files.get(path) {
        Some(OutputFile::Data(data)) => data,
        other => panic!("`{path}`: {other:?}"),
    }
}

/// The published math files: (stylesheet, font).
fn math_files(output: &Output) -> Option<(String, String)> {
    let find = |ext: &str| {
        output
            .files
            .keys()
            .find(|path| path.starts_with("assets/typeset/math.") && path.ends_with(ext))
            .cloned()
    };
    match (find(".css"), find(".woff2")) {
        (None, None) => None,
        (Some(css), Some(font)) => Some((css, font)),
        other => panic!("only one math file: {other:?}"),
    }
}

const PAGES: &[(&str, &str)] = &[
    ("content/index.typ", "No math here."),
    ("content/math.typ", "Inline $x^2$ and\n$ sum_(k=1)^n k $"),
];

#[test]
fn pages_with_mathml_load_the_font_and_stylesheet() {
    let dir = site("", PAGES);
    let output = build(dir.path());
    let (css, font) = math_files(&output).expect("math files");

    let math = page(&output, "math/index.html");
    assert!(math.contains("<math"), "{math}");
    assert!(
        math.contains(&format!(
            "<link rel=\"preload\" href=\"/blog/{font}\" as=\"font\" type=\"font/woff2\" crossorigin>"
        )),
        "{math}"
    );
    assert!(
        math.contains(&format!("<link rel=\"stylesheet\" href=\"/blog/{css}\">")),
        "{math}"
    );
    let home = page(&output, "index.html");
    assert!(!home.contains("assets/typeset/"), "{home}");

    // The stylesheet points at the font next to it; the font is WOFF2.
    let stylesheet = std::str::from_utf8(data(&output, &css)).unwrap();
    let name = font.rsplit('/').next().unwrap();
    assert!(stylesheet.contains(&format!("url({name})")), "{stylesheet}");
    assert_eq!(&data(&output, &font)[..4], b"wOF2");
}

#[test]
fn no_math_no_files() {
    let dir = site("", &PAGES[..1]);
    let output = build(dir.path());
    assert_eq!(math_files(&output), None);
}

#[test]
fn svg_math_needs_no_files() {
    let dir = site("math = \"svg\"", PAGES);
    let output = build(dir.path());
    assert_eq!(math_files(&output), None);
    let math = page(&output, "math/index.html");
    assert!(!math.contains("<math"), "{math}");
    assert!(math.contains("<svg"), "{math}");
}

#[test]
fn an_unknown_setting_is_an_error() {
    let dir = site("math = \"png\"", PAGES);
    let options = SiteOptions {
        offline: true,
        ..SiteOptions::default()
    };
    assert!(Site::load(dir.path(), &options).is_err());
}
