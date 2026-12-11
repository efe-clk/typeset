//! Image variants: smaller versions of a JPEG or PNG and AVIF versions,
//! for `srcset` and `<picture>`.
//!
//! - For every configured width below the image's own width there is a
//!   resized copy in the original format, and with AVIF on, an AVIF copy;
//!   at the image's own width there is an AVIF copy too (the original file
//!   itself is published as it is).
//! - The EXIF orientation is applied, and variants carry no metadata (no
//!   camera data or GPS position).
//! - Encoding AVIF is slow, so every variant is kept in a cache folder under
//!   a hash of the input and the settings, and made only once.

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType as PngFilter, PngEncoder};
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};
use rayon::prelude::*;

/// How to make variants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageOptions {
    /// Widths in pixels; those not below the image's width are skipped.
    pub widths: Vec<u32>,
    /// Make AVIF copies.
    pub avif: bool,
    /// AVIF quality, 1–100.
    pub quality: u8,
}

impl Default for ImageOptions {
    fn default() -> Self {
        Self {
            widths: vec![480, 800, 1200, 1600, 2000],
            avif: true,
            quality: 70,
        }
    }
}

/// Changes whenever variants would come out differently.
const VERSION: &str = "typeset image variants 2";

/// Quality of resized JPEGs.
const JPEG_QUALITY: u8 = 82;

/// AVIF encoder speed (1 slowest, 10 fastest).
const AVIF_SPEED: u8 = 6;

/// The format of a variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VariantFormat {
    /// The format of the original (JPEG or PNG).
    Original,
    Avif,
}

/// One variant of an image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variant {
    pub width: u32,
    pub height: u32,
    pub format: VariantFormat,
    pub data: Arc<[u8]>,
}

/// An image and its variants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageSet {
    /// The size of the original (after its EXIF orientation).
    pub width: u32,
    pub height: u32,
    /// The MIME type of the original: `image/jpeg` or `image/png`.
    pub mime: &'static str,
    /// Sorted by format, then width.
    pub variants: Vec<Variant>,
}

/// Whether variants are made for a file with this extension.
pub fn has_variants(extension: &str) -> bool {
    matches!(
        extension.to_ascii_lowercase().as_str(),
        "jpg" | "jpeg" | "png"
    )
}

/// The variants of the image `data` (a JPEG or PNG). `cache` is a folder
/// to keep variants in, if any.
pub fn variants(
    data: &[u8],
    options: &ImageOptions,
    cache: Option<&Path>,
) -> Result<ImageSet, String> {
    let format = image::guess_format(data).map_err(|err| format!("unknown image format: {err}"))?;
    let mime = match format {
        ImageFormat::Jpeg => "image/jpeg",
        ImageFormat::Png => "image/png",
        _ => return Err("only JPEG and PNG images get variants".into()),
    };
    let image = decode(data, format)?;
    let (width, height) = (image.width(), image.height());

    let mut jobs: Vec<(u32, VariantFormat)> = Vec::new();
    for &target in &options.widths {
        if target < width {
            jobs.push((target, VariantFormat::Original));
            if options.avif {
                jobs.push((target, VariantFormat::Avif));
            }
        }
    }
    if options.avif {
        jobs.push((width, VariantFormat::Avif));
    }
    let source_hash = blake3::hash(data).to_hex();
    let mut variants = jobs
        .par_iter()
        .map(|&(target, variant_format)| {
            let target_height = scaled_height(width, height, target);
            let key = blake3::hash(
                format!(
                    "{VERSION}\0{source_hash}\0{target}\0{variant_format:?}\0{}\0{JPEG_QUALITY}\0{AVIF_SPEED}",
                    options.quality
                )
                .as_bytes(),
            )
            .to_hex();
            let cached = cache.map(|dir| dir.join(format!("{}.bin", &key[..32])));
            let data = match cached.as_ref().and_then(|path| fs::read(path).ok()) {
                Some(data) => data,
                None => {
                    let resized = if target == width {
                        image.clone()
                    } else {
                        image.resize_exact(target, target_height, FilterType::Lanczos3)
                    };
                    let data = encode(&resized, format, variant_format, options.quality)?;
                    if let Some(path) = &cached {
                        store(path, &data);
                    }
                    data
                }
            };
            Ok(Variant {
                width: target,
                height: target_height,
                format: variant_format,
                data: data.into(),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    variants.sort_by_key(|variant| (variant.format, variant.width));
    Ok(ImageSet {
        width,
        height,
        mime,
        variants,
    })
}

fn decode(data: &[u8], format: ImageFormat) -> Result<DynamicImage, String> {
    let mut decoder = ImageReader::with_format(Cursor::new(data), format)
        .into_decoder()
        .map_err(|err| format!("cannot read the image: {err}"))?;
    let orientation = decoder
        .orientation()
        .map_err(|err| format!("cannot read the image: {err}"))?;
    let mut image = DynamicImage::from_decoder(decoder)
        .map_err(|err| format!("cannot read the image: {err}"))?;
    image.apply_orientation(orientation);
    Ok(image)
}

fn scaled_height(width: u32, height: u32, target: u32) -> u32 {
    ((u64::from(height) * u64::from(target) + u64::from(width) / 2) / u64::from(width)).max(1)
        as u32
}

fn encode(
    image: &DynamicImage,
    original: ImageFormat,
    format: VariantFormat,
    quality: u8,
) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    match (format, original) {
        (VariantFormat::Avif, _) => {
            let rgba = image.to_rgba8();
            let pixels: Vec<ravif::RGBA8> = rgba
                .as_raw()
                .as_chunks::<4>()
                .0
                .iter()
                .map(|&[r, g, b, a]| ravif::RGBA8::new(r, g, b, a))
                .collect();
            let encoded = ravif::Encoder::new()
                .with_quality(f32::from(quality))
                .with_alpha_quality(f32::from(quality))
                .with_speed(AVIF_SPEED)
                // rav1e's output depends on its thread count; one thread per
                // image keeps builds reproducible (images run in parallel).
                .with_num_threads(Some(1))
                .encode_rgba(ravif::Img::new(
                    &pixels[..],
                    rgba.width() as usize,
                    rgba.height() as usize,
                ))
                .map_err(|err| format!("cannot encode AVIF: {err}"))?;
            out = encoded.avif_file;
        }
        (VariantFormat::Original, ImageFormat::Jpeg) => {
            image
                .to_rgb8()
                .write_with_encoder(JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY))
                .map_err(|err| format!("cannot encode JPEG: {err}"))?;
        }
        (VariantFormat::Original, _) => {
            let encoder =
                PngEncoder::new_with_quality(&mut out, CompressionType::Best, PngFilter::Adaptive);
            image
                .write_with_encoder(encoder)
                .map_err(|err| format!("cannot encode PNG: {err}"))?;
        }
    }
    Ok(out)
}

/// Writes a variant to the cache; failing only means making it again.
fn store(path: &PathBuf, data: &[u8]) {
    let temp = path.with_extension(format!("tmp{}", std::process::id()));
    let written = path
        .parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::write(&temp, data))
        .and_then(|()| fs::rename(&temp, path));
    if written.is_err() {
        let _ = fs::remove_file(&temp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heights_keep_the_aspect_ratio() {
        assert_eq!(scaled_height(1000, 500, 480), 240);
        assert_eq!(scaled_height(3, 2, 1), 1);
        assert_eq!(scaled_height(1000, 1, 10), 1);
    }
}
