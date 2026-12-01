//! Conversion of realized content to the HTML DOM.
//!
//! Realization (with our routine table) leaves semantic elements in place.
//! This module walks the realized items, feeds introspection tags to the
//! introspector builder and turns each element into DOM nodes. Element bodies
//! are realized lazily, one level at a time, exactly like `typst-html` does.

use tfw_html::{Element, Node};
use typst_library::diag::{SourceResult, warning};
use typst_library::engine::Engine;
use typst_library::foundations::{Content, StyleChain};
use typst_library::introspection::{ElementIntrospectorBuilder, Locator, SplitLocator, TagElem};
use typst_library::model::{DocumentInfo, EmphElem, ParElem, StrongElem};
use typst_library::routines::{Arenas, FragmentKind, Pair, RealizationKind};
use typst_library::text::{SpaceElem, TextElem};

use crate::engine::WebDocument;

/// Converts a whole document.
pub(crate) fn document(
    engine: &mut Engine<'_>,
    content: &Content,
    styles: StyleChain<'_>,
) -> SourceResult<WebDocument> {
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
    };
    let nodes = converter.pairs(&mut locator, &pairs)?;
    Ok(WebDocument::new(nodes, converter.introspector.finalize()))
}

/// How a nested body is realized.
#[derive(Clone, Copy)]
enum Mode {
    /// Contents of a paragraph.
    Par,
    /// Contents of any other element; stays inline if it is fully inline.
    Fragment,
}

struct Converter<'a, 'e> {
    engine: &'a mut Engine<'e>,
    introspector: ElementIntrospectorBuilder<()>,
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
    fn body(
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
        self.pairs(&mut locator, &pairs)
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
        self.element(locator, content, styles, out)
    }

    fn element(
        &mut self,
        locator: &mut SplitLocator<'_>,
        content: &Content,
        styles: StyleChain<'_>,
        out: &mut Vec<Node>,
    ) -> SourceResult<()> {
        if let Some(elem) = content.to_packed::<TextElem>() {
            push_text(out, &elem.text);
        } else if content.is::<SpaceElem>() {
            push_text(out, " ");
        } else if let Some(elem) = content.to_packed::<ParElem>() {
            let children = self.body(locator.next(&elem.span()), &elem.body, styles, Mode::Par)?;
            out.push(Element::new("p").children(children).into());
        } else if let Some(elem) = content.to_packed::<StrongElem>() {
            let children = self.body(
                locator.next(&elem.span()),
                &elem.body,
                styles,
                Mode::Fragment,
            )?;
            out.push(Element::new("strong").children(children).into());
        } else if let Some(elem) = content.to_packed::<EmphElem>() {
            let children = self.body(
                locator.next(&elem.span()),
                &elem.body,
                styles,
                Mode::Fragment,
            )?;
            out.push(Element::new("em").children(children).into());
        } else {
            self.engine.sink.warn(warning!(
                content.span(),
                "{} is not supported in HTML output yet and was left out",
                content.elem().name()
            ));
        }
        Ok(())
    }
}

/// Appends text, merging it with a preceding text node.
fn push_text(out: &mut Vec<Node>, text: &str) {
    if let Some(Node::Text(last)) = out.last_mut() {
        last.push_str(text);
    } else {
        out.push(Node::Text(text.to_owned()));
    }
}
