//! Image variants.

use std::io::Cursor;

use image::{ImageFormat, Rgb, RgbImage, Rgba, RgbaImage};
use typeset_assets::{ImageOptions, VariantFormat, variants};

fn jpeg(width: u32, height: u32) -> Vec<u8> {
    let image = RgbImage::from_fn(width, height, |x, y| {
        Rgb([(x % 256) as u8, (y % 256) as u8, 90])
    });
    let mut out = Cursor::new(Vec::new());
    image.write_to(&mut out, ImageFormat::Jpeg).unwrap();
    out.into_inner()
}

fn size(data: &[u8]) -> (u32, u32) {
    let image = image::load_from_memory(data).unwrap();
    (image.width(), image.height())
}

#[test]
fn smaller_widths_and_avif() {
    let data = jpeg(1000, 500);
    let options = ImageOptions {
        widths: vec![480, 800, 1000, 1600],
        avif: true,
        quality: 60,
    };
    let cache = tempfile::tempdir().unwrap();
    let set = variants(&data, &options, Some(cache.path())).unwrap();
    assert_eq!((set.width, set.height, set.mime), (1000, 500, "image/jpeg"));
    let list: Vec<(VariantFormat, u32, u32)> = set
        .variants
        .iter()
        .map(|v| (v.format, v.width, v.height))
        .collect();
    assert_eq!(
        list,
        [
            (VariantFormat::Original, 480, 240),
            (VariantFormat::Original, 800, 400),
            (VariantFormat::Avif, 480, 240),
            (VariantFormat::Avif, 800, 400),
            (VariantFormat::Avif, 1000, 500),
        ]
    );
    assert_eq!(size(&set.variants[0].data), (480, 240));
    assert_eq!(
        image::guess_format(&set.variants[1].data).unwrap(),
        ImageFormat::Jpeg
    );
    assert!(set.variants[2].data.windows(4).any(|w| w == b"avif"));

    // Kept in the cache, and the same next time.
    assert_eq!(std::fs::read_dir(cache.path()).unwrap().count(), 5);
    let again = variants(&data, &options, Some(cache.path())).unwrap();
    assert_eq!(again, set);
}

#[test]
fn png_with_transparency_without_avif() {
    let image = RgbaImage::from_fn(600, 300, |x, _| Rgba([0, 0, 0, (x % 256) as u8]));
    let mut data = Cursor::new(Vec::new());
    image.write_to(&mut data, ImageFormat::Png).unwrap();
    let options = ImageOptions {
        widths: vec![480],
        avif: false,
        quality: 70,
    };
    let set = variants(data.get_ref(), &options, None).unwrap();
    assert_eq!(set.mime, "image/png");
    assert_eq!(set.variants.len(), 1);
    let small = image::load_from_memory(&set.variants[0].data).unwrap();
    assert_eq!((small.width(), small.height()), (480, 240));
    assert!(small.color().has_alpha());
}

#[test]
fn small_images_only_get_avif_and_bad_data_fails() {
    let set = variants(&jpeg(100, 50), &ImageOptions::default(), None).unwrap();
    assert_eq!(set.variants.len(), 1);
    assert_eq!(set.variants[0].format, VariantFormat::Avif);
    assert!(variants(b"not an image", &ImageOptions::default(), None).is_err());
}
