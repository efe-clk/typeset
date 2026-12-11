//! The SVG fallback: content without an HTML equivalent (math, drawings) is
//! laid out like in Typst's paged export and embedded as inline SVG.

use std::collections::HashSet;

use comemo::Track;
use typeset_html::{AttrName, Element, Node, TagName};
use typst_library::diag::{SourceResult, bail, warning};
use typst_library::foundations::Resolve;
use typst_library::foundations::{
    Content, NativeElement, Packed, Smart, StyleChain, Target, TargetElem,
};
use typst_library::introspection::{
    Counter, CounterUpdateElem, MetadataElem, SplitLocator, StateUpdateElem,
};
use typst_library::layout::{
    Abs, Axes, ColbreakElem, Frame, FrameItem, LayoutElem, Length, MoveElem, PageElem,
    PagebreakElem, Paper, PlaceElem, Point, Rect, Region, Rel, RepeatElem, RotateElem, ScaleElem,
    Size, SkewElem, StackElem, Transform,
};
use typst_library::math::EquationElem;
use typst_library::model::LateLinkResolver;
use typst_library::text::TextElem;
use typst_library::visualize::{
    CircleElem, CurveElem, EllipseElem, LineElem, PolygonElem, RectElem, SquareElem,
};
use typst_utils::Numeric;

use super::{Converter, Mode};

/// The XLink namespace, used by `xlink:href` in Typst's SVGs.
const XLINK: &str = "http://www.w3.org/1999/xlink";

impl Converter<'_, '_> {
    /// Lays out `content` and returns it as an `<svg>` element sized in `em`.
    /// An `inline` SVG is aligned with the surrounding text's baseline.
    ///
    /// `label` is the text alternative for screen readers; without one, the
    /// SVG is hidden from them. Returns `None` if nothing visible was laid
    /// out (e.g. hidden content).
    pub(super) fn svg(
        &mut self,
        locator: &mut SplitLocator<'_>,
        content: &Content,
        styles: StyleChain<'_>,
        label: Option<&str>,
        inline: bool,
    ) -> SourceResult<Option<Element>> {
        let span = content.span();
        let paged = TargetElem::target.set(Target::Paged).wrap();
        let mut frame = (self.engine.library.routines.layout_frame)(
            self.engine,
            content,
            locator.next(&span),
            styles.chain(&paged),
            Region::new(
                Size::new(text_width(styles), Abs::inf()),
                Axes::splat(false),
            ),
        )?;
        if !frame.width().is_finite() || !frame.height().is_finite() {
            bail!(
                span,
                "this content has no finite size and cannot be shown as SVG"
            );
        }
        self.discover_frame(&frame);
        if !is_visible(&frame) {
            return Ok(None);
        }
        // Inline SVGs let strokes overflow like Typst does; a block SVG sits
        // in a scrolling box (`.frame`, `div.math`) that would cut them off.
        if !inline {
            include_strokes(&mut frame);
        }

        let text_size = styles.resolve(TextElem::size);
        // Shift the SVG down by its depth below the baseline, so that inline
        // content (like an equation) sits on the line like text.
        let depth = (frame.height() - frame.baseline()) / text_size;
        let style = if inline && depth.abs() > 1e-6 {
            format!("vertical-align: -{}em;", round(depth))
        } else {
            String::new()
        };
        let introspector = self.engine.introspector.into_raw();
        let resolver = LateLinkResolver::new(None, &*introspector);
        let xml = typst_svg::svg_in_html(
            &frame,
            text_size,
            false,
            None,
            &style,
            &[],
            resolver.track(),
        );

        let mut svg = match parse_svg(&xml) {
            Some(svg) => svg,
            None => bail!(
                span,
                "internal error: Typst produced an SVG that could not be read"
            ),
        };
        match label {
            Some(label) if !label.trim().is_empty() => {
                svg = svg.attr("role", "img").attr("aria-label", label.trim());
            }
            _ => svg = svg.attr("aria-hidden", "true"),
        }
        Ok(Some(svg))
    }

