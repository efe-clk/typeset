//! Our compilation output type and the compile loop.
//!
//! Mirrors `typst::compile` from the facade crate, which we don't use, with
//! [`WebDocument`] as the output: evaluate the main file once, then realize
//! and convert repeatedly until all introspections (counters, queries, ...)
//! stabilize.

use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::path::Path;
use std::str::FromStr;

use comemo::{Track, Tracked};
use ecow::{EcoString, EcoVec, eco_vec};
use typst_library::World;
use typst_library::diag::{SourceDiagnostic, SourceResult, StrResult, Warned};
use typst_library::engine::{Engine, Route, Sink, Traced};
use typst_library::foundations::{
    Content, Label, Output, Selector, StyleChain, Styles, Target, TargetElem,
};
use typst_library::introspection::{
    DocumentPosition, ElementIntrospector, EmptyIntrospector, Introspector, Location, MAX_ITERS,
};
use typst_library::model::Numbering;
use typst_library::text::{Lang, Region, TextElem};
use typst_syntax::{Span, VirtualPath};
use typst_utils::Protected;

use crate::diag::{self, Compiled, Diagnostic, Page};
use crate::guard::catch_panic;
use crate::island::Island;
use crate::world::{Environment, MathOutput, PageWorld, SiteData};

impl Environment {
    /// Compiles one page. `path` is relative to the project root (or absolute
    /// inside it).
    pub fn compile_page(&self, path: &Path) -> Compiled {
        self.compile_page_with(path, &SiteData::default())
    }

    /// Compiles one page with the data of its site, for `@typeset/web`. A crash
    /// in Typst or typeset becomes an error of the page.
    pub fn compile_page_with(&self, path: &Path, data: &SiteData) -> Compiled {
        self.compile_part(path, data, false)
    }

    /// The frontmatter of a page that does not compile as a whole, because
    /// it needs site data that is not there yet: compiles the page only up to
    /// the end of its frontmatter.
    pub fn compile_frontmatter(
        &self,
        path: &Path,
        data: &SiteData,
    ) -> Option<serde_json::Map<String, serde_json::Value>> {
        let page = self.compile_part(path, data, true).output.ok()?;
        Some(page.frontmatter)
    }

    /// Compiles a page, or with `head` only up to the end of its frontmatter.
    fn compile_part(&self, path: &Path, data: &SiteData, head: bool) -> Compiled {
        let what = format!("while compiling `{}`", path.display());
        catch_panic(&what, || self.compile_page_unguarded(path, data, head)).unwrap_or_else(
            |error| Compiled {
                output: Err(vec![*error]),
                warnings: Vec::new(),
                read_index: false,
                dependencies: Vec::new(),
                read_site: false,
                used_today: false,
            },
        )
    }

    fn compile_page_unguarded(&self, path: &Path, data: &SiteData, head: bool) -> Compiled {
        let world = PageWorld::new(self, path, data);
        let world = if head {
            world.and_then(PageWorld::only_head)
        } else {
            world
        };
        let Some(world) = world else {
            return Compiled {
                output: Err(vec![Diagnostic::error(format!(
                    "`{}` is not inside the project root",
                    path.display()
                ))]),
                warnings: Vec::new(),
                read_index: false,
                dependencies: Vec::new(),
                read_site: false,
                used_today: false,
            };
        };
        let lang = data.lang.as_deref();
        let Warned { output, warnings } =
            match self.math() {
                MathOutput::MathMl => compile::<true>(&world, lang)
                    .map(|r| r.map(|document| document.into_page(&world))),
                MathOutput::Svg => compile::<false>(&world, lang)
                    .map(|r| r.map(|document| document.into_page(&world))),
            };
        let dependencies = if output.is_ok() {
            world.dependencies()
        } else {
            Vec::new()
        };
        Compiled {
            output: output.map_err(|errors| diag::convert(&world, errors)),
            warnings: diag::convert(&world, warnings),
            read_index: world.read_index(),
            dependencies,
            read_site: world.read_site(),
            used_today: world.used_today(),
        }
    }
}

