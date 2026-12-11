//! Raster images made from Typst files: the Open Graph images of pages.
//!
//! The template is compiled for the paged target with the page's site data
//! (`page()`, `site`, `pages()` of `@typeset/web`), like the page itself. Its
//! first page becomes a PNG at [`PIXELS_PER_POINT`]; by default a page is
//! [`OG_WIDTH`] × [`OG_HEIGHT`] points, so the image is 1200 × 630 pixels.

use std::path::Path;

use comemo::Track;
use typst_library::World;
use typst_library::diag::SourceDiagnostic;
use typst_library::engine::{Sink, Traced};
use typst_library::foundations::{Smart, Styles};
use typst_library::layout::{Abs, PageElem};
use typst_render::RenderOptions;
use typst_utils::Scalar;

use crate::diag::{self, Dependency, Diagnostic};
use crate::engine::{compile_impl, language_styles};
use crate::guard::catch_panic;
use crate::world::{Environment, PageWorld, SiteData};

/// The default page width of an Open Graph template, in points.
pub const OG_WIDTH: f64 = 600.0;
/// The default page height of an Open Graph template, in points.
pub const OG_HEIGHT: f64 = 315.0;
/// Pixels per point of the rendered image.
pub const PIXELS_PER_POINT: f64 = 2.0;

/// The outcome of making a file from Typst: an image or a PDF.
#[derive(Debug)]
pub struct Rendered {
    /// The file, or the errors that prevented it.
    pub output: Result<Vec<u8>, Vec<Diagnostic>>,
    /// Warnings, also present when rendering failed.
    pub warnings: Vec<Diagnostic>,
    /// The files the template read (not the built-in one's); only filled
    /// when rendering succeeded.
    pub dependencies: Vec<Dependency>,
    /// Whether the template read the site settings (`site`).
    pub read_site: bool,
    /// Whether it read the site's pages (`pages()`, `collection()`, ...).
    /// `page()` is not counted: the page's own data is part of the input.
    pub read_index: bool,
    /// Whether it asked for the current date.
    pub used_today: bool,
}

impl Rendered {
    /// The outcome of a crash, turned into `error`.
    pub(crate) fn crashed(error: Diagnostic) -> Self {
        Self {
            output: Err(vec![error]),
            warnings: Vec::new(),
            dependencies: Vec::new(),
            read_site: false,
            read_index: false,
            used_today: false,
        }
    }
}

impl Environment {
    /// Renders the Open Graph image of a page from `template` (relative to
    /// the project root), or from the built-in template if `None`.
    pub fn render_og_image(&self, template: Option<&Path>, data: &SiteData) -> Rendered {
        catch_panic("while making an Open Graph image", || {
            self.render_og_image_unguarded(template, data)
        })
        .unwrap_or_else(|error| Rendered::crashed(*error))
    }

    fn render_og_image_unguarded(&self, template: Option<&Path>, data: &SiteData) -> Rendered {
        let world = match template {
            Some(path) => match PageWorld::new(self, path, data) {
                Some(world) => world,
                None => {
                    return Rendered {
                        output: Err(vec![Diagnostic::error(format!(
                            "`{}` is not inside the project root",
                            path.display()
                        ))]),
                        warnings: Vec::new(),
                        dependencies: Vec::new(),
                        read_site: false,
                        read_index: false,
                        used_today: false,
                    };
                }
            },
            None => PageWorld::built_in(self, "og.typ", data),
        };
        let mut sink = Sink::new();
        let mut styles: Vec<_> = language_styles(data.lang.as_deref()).into_iter().collect();
        styles.push(
            PageElem::width
                .set(Smart::Custom(Abs::pt(OG_WIDTH).into()))
                .wrap(),
        );
        styles.push(
            PageElem::height
                .set(Smart::Custom(Abs::pt(OG_HEIGHT).into()))
                .wrap(),
        );
        let styles: Styles = styles.into_iter().collect();
        let output = compile_impl::<typst_layout::PagedDocument>(
            (&world as &dyn World).track(),
            Traced::default().track(),
            &mut sink,
            &styles,
        );
        let mut warnings: Vec<SourceDiagnostic> = sink.warnings().into_iter().collect();
        warnings.extend(world.old_namespace_warnings());
        let output = output.and_then(|document| {
            let pages = document.pages();
            if pages.len() > 1 {
                warnings.push(SourceDiagnostic::warning(
                    typst_syntax::Span::detached(),
                    format!(
                        "the Open Graph template made {} pages; only the first is used",
                        pages.len()
                    ),
                ));
            }
            let options = RenderOptions {
                pixel_per_pt: Scalar::new(PIXELS_PER_POINT),
                render_bleed: false,
            };
            let first = pages.first().ok_or_else(|| {
                ecow::eco_vec![SourceDiagnostic::error(
                    typst_syntax::Span::detached(),
                    "the Open Graph template made no page",
                )]
            })?;
            let pixmap = typst_render::render(first, &options);
            pixmap.encode_png().map_err(|err| {
                ecow::eco_vec![SourceDiagnostic::error(
                    typst_syntax::Span::detached(),
                    format!("cannot encode the PNG: {err}"),
                )]
            })
        });
        let dependencies = if output.is_ok() {
            world.dependencies()
        } else {
            Vec::new()
        };
        Rendered {
            output: output.map_err(|errors| diag::convert(&world, errors)),
            warnings: diag::convert(&world, warnings),
            dependencies,
            read_site: world.read_site(),
            read_index: world.read_pages(),
            used_today: world.used_today(),
        }
    }
}