    /// An equation: `<span class="math">` (inline) or `<div class="math">`
    /// (block) around its MathML, or the SVG if MathML is off or cannot show
    /// it. The number of a numbered block equation is
    /// HTML text after the SVG. The text alternative is the `alt` text or the
    /// equation's plain text.
    pub(super) fn equation(
        &mut self,
        locator: &mut SplitLocator<'_>,
        elem: &Packed<EquationElem>,
        styles: StyleChain<'_>,
    ) -> SourceResult<Option<Element>> {
        let label = match elem.alt.get_ref(styles) {
            Some(alt) => alt.to_string(),
            None => elem.body.plain_text().to_string(),
        };
        let block = elem.block.get(styles);
        let mathml = match self.mathml {
            true => self.mathml(elem, styles, block)?,
            false => None,
        };
        let shown = match mathml {
            // MathML is read aloud by itself; an `alt` text replaces that.
            Some(mut math) => {
                if let Some(alt) = elem.alt.get_ref(styles) {
                    math = math.attr("aria-label", alt.to_string());
                }
                math
            }
            None => {
                // Counting happens through introspection, so laying out a copy
                // without numbering only leaves out the drawn number.
                let mut unnumbered = elem.clone();
                unnumbered.numbering.set(None);
                let svg = self.svg(locator, &unnumbered.pack(), styles, Some(&label), !block)?;
                let Some(svg) = svg else {
                    return Ok(None);
                };
                svg
            }
        };
        if !block {
            return Ok(Some(
                Element::new("span").attr("class", "math").child(shown),
            ));
        }

        let mut div = Element::new("div").attr("class", "math").child(shown);
        if let Some(numbering) = elem.numbering.get_ref(styles)
            && let Some(location) = elem.location()
        {
            let span = elem.span();
            let number = Counter::of(EquationElem::ELEM).display_at(
                self.engine,
                location,
                styles,
                numbering,
                span,
            )?;
            let number = self.children(locator.next(&span), &number, styles, Mode::Fragment)?;
            div = div.child(
                Element::new("span")
                    .attr("class", "equation-number")
                    .children(number),
            );
        }
        Ok(Some(div))
    }

    /// The fallback for elements the converter does not handle: SVG, with a
    /// warning unless SVG is the expected output for the element. Between
    /// blocks, the SVG is wrapped in `<div class="frame">`.
    pub(super) fn fallback(
        &mut self,
        locator: &mut SplitLocator<'_>,
        content: &Content,
        styles: StyleChain<'_>,
        out: &mut Vec<Node>,
    ) -> SourceResult<()> {
        // Page and column breaks mean nothing on a web page; metadata and
        // counter and state updates only matter to introspection.
        if content.is::<PagebreakElem>()
            || content.is::<ColbreakElem>()
            || content.is::<MetadataElem>()
            || content.is::<CounterUpdateElem>()
            || content.is::<StateUpdateElem>()
        {
            return Ok(());
        }
        let label = content.plain_text();
        let inline = self.inline;
        if let Some(svg) = self.svg(locator, content, styles, Some(&label), inline)? {
            if inline {
                out.push(svg.into());
            } else {
                out.push(Element::new("div").attr("class", "frame").child(svg).into());
            }
            if !is_drawing(content) {
                self.engine.sink.warn(warning!(
                    content.span(),
                    "{} has no HTML equivalent yet and was included as an SVG image",
                    content.elem().name();
                    hint: "text in the image cannot be selected or found by search engines"
                ));
            }
        }
        Ok(())
    }

    /// Feeds the introspection tags in a laid-out frame to the introspector,
    /// so elements inside it (counters, labels) are known.
    fn discover_frame(&mut self, frame: &Frame) {
        for (_, item) in frame.items() {
            match item {
                FrameItem::Group(group) => self.discover_frame(&group.frame),
                FrameItem::Tag(tag) => self.introspector.discover_tag(tag, ()),
                _ => {}
            }
        }
    }
}

/// The width of the text area of a page, like in Typst's paged layout, so
/// that relative sizes (`line(length: 50%)`) resolve like in the PDF. Content
/// with a natural size is not stretched to it.
fn text_width(styles: StyleChain<'_>) -> Abs {
    let width = styles.resolve(PageElem::width).unwrap_or(Abs::inf());
    let height = styles.resolve(PageElem::height).unwrap_or(Abs::inf());
    let mut size = Size::new(width, height);
    if styles.get(PageElem::flipped) {
        std::mem::swap(&mut size.x, &mut size.y);
    }
    if !size.x.is_finite() {
        return Abs::inf();
    }
    let mut min = size.x.min(size.y);
    if !min.is_finite() {
        min = Paper::A4.width();
    }
    let default = Rel::<Length>::from((2.5 / 21.0) * min);
    let margin = styles
        .get(PageElem::margin)
        .unwrap_or_default()
        .sides
        .map(|side| side.and_then(Smart::custom).unwrap_or(default))
        .resolve(styles)
        .relative_to(size);
    (size.x - margin.left - margin.right).max(Abs::zero())
}

/// Grows `frame` to hold the strokes of its shapes. Typst sizes a shape's
/// frame to its outline, so half of a border lies outside the SVG. The
/// content keeps its place relative to the baseline.
fn include_strokes(frame: &mut Frame) {
    let mut bounds = Rect::from_pos_size(Point::zero(), frame.size());
    stroke_bounds(frame, Transform::identity(), &mut bounds);
    let offset = Point::zero() - bounds.min;
    let size = bounds.size();
    if offset.is_zero() && size == frame.size() {
        return;
    }
    let baseline = frame.baseline();
    frame.set_baseline(baseline);
    frame.translate(offset);
    frame.set_size(size);
}

