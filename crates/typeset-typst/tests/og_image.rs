//! Open Graph images: a Typst template rendered to a PNG.

use std::fs;
use std::path::Path;

use typeset_typst::{Environment, EnvironmentOptions, PackageOptions, Rendered, SiteData};

fn env(dir: &Path) -> Environment {
    let mut options = EnvironmentOptions::new(dir);
    options.packages = PackageOptions {
        dirs: vec![],
        cache: None,
        online: false,
    };
    options.now = Some(0);
    Environment::new(&options).unwrap()
}

fn data(page: &str) -> SiteData {
    SiteData {
        site: r#"{"title": "Örnek Site", "base_url": "https://example.com/"}"#.into(),
        page: page.into(),
        lang: Some("tr".into()),
        ..SiteData::default()
    }
}

/// Width and height of a PNG, from its header.
fn size(png: &[u8]) -> (u32, u32) {
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    let number = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
    (number(16), number(20))
}

fn png(rendered: Rendered) -> Vec<u8> {
    rendered
        .output
        .unwrap_or_else(|errors| panic!("{errors:#?}"))
}

#[test]
fn the_built_in_template_makes_a_1200_by_630_png() {
    let dir = tempfile::tempdir().unwrap();
    let rendered = env(dir.path()).render_og_image(
        None,
        &data(r#"{"title": "Typst ile çok uzun olmayan bir başlık", "summary": "Kısa bir özet."}"#),
    );
    assert!(rendered.warnings.is_empty(), "{:#?}", rendered.warnings);
    assert!(rendered.read_site);
    assert!(!rendered.read_index);
    // The built-in template is no file of the site.
    assert!(rendered.dependencies.is_empty());
    let png = png(rendered);
    assert_eq!(size(&png), (1200, 630));
    if let Ok(out) = std::env::var("OG_PREVIEW") {
        fs::write(out, &png).unwrap();
    }
}

#[test]
fn the_same_data_gives_the_same_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let env = env(dir.path());
    let data = data(r#"{"title": "Aynı"}"#);
    assert_eq!(
        png(env.render_og_image(None, &data)),
        png(env.render_og_image(None, &data))
    );
}

#[test]
fn a_site_template_sets_its_own_size_and_reads_files() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("templates")).unwrap();
    fs::write(dir.path().join("templates/colour.txt"), "red").unwrap();
    fs::write(
        dir.path().join("templates/og.typ"),
        "#import \"@typeset/web:0.1.0\" as typeset\n\
         #set page(width: 100pt, height: 50pt)\n\
         #let colour = read(\"colour.txt\")\n\
         #typeset.page().title #typeset.pages().len() #colour",
    )
    .unwrap();
    let rendered = env(dir.path()).render_og_image(
        Some(Path::new("templates/og.typ")),
        &data(r#"{"title": "T"}"#),
    );
    assert!(rendered.read_index);
    let files: Vec<_> = rendered
        .dependencies
        .iter()
        .map(|dep| dep.path.file_name().unwrap().to_str().unwrap().to_owned())
        .collect();
    assert_eq!(files, ["colour.txt", "og.typ"]);
    assert_eq!(size(&png(rendered)), (200, 100));
}

#[test]
fn errors_and_extra_pages_are_reported() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("broken.typ"), "#let x = (").unwrap();
    fs::write(dir.path().join("long.typ"), "A #pagebreak() B").unwrap();
    let env = env(dir.path());
    let errors = env
        .render_og_image(Some(Path::new("broken.typ")), &data("{}"))
        .output
        .unwrap_err();
    assert!(errors[0].location.is_some(), "{errors:#?}");
    let rendered = env.render_og_image(Some(Path::new("long.typ")), &data("{}"));
    assert!(
        rendered.warnings[0]
            .message
            .contains("made 2 pages; only the first is used"),
        "{:#?}",
        rendered.warnings
    );
    assert!(rendered.output.is_ok());
}
