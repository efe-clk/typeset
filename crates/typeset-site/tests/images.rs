//! Smaller and AVIF versions of images in pages.

use std::fs;
use std::io::Cursor;
use std::path::Path;

use image::{ImageFormat, Rgb, RgbImage};
use typeset_site::build::Build;
use typeset_site::output::OutputFile;
use typeset_site::{LoadOptions, Site, SiteOptions};

fn jpeg(width: u32, height: u32) -> Vec<u8> {
    let image = RgbImage::from_fn(width, height, |x, y| {
        Rgb([(x % 256) as u8, (y % 256) as u8, 7])
    });
    let mut out = Cursor::new(Vec::new());
    image.write_to(&mut out, ImageFormat::Jpeg).unwrap();
    out.into_inner()
}

fn site(images: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("site.toml"),
        format!(
            "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/blog/\"\n\
             [images]\n{images}"
        ),
    )
    .unwrap();
    fs::create_dir_all(root.join("content/news")).unwrap();
    fs::write(root.join("content/news/photo.jpg"), jpeg(1000, 500)).unwrap();
    fs::write(root.join("content/news/icon.jpg"), jpeg(100, 100)).unwrap();
    fs::write(
        root.join("content/news/a.typ"),
        "#image(\"photo.jpg\", alt: \"Photo\")\n\n#link(\"/\")[#image(\"icon.jpg\", alt: \"Icon\")]",
    )
    .unwrap();
    fs::write(root.join("content/index.typ"), "Home").unwrap();
    dir
}

fn build(root: &Path, cache: bool) -> Build {
    let options = SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        offline: true,
        now: Some(0),
        cache,
        ..SiteOptions::default()
    };
    Site::load(root, &options).unwrap().build()
}

fn page(build: &Build, path: &str) -> String {
    match &build.output.as_ref().unwrap().files[path] {
        OutputFile::Page { html, .. } => html.to_string(),
        _ => panic!(),
    }
}

#[test]
fn images_become_pictures_with_variants() {
    let dir = site("widths = [480, 800]\n");
    let build = build(dir.path(), true);
    assert!(build.succeeded(), "{:#?}", build.errors);
    assert!(build.warnings.is_empty(), "{:#?}", build.warnings);
    let files: Vec<&str> = build
        .output
        .as_ref()
        .unwrap()
        .files
        .keys()
        .map(String::as_str)
        .filter(|path| path.starts_with("news/") && !path.ends_with(".html"))
        .collect();
    assert_eq!(
        files,
        [
            "news/a/index.html",
            "news/icon-100w.avif",
            "news/icon.jpg",
            "news/photo-1000w.avif",
            "news/photo-480w.avif",
            "news/photo-480w.jpg",
            "news/photo-800w.avif",
            "news/photo-800w.jpg",
            "news/photo.jpg",
        ]
        .into_iter()
        .filter(|path| !path.ends_with(".html"))
        .collect::<Vec<_>>()
    );
    let html = page(&build, "news/a/index.html");
    let sizes = "sizes=\"(max-width: 1000px) 100vw, 1000px\"";
    assert!(
        html.contains(&format!(
            "<picture><source type=\"image/avif\" srcset=\"/blog/news/photo-480w.avif 480w, \
             /blog/news/photo-800w.avif 800w, /blog/news/photo-1000w.avif 1000w\" {sizes}>\
             <img src=\"/blog/news/photo.jpg\" alt=\"Photo\""
        )),
        "{html}"
    );
    assert!(
        html.contains(&format!(
            "srcset=\"/blog/news/photo-480w.jpg 480w, /blog/news/photo-800w.jpg 800w, \
             /blog/news/photo.jpg 1000w\" {sizes}>"
        )),
        "{html}"
    );
    // Small images only get AVIF; images in links too.
    assert!(
        html.contains(
            "<a href=\"/blog/\"><picture><source type=\"image/avif\" \
             srcset=\"/blog/news/icon-100w.avif 100w\" sizes=\"(max-width: 100px) 100vw, 100px\">\
             <img src=\"/blog/news/icon.jpg\" alt=\"Icon\""
        ),
        "{html}"
    );
    assert!(dir.path().join(".typeset/cache/images").is_dir());

    // From the cache: the same.
    let again = build_again(dir.path());
    assert_eq!(again, html);
}

fn build_again(root: &Path) -> String {
    page(&build(root, true), "news/a/index.html")
}

#[test]
fn without_avif_only_srcset() {
    let dir = site("widths = [480]\navif = false\n");
    let build = build(dir.path(), false);
    assert!(build.succeeded(), "{:#?}", build.errors);
    let html = page(&build, "news/a/index.html");
    assert!(!html.contains("<picture>"), "{html}");
    assert!(
        html.contains("srcset=\"/blog/news/photo-480w.jpg 480w, /blog/news/photo.jpg 1000w\""),
        "{html}"
    );
    // The small image is left as it is.
    assert!(
        html.contains("<img src=\"/blog/news/icon.jpg\" alt=\"Icon\" width=\"100\""),
        "{html}"
    );
}

#[test]
fn bad_settings_are_rejected() {
    for (images, message) in [
        (
            "widths = [8]\n",
            "widths must be between 16 and 8192 pixels, not 8",
        ),
        (
            "quality = 0\n",
            "`quality` must be between 1 and 100, not 0",
        ),
        ("size = 1\n", "unknown field `size`"),
    ] {
        let dir = site(images);
        let options = SiteOptions::default();
        let Err(err) = Site::load(dir.path(), &options) else {
            panic!("{images}")
        };
        assert!(err.to_string().contains(message), "{err}");
    }
}
