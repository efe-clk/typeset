//! Images and figures.

use std::sync::Arc;

use typeset_html::{Element, Node};
use typst_library::diag::{SourceResult, warning};
use typst_library::foundations::{Packed, StyleChain};
use typst_library::introspection::SplitLocator;
use typst_library::layout::OuterVAlignment;
use typst_library::loading::LoadSource;
use typst_library::model::{FigureElem, ParbreakElem};
use typst_library::visualize::{
    ExchangeFormat, ImageElem, ImageFormat, RasterFormat, VectorFormat,
};
use typst_svg::WebImage;
use typst_syntax::VirtualRoot;

use super::{Converter, Mode};
use crate::diag::Asset;

/// The warning about an image without `alt`; its place is the call that
/// shows the image.
pub const MISSING_ALT: &str = "image has no alternative text";

impl Converter<'_, '_> {
    /// `<img>` referring to the image as an asset.
    pub(super) fn image(
        &mut self,
        elem: &Packed<ImageElem>,
        styles: StyleChain<'_>,
    ) -> SourceResult<Element> {
        let span = elem.span();
        let image = elem.decode(self.engine, styles)?;
        // Browsers show these formats as they are; PDF pages become SVG and
        // raw pixel data PNG, both as generated files.
        let converted = match image.format() {
            ImageFormat::Raster(RasterFormat::Exchange(_))
            | ImageFormat::Vector(VectorFormat::Svg) => None,
            ImageFormat::Raster(RasterFormat::Pixel(_))
            | ImageFormat::Vector(VectorFormat::Pdf) => Some(WebImage::new(&image)),
        };

        let loaded = &elem.source.derived;
        let (src, data) = match (&converted, loaded.source.v) {
            (Some(web), _) => (
                generated(&web.data, web.format.extension()),
                web.data.as_slice(),
            ),
            (None, LoadSource::Path(id)) => (
                match id.root() {
                    VirtualRoot::Project => id.vpath().get_with_slash().to_owned(),
                    VirtualRoot::Package(spec) => format!(
                        "/_typeset/packages/{}/{}/{}{}",
                        spec.namespace,
                        spec.name,
                        spec.version,
                        id.vpath().get_with_slash()
                    ),
                },
                loaded.data.as_slice(),
            ),
            (None, LoadSource::Bytes) => (
                generated(&loaded.data, extension(image.format())),
                loaded.data.as_slice(),
            ),
        };
        if !self.assets.iter().any(|asset| asset.src == src) {
            self.assets.push(Asset {
                src: src.clone(),
                data: Arc::from(data),
            });
        }

        let mut img = Element::new("img").attr("src", src);
        match elem.alt.get_ref(styles) {
            Some(alt) => img = img.attr("alt", alt.as_str()),
            None => self.engine.sink.warn(warning!(
                span,
                "{MISSING_ALT}";
                hint: "describe it for screen readers: `image(\"...\", alt: \"...\")`"
            )),
        }
        // Intrinsic size, so browsers reserve space before loading (no layout shift).
        let round = |v: f64| (v.round() as i64).to_string();
        Ok(img
            .attr("width", round(image.width()))
            .attr("height", round(image.height()))
            .attr("loading", "lazy")
            .attr("decoding", "async"))
    }

    pub(super) fn figure(
        &mut self,
        locator: &mut SplitLocator<'_>,
        elem: &Packed<FigureElem>,
        styles: StyleChain<'_>,
    ) -> SourceResult<Element> {
        // Inline body content becomes a paragraph, like in `typst-html`.
        let body = elem.body.clone() + ParbreakElem::shared().clone();
        let mut children =
            self.block_children(locator.next(&elem.span()), &body, styles, Mode::Fragment)?;

        if let Some(caption) = elem.caption.get_ref(styles) {
            let text = caption.realize(self.engine, styles)?;
            let caption_nodes =
                self.block_children(locator.next(&caption.span()), &text, styles, Mode::Fragment)?;
            let figcaption: Node = Element::new("figcaption").children(caption_nodes).into();
            match caption.position.get(styles) {
                OuterVAlignment::Top => children.insert(0, figcaption),
                OuterVAlignment::Bottom => children.push(figcaption),
            }
        }
        let mut figure = Element::new("figure");
        if let Some(location) = elem.location() {
            self.figures += 1;
            let base = match elem.label() {
                Some(label) => label.resolve().as_str().to_owned(),
                None => format!("figure-{}", self.figures),
            };
            figure = figure.attr("id", self.anchor(location, &base));
        }
        Ok(figure.children(children))
    }
}

/// The path of a file made from data in the document.
fn generated(data: &[u8], extension: &str) -> String {
    format!(
        "/_typeset/generated/{:016x}.{extension}",
        typst_utils::hash128(data) as u64
    )
}

/// The file extension of a format browsers show as it is.
fn extension(format: ImageFormat) -> &'static str {
    match format {
        ImageFormat::Raster(RasterFormat::Exchange(format)) => match format {
            ExchangeFormat::Png => "png",
            ExchangeFormat::Jpg => "jpg",
            ExchangeFormat::Gif => "gif",
            ExchangeFormat::Webp => "webp",
        },
        _ => "svg",
    }
}
