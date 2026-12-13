//! Conversion of realized content to the HTML DOM.
//!
//! Realization (with our routine table) leaves semantic elements in place.
//! This module walks the realized items, feeds introspection tags to the
//! introspector builder and turns each element into DOM nodes. Element bodies
//! are realized lazily, one level at a time, like `typst-html` does.
//!
//! - `inline.rs`: text and inline-level elements
//! - `biblio.rs`: citations and bibliographies
//! - `block.rs`: block-level elements
//! - `coverage.rs`: how every standard library element is handled (a test)
//! - `mathml.rs`: equations as MathML
//! - `media.rs`: images and figures
//! - `refs.rs`: anchors, internal links, footnotes, outlines
//! - `style.rs`: text styles (bold, italic, colour, size, font, language)
//! - `svg.rs`: the SVG fallback for math and drawings
//! - `table.rs`: tables

mod biblio;
mod block;
#[cfg(test)]
mod coverage;
mod html;
mod inline;
mod marks;

pub use marks::{DATA_ID_PREFIX, SCRIPT_ATTR, script_json};
mod mathml;
mod media;
pub use media::MISSING_ALT;
mod refs;
mod style;
mod svg;
mod table;

use std::collections::{HashMap, HashSet};

use ecow::EcoString;
use typeset_html::Node;
use typst_library::diag::{SourceResult, bail};
use typst_library::engine::Engine;
use typst_library::foundations::{Content, ShowSet, StyleChain, Styles};
use typst_library::introspection::{
    ElementIntrospectorBuilder, Location, Locator, SplitLocator, TagElem,
};
use typst_library::model::DocumentInfo;
use typst_library::routines::{Arenas, FragmentKind, Pair, RealizationKind};
use typst_library::text::SmartQuoter;
use typst_syntax::Span;

use crate::engine::WebDocument;
use crate::island::Island;

/// Converts a whole document.
pub(crate) fn document<const MATHML: bool>(
    engine: &mut Engine<'_>,
    content: &Content,
    styles: StyleChain<'_>,
    mathml: bool,
) -> SourceResult<WebDocument<MATHML>> {
    // Mark the external styles as "outside" so that document-level set rules
    // are valid, like `typst-html` does.
    let styles = styles.to_map().outside();
    let styles = StyleChain::new(&styles);

    let mut locator = Locator::root().split();
    let arenas = Arenas::default();
    let mut info = DocumentInfo::default();
    info.populate(styles);
    let pairs = (engine.library.routines.realize)(
        RealizationKind::Document { info: &mut info },
        engine,
        &mut locator,
        &arenas,
        content,
        styles,
    )?;

    let mut converter = Converter {
        engine,
        introspector: ElementIntrospectorBuilder::new(),
        quoter: SmartQuoter::new(),
        last_char: None,
        assets: Vec::new(),
        anchors: HashMap::new(),
        used_ids: HashMap::new(),
        footnotes: HashMap::new(),
        figures: 0,
        citations: 0,
        inline: false,
        mathml,
        depth: 0,
        too_deep: false,
        in_outline: false,
        root: styles.to_map(),
        builtins: Vec::new(),
        bases: vec![style::TextBase::new(styles)],
        data_names: HashSet::new(),
        islands: Vec::new(),
    };
    let mut nodes = converter.pairs(&mut locator, &pairs)?;
    if let Some(section) = converter.footnote_section(&mut locator, styles)? {
        nodes.push(section.into());
    }
    svg::dedup_definitions(&mut nodes, &mut HashSet::new());
    Ok(WebDocument::new(
        nodes,
        converter.assets,
        converter.anchors,
        converter.introspector.finalize(),
        converter.islands,
    ))
}

/// How a nested body is realized.
#[derive(Clone, Copy)]
enum Mode {
    /// Contents of a paragraph.
    Par,
    /// Contents of any other element; stays inline if it is fully inline.
    Fragment,
}

/// The most bodies converted inside each other, like Typst's HTML export.
const MAX_DEPTH: usize = 72;

struct Converter<'a, 'e> {
    engine: &'a mut Engine<'e>,
    introspector: ElementIntrospectorBuilder<()>,
    /// Smart quote state of the current block.
    quoter: SmartQuoter,
    /// The last character of text output so far in the current block; decides
    /// between opening and closing smart quotes.
    last_char: Option<char>,
    /// Files referred to by the output, each once.
    assets: Vec<crate::diag::Asset>,
    /// The `id` assigned to each linkable location.
    anchors: HashMap<Location, EcoString>,
    /// All ids on the page, to keep them unique, each with the next number
    /// to try when it is wanted again.
    used_ids: HashMap<String, usize>,
    /// Footnote numbers (by order of appearance), for their ids.
    footnotes: HashMap<Location, usize>,
    /// Figures seen so far, for ids of unlabelled figures.
    figures: usize,
    /// Citations seen so far, for their ids.
    citations: usize,
    /// Whether output currently goes into a line of text (a paragraph or a
    /// box) rather than between blocks.
    inline: bool,
    /// Whether equations become MathML (else SVG).
    mathml: bool,
    /// How many bodies are being converted inside each other.
    depth: usize,
    /// Whether [`MAX_DEPTH`] was reached. That error ends the conversion:
    /// going on would hit it again and again.
    too_deep: bool,
    /// Whether an outline is being converted.
    in_outline: bool,
    /// The page's outside styles: text in them needs no markup.
    root: Styles,
    /// Built-in show-set styles of the elements being converted (a heading's
    /// size and weight): the theme's job, so they need no markup either.
    builtins: Vec<Styles>,
    /// The text style that needs no markup, for each entry of `builtins`
    /// and the root.
    bases: Vec<style::TextBase>,
    /// The names of the page's `data()`, each once.
    data_names: HashSet<String>,
    /// The page's `island()` calls, each with where it is.
    islands: Vec<(Island, Span)>,
}

