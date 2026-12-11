//! Native show rules for the HTML target, and for the paged target where
//! Typst has none (the `html` module).
//!
//! Realization groups inline content into paragraphs, but only a few element
//! types keep a paragraph going (text, spaces, boxes, ...). Every other element
//! interrupts it. `typst-html` avoids this by turning `strong`, `emph`, `link`
//! and friends into its own HTML elements first. We don't use `typst-html`, so
//! instead each inline-level semantic element is wrapped in a `box` carrying a
//! reserved label. A box keeps the paragraph going, and realization never
//! looks inside a box, so the element reaches the converter untouched (with
//! user show rules already applied). Block-level variants are wrapped in a
//! `block` with another reserved label for the same reason: returning the
//! element itself from its own native rule would make realization loop.

use typst_html::{FrameElem, HtmlElem};
use typst_library::foundations::{
    Content, Label, NativeElement, NativeRuleMap, StyleChain, Target,
};
use typst_library::layout::{BlockBody, BlockElem, BoxElem, HideElem};
use typst_library::math::EquationElem;
use typst_library::model::{
    CiteGroup, CslLightElem, DirectLinkElem, EmphElem, FootnoteElem, LinkElem, QuoteElem, RefElem,
    StrongElem,
};
use typst_library::pdf::AttachElem;
use typst_library::text::{
    HighlightElem, OverlineElem, RawElem, SmallcapsElem, StrikeElem, SubElem, SuperElem,
    UnderlineElem,
};
use typst_utils::PicoStr;

/// Label of the box wrapping an inline-level element. Reserved for typeset.
const INLINE_LABEL: &str = "typeset-inline";
/// Label of the block wrapping a block-level element. Reserved for typeset.
const BLOCK_LABEL: &str = "typeset-block";

fn label(name: &str) -> Label {
    Label::new(PicoStr::intern(name)).expect("label name is not empty")
}

fn inline(content: Content) -> Content {
    BoxElem::new()
        .with_body(Some(content))
        .pack()
        .labelled(label(INLINE_LABEL))
}

fn block(content: Content) -> Content {
    BlockElem::new()
        .with_body(Some(BlockBody::Content(content)))
        .pack()
        .labelled(label(BLOCK_LABEL))
}

/// Registers our native rules for the HTML target.
pub(crate) fn register(rules: &mut NativeRuleMap) {
    use Target::{Html, Paged};

    rules.register::<StrongElem>(Html, |elem, _, _| Ok(inline(elem.clone().pack())));
    rules.register::<EmphElem>(Html, |elem, _, _| Ok(inline(elem.clone().pack())));
    rules.register::<LinkElem>(Html, |elem, _, _| Ok(inline(elem.clone().pack())));
    rules.register::<DirectLinkElem>(Html, |elem, _, _| Ok(inline(elem.clone().pack())));
    rules.register::<SubElem>(Html, |elem, _, _| Ok(inline(elem.clone().pack())));
    rules.register::<SuperElem>(Html, |elem, _, _| Ok(inline(elem.clone().pack())));
    rules.register::<UnderlineElem>(Html, |elem, _, _| Ok(inline(elem.clone().pack())));
    rules.register::<OverlineElem>(Html, |elem, _, _| Ok(inline(elem.clone().pack())));
    rules.register::<StrikeElem>(Html, |elem, _, _| Ok(inline(elem.clone().pack())));
    rules.register::<HighlightElem>(Html, |elem, _, _| Ok(inline(elem.clone().pack())));
    rules.register::<SmallcapsElem>(Html, |elem, _, _| Ok(inline(elem.clone().pack())));
    // A reference turns into a link, or into a citation that realization
    // then groups with neighbouring ones, like in `typst-html`.
    rules.register::<RefElem>(Html, |elem, engine, styles| elem.realize(engine, styles));
    rules.register::<CiteGroup>(Html, |elem, _, _| Ok(inline(elem.clone().pack())));
    rules.register::<FootnoteElem>(Html, |elem, _, _| Ok(inline(elem.clone().pack())));
    rules.register::<CslLightElem>(Html, |elem, _, _| Ok(inline(elem.clone().pack())));

    // Nothing on a web page: hidden content (Typst keeps only its space) and
    // files attached to the PDF. As empty content they do not end the
    // paragraph around them, like an element without a rule would.
    rules.register::<HideElem>(Html, |_, _, _| Ok(Content::empty()));
    rules.register::<AttachElem>(Html, |_, _, _| Ok(Content::empty()));

    // Elements of the `html` module, laid out for the PDF, the Open Graph
    // image, SVG and equations: their content, like the page shows it,
    // instead of nothing and a warning. Script and style text and void
    // elements show nothing.
    rules.register::<HtmlElem>(Paged, |elem, _, styles| {
        let tag = elem.tag.resolve();
        Ok(match elem.body.get_cloned(styles) {
            Some(body) if !matches!(tag.as_str(), "script" | "style") => body,
            _ => Content::empty(),
        })
    });
    rules.register::<FrameElem>(Paged, |elem, _, _| Ok(elem.body.clone()));

    // Elements that are inline or block depending on a field.
    rules.register::<RawElem>(Html, |elem, _, styles| {
        let content = elem.clone().pack();
        Ok(if elem.block.get(styles) {
            block(content)
        } else {
            inline(content)
        })
    });
    rules.register::<EquationElem>(Html, |elem, _, styles| {
        let content = elem.clone().pack();
        Ok(if elem.block.get(styles) {
            block(content)
        } else {
            inline(content)
        })
    });
    rules.register::<QuoteElem>(Html, |elem, _, styles| {
        let content = elem.clone().pack();
        Ok(if elem.block.get(styles) {
            block(content)
        } else {
            inline(content)
        })
    });
}

/// If `content` is a wrapper created by our rules, returns the wrapped element.
pub(crate) fn unwrap<'a>(content: &'a Content, styles: StyleChain<'a>) -> Option<&'a Content> {
    let name = content.label()?.resolve();
    if name.as_str() == INLINE_LABEL {
        content
            .to_packed::<BoxElem>()?
            .body
            .get_ref(styles)
            .as_ref()
    } else if name.as_str() == BLOCK_LABEL {
        match content
            .to_packed::<BlockElem>()?
            .body
            .get_ref(styles)
            .as_ref()?
        {
            BlockBody::Content(inner) => Some(inner),
            _ => None,
        }
    } else {
        None
    }
}