/// The result of converting a Typst document to HTML. With `MATHML`,
/// equations become MathML (SVG where MathML cannot show them); without it,
/// always SVG.
pub(crate) struct WebDocument<const MATHML: bool> {
    pub(crate) nodes: Vec<typeset_html::Node>,
    pub(crate) assets: Vec<diag::Asset>,
    pub(crate) frontmatter: serde_json::Map<String, serde_json::Value>,
    /// The `id` of each linkable location, for internal links.
    anchors: HashMap<Location, EcoString>,
    introspector: ElementIntrospector<()>,
    /// The `island()` calls, each with where it is.
    islands: Vec<(Island, Span)>,
}

impl<const MATHML: bool> WebDocument<MATHML> {
    /// The page: the HTML, its files and its frontmatter.
    fn into_page(self, world: &dyn World) -> Page {
        Page {
            // Block content Typst allowed inside a line of text.
            body: typeset_html::repair_nesting(self.nodes),
            assets: self.assets,
            frontmatter: self.frontmatter,
            islands: self
                .islands
                .into_iter()
                .map(|(island, span)| Island {
                    location: diag::locate(world, span.into()),
                    ..island
                })
                .collect(),
        }
    }

    pub(crate) fn new(
        nodes: Vec<typeset_html::Node>,
        assets: Vec<diag::Asset>,
        anchors: HashMap<Location, EcoString>,
        introspector: ElementIntrospector<()>,
        islands: Vec<(Island, Span)>,
    ) -> Self {
        Self {
            nodes,
            assets,
            frontmatter: serde_json::Map::new(),
            anchors,
            introspector,
            islands,
        }
    }
}

impl<const MATHML: bool> Output for WebDocument<MATHML> {
    fn target() -> Target {
        Target::Html
    }

    fn create(
        engine: &mut Engine<'_>,
        content: &Content,
        styles: StyleChain<'_>,
    ) -> SourceResult<Self> {
        crate::convert::document(engine, content, styles, MATHML)
    }

    fn introspector(&self) -> &dyn Introspector {
        self
    }
}

/// Compiles the world's main file. `lang`, a language code like `tr` or
/// `en-US`, is the default of `text.lang` and `text.region`, so that quotes
/// and other language rules follow the page's language.
pub(crate) fn compile<const MATHML: bool>(
    world: &dyn World,
    lang: Option<&str>,
) -> Warned<SourceResult<WebDocument<MATHML>>> {
    let mut sink = Sink::new();
    let output = compile_impl::<WebDocument<MATHML>>(
        world.track(),
        Traced::default().track(),
        &mut sink,
        &language_styles(lang),
    )
    .and_then(|mut document| {
        document.frontmatter = crate::frontmatter::read(world, &document)?;
        Ok(document)
    })
    .map_err(deduplicate);
    Warned {
        output,
        warnings: deduplicate(sink.warnings()),
    }
}

/// `text.lang` and `text.region` for a language code; parts Typst does not
/// know (a script like `Latn`) are left out.
pub(crate) fn language_styles(lang: Option<&str>) -> Styles {
    let mut styles = Vec::new();
    let mut parts = lang.unwrap_or_default().split('-');
    if let Some(Ok(lang)) = parts.next().map(Lang::from_str) {
        styles.push(TextElem::lang.set(lang).wrap());
        if let Some(region) = parts
            .filter(|part| part.len() == 2 && part.chars().all(|c| c.is_ascii_alphabetic()))
            .find_map(|part| Region::from_str(part).ok())
        {
            styles.push(TextElem::region.set(Some(region)).wrap());
        }
    }
    styles.into_iter().collect()
}