impl Converter<'_, '_> {
    fn pairs(
        &mut self,
        locator: &mut SplitLocator<'_>,
        pairs: &[Pair<'_>],
    ) -> SourceResult<Vec<Node>> {
        let mut out = Vec::new();
        for &(content, styles) in pairs {
            self.item(locator, content, styles, &mut out)?;
        }
        Ok(out)
    }

    /// Realizes `body` one level deep and converts the result.
    fn children(
        &mut self,
        locator: Locator<'_>,
        body: &Content,
        styles: StyleChain<'_>,
        mode: Mode,
    ) -> SourceResult<Vec<Node>> {
        // Content that contains itself (an outline in a heading lists the
        // heading, with the outline in it, ...) must end in an error, not
        // in a stack overflow. Typst's HTML export has the same limit.
        if self.depth >= MAX_DEPTH {
            self.too_deep = true;
            bail!(
                body.span(), "maximum HTML depth exceeded";
                hint: "try to reduce the amount of nesting of your HTML";
                hint: "maybe content contains itself, like an outline in a heading"
            );
        }
        self.depth += 1;
        let result = self.children_unchecked(locator, body, styles, mode);
        self.depth -= 1;
        result
    }

    fn children_unchecked(
        &mut self,
        locator: Locator<'_>,
        body: &Content,
        styles: StyleChain<'_>,
        mode: Mode,
    ) -> SourceResult<Vec<Node>> {
        let mut locator = locator.split();
        let arenas = Arenas::default();
        let mut kind = FragmentKind::Block;
        let kind = match mode {
            Mode::Par => RealizationKind::Par,
            Mode::Fragment => RealizationKind::Fragment { kind: &mut kind },
        };
        let pairs = (self.engine.library.routines.realize)(
            kind,
            self.engine,
            &mut locator,
            &arenas,
            body,
            styles,
        )?;
        let outer = self.inline;
        self.inline |= matches!(mode, Mode::Par);
        let result = self.pairs(&mut locator, &pairs);
        self.inline = outer;
        result
    }

    /// Like [`Self::children`], for a new block: smart quote state starts over.
    fn block_children(
        &mut self,
        locator: Locator<'_>,
        body: &Content,
        styles: StyleChain<'_>,
        mode: Mode,
    ) -> SourceResult<Vec<Node>> {
        self.quoter = SmartQuoter::new();
        self.last_char = None;
        self.children(locator, body, styles, mode)
    }

    fn item(
        &mut self,
        locator: &mut SplitLocator<'_>,
        content: &Content,
        styles: StyleChain<'_>,
        out: &mut Vec<Node>,
    ) -> SourceResult<()> {
        if let Some(tag) = content.to_packed::<TagElem>() {
            self.introspector.discover_tag(&tag.tag, ());
            return Ok(());
        }
        let content = crate::rules::unwrap(content, styles).unwrap_or(content);
        let entered = self.enter(content, styles);
        let start = out.len();
        let result = self
            .inline(locator, content, styles, out)
            .and_then(|handled| {
                if handled || self.html(locator, content, styles, out)? {
                    Ok(true)
                } else {
                    self.block(locator, content, styles, out)
                }
            });
        match result {
            Err(errors) if self.too_deep => return Err(errors),
            Ok(true) => self.label_anchor(content, out, start),
            Ok(false) => {
                if let Err(errors) = self.fallback(locator, content, styles, out) {
                    self.engine.delay::<()>(Err(errors));
                }
            }
            // Like errors in show rules: they may only exist because
            // introspection has not converged yet, so they are reported at
            // the end of compilation only if they persist.
            Err(errors) => self.engine.delay::<()>(Err(errors)),
        }
        if entered {
            self.builtins.pop();
            self.bases.pop();
        }
        Ok(())
    }

    /// Takes the built-in show-set styles of `content` into the text style
    /// that needs no markup. Returns whether there were any (to undo).
    fn enter(&mut self, content: &Content, styles: StyleChain<'_>) -> bool {
        let Some(show_set) = content.with::<dyn ShowSet>() else {
            return false;
        };
        let builtin = show_set.show_set(styles);
        if builtin.is_empty() {
            return false;
        }
        self.builtins.push(builtin);
        // Each element's built-in styles apply inside the ones around it.
        let mut map = self.root.clone();
        for builtin in &self.builtins {
            let mut inner = builtin.clone();
            inner.apply(map);
            map = inner;
        }
        let base = style::TextBase::new(StyleChain::new(&map));
        self.bases.push(base);
        true
    }

    /// Appends text, merging it with a preceding text node.
    fn text(&mut self, out: &mut Vec<Node>, text: &str) {
        let Some(last) = text.chars().next_back() else {
            return;
        };
        self.last_char = Some(last);
        if let Some(Node::Text(prev)) = out.last_mut() {
            prev.push_str(text);
        } else {
            out.push(Node::Text(text.to_owned()));
        }
    }
}