/// Widens `bounds` by the stroke-inclusive bounding box of every shape in
/// `frame`, placed by `ts`.
fn stroke_bounds(frame: &Frame, ts: Transform, bounds: &mut Rect) {
    for (pos, item) in frame.items() {
        let ts = ts.pre_concat(Transform::translate(pos.x, pos.y));
        match item {
            FrameItem::Group(group) => {
                stroke_bounds(&group.frame, ts.pre_concat(group.transform), bounds)
            }
            FrameItem::Shape(shape, _) if shape.stroke.is_some() => {
                let bbox = shape.bbox(true);
                let corners = [
                    bbox.min,
                    Point::new(bbox.max.x, bbox.min.y),
                    Point::new(bbox.min.x, bbox.max.y),
                    bbox.max,
                ];
                for corner in corners {
                    let point = corner.transform(ts);
                    if point.x.is_finite() && point.y.is_finite() {
                        bounds.min = bounds.min.min(point);
                        bounds.max = bounds.max.max(point);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Whether a frame contains anything visible, as opposed to only
/// introspection tags.
fn is_visible(frame: &Frame) -> bool {
    frame.items().any(|(_, item)| match item {
        FrameItem::Group(group) => is_visible(&group.frame),
        FrameItem::Tag(_) => false,
        _ => true,
    })
}

/// Elements that are drawings or visual layout, for which SVG is the
/// intended output.
fn is_drawing(content: &Content) -> bool {
    content.is::<LineElem>()
        || content.is::<CurveElem>()
        || content.is::<PolygonElem>()
        || content.is::<RectElem>()
        || content.is::<SquareElem>()
        || content.is::<EllipseElem>()
        || content.is::<CircleElem>()
        || content.is::<StackElem>()
        || content.is::<PlaceElem>()
        || content.is::<MoveElem>()
        || content.is::<RotateElem>()
        || content.is::<ScaleElem>()
        || content.is::<SkewElem>()
        || content.is::<RepeatElem>()
        || content.is::<LayoutElem>()
}

/// Rounds an `em` value to a few decimals, enough for sub-pixel accuracy.
fn round(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

/// Removes SVG definitions (glyphs, clip paths, gradients) that an earlier
/// SVG of the page already defines. `typst-svg` names them after a hash of
/// their content, so the same `id` means the same definition, and `<use>`
/// can refer to it in any SVG of the page. Without this, the page would
/// repeat `id`s, which HTML forbids.
pub(crate) fn dedup_definitions(nodes: &mut Vec<Node>, seen: &mut HashSet<String>) {
    for node in nodes.iter_mut() {
        let Node::Element(element) = node else {
            continue;
        };
        if element.tag().as_str() == "defs" {
            element.child_nodes_mut().retain(|child| match child {
                Node::Element(definition) => match definition.get_attr("id") {
                    Some(id) => seen.insert(id.to_owned()),
                    None => true,
                },
                _ => true,
            });
        } else {
            dedup_definitions(element.child_nodes_mut(), seen);
        }
    }
    nodes.retain(|node| {
        !matches!(node, Node::Element(e) if e.tag().as_str() == "defs" && e.child_nodes().is_empty())
    });
}

/// Turns the SVG markup from `typst-svg` into DOM nodes, so it is escaped and
/// serialized like everything else.
fn parse_svg(xml: &str) -> Option<Element> {
    let document = roxmltree::Document::parse(xml).ok()?;
    svg_element(document.root_element())
}

fn svg_element(node: roxmltree::Node<'_, '_>) -> Option<Element> {
    let mut element = Element::with_tag(TagName::new(node.tag_name().name()).ok()?);
    for attr in node.attributes() {
        let name = match attr.namespace() {
            None => attr.name().to_owned(),
            Some(XLINK) => format!("xlink:{}", attr.name()),
            Some(_) => continue,
        };
        // Black is Typst's default color; following the text color instead
        // keeps the SVG readable in dark themes.
        let value = match (attr.name(), attr.value()) {
            ("fill" | "stroke", "#000000") => "currentColor",
            (_, value) => value,
        };
        element.set_attr(AttrName::new(name).ok()?, value);
    }
    for child in node.children() {
        if child.is_element() {
            element = element.child(svg_element(child)?);
        } else if let Some(text) = child.text()
            && !text.trim().is_empty()
        {
            element = element.child(Node::Text(text.to_owned()));
        }
    }
    Some(element)
}