/// Evaluates the main file and turns it into a `D` (HTML or pages) until
/// all introspections stabilize. `extra` are styles on top of the target's
/// (the language, a default page size).
pub(crate) fn compile_impl<D: Output>(
    world: Tracked<'_, dyn World + '_>,
    traced: Tracked<'_, Traced>,
    sink: &mut Sink,
    extra: &Styles,
) -> SourceResult<D> {
    let library = world.library();
    let base = StyleChain::new(&library.styles);
    let target = TargetElem::target.set(D::target()).wrap();
    let styles = base.chain(&target);
    let styles = styles.chain(extra);
    let empty = EmptyIntrospector;

    let main = world.main();
    let main = world.source(main).map_err(|err| {
        eco_vec![SourceDiagnostic::error(
            Span::detached(),
            EcoString::from(err)
        )]
    })?;

    let content = typst_eval::eval(
        world,
        library,
        traced,
        sink.track_mut(),
        Route::default().track(),
        &main,
    )?
    .content();

    // A route below the root, as in Typst's HTML export: a root route never
    // reaches a depth limit, so content that contains itself through a show
    // rule would overflow the stack instead of ending in an error.
    let root = Route::default();
    let mut history: Vec<D> = Vec::with_capacity(MAX_ITERS - 1);
    let document = loop {
        let introspector: &dyn Introspector =
            history.last().map_or(&empty, |doc| doc.introspector());
        let constraint = comemo::Constraint::new();
        let mut subsink = Sink::new();
        let mut engine = Engine {
            library,
            world,
            introspector: Protected::new(introspector.track_with(&constraint)),
            traced,
            sink: subsink.track_mut(),
            route: Route::extend(root.track()).unnested(),
        };

        let document = D::create(&mut engine, &content, styles)?;

        if constraint.validate(document.introspector()) {
            sink.extend_from_sink(subsink);
            break document;
        }

        if history.len() == MAX_ITERS - 1 {
            // Did not converge: explain which introspections kept changing.
            let mut introspectors = [&empty as &dyn Introspector; MAX_ITERS + 1];
            for (slot, doc) in introspectors[1..].iter_mut().zip(&history) {
                *slot = doc.introspector();
            }
            introspectors[MAX_ITERS] = document.introspector();
            let warnings = typst_library::introspection::analyze(
                world,
                introspectors,
                subsink.introspections(),
            );
            sink.extend_from_sink(subsink);
            for warning in warnings {
                sink.warn(warning);
            }
            break document;
        }

        history.push(document);
    };

    // Errors in show rules are delayed until the end.
    let delayed = sink.delayed();
    if !delayed.is_empty() {
        return Err(delayed);
    }

    Ok(document)
}

/// Removes duplicate diagnostics (same span and message).
fn deduplicate(mut diags: EcoVec<SourceDiagnostic>) -> EcoVec<SourceDiagnostic> {
    let mut seen = std::collections::HashSet::new();
    diags.retain(|d| seen.insert(typst_utils::hash128(&(&d.span, &d.message))));
    diags
}

impl<const MATHML: bool> Introspector for WebDocument<MATHML> {
    fn query(&self, selector: &Selector) -> EcoVec<Content> {
        self.introspector.query(selector)
    }

    fn query_first(&self, selector: &Selector) -> Option<Content> {
        self.introspector.query_first(selector)
    }

    fn query_unique(&self, selector: &Selector) -> StrResult<Content> {
        self.introspector.query_unique(selector)
    }

    fn query_label(&self, label: Label) -> StrResult<&Content> {
        self.introspector.query_label(label)
    }

    fn query_labelled(&self) -> EcoVec<Content> {
        self.introspector.query_labelled()
    }

    fn query_count_before(&self, selector: &Selector, end: Location) -> usize {
        self.introspector.query_count_before(selector, end)
    }

    fn label_count(&self, label: Label) -> usize {
        self.introspector.label_count(label)
    }

    fn locator(&self, key: u128, base: Location) -> Option<Location> {
        self.introspector.locator(key, base)
    }

    fn pages(&self, _: Location) -> Option<NonZeroUsize> {
        None
    }

    fn page(&self, _: Location) -> Option<NonZeroUsize> {
        None
    }

    fn position(&self, _: Location) -> Option<DocumentPosition> {
        None
    }

    fn page_numbering(&self, _: Location) -> Option<&Numbering> {
        None
    }

    fn page_supplement(&self, _: Location) -> Option<&Content> {
        None
    }

    fn anchor(&self, location: Location) -> Option<&EcoString> {
        self.anchors.get(&location)
    }

    fn document(&self, _: Location) -> Option<Location> {
        None
    }

    fn path(&self, _: Location) -> Option<&VirtualPath> {
        None
    }
}
