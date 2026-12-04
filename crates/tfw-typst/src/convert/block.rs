//! Block-level elements.

use comemo::Track;
use tfw_html::{Element, Node};
use typst_library::diag::{At, SourceResult, warning};
use typst_library::foundations::{
    Content, Context, Depth, NativeElement, Packed, Smart, StyleChain,
};
use typst_library::introspection::{Counter, SplitLocator};
use typst_library::layout::{
    AlignElem, Axes, BlockBody, BlockElem, ColumnsElem, Dir, GridElem, PadElem, PlaceElem, Rel,
    Sizing, Spacing, StackChild, StackElem,
};
use typst_library::math::EquationElem;
use typst_library::model::{
    Attribution, BibliographyElem, CslIndentElem, Destination, DividerElem, EnumElem, FigureElem,
    HeadingElem, LinkElem, LinkTarget, ListElem, Numbering, OutlineElem, ParElem, ParbreakElem,
    QuoteElem, TableElem, TermsElem, TitleElem,
};
use typst_library::pdf::ArtifactElem;
use typst_library::text::RawElem;
use typst_library::visualize::{ImageElem, LineElem};

use typst_utils::Numeric;

use super::inline::raw_text;
use super::style::{BoxLook, padding, rel};
use super::{Converter, Mode};
use crate::highlight::CODE_CLASS;

impl Converter<'_, '_> {
    /// Converts a block-level element. Returns `false` if `content` is not one.
    pub(super) fn block(
        &mut self,
        locator: &mut SplitLocator<'_>,
        content: &Content,
        styles: StyleChain<'_>,
        out: &mut Vec<Node>,
    ) -> SourceResult<bool> {
        if let Some(elem) = content.to_packed::<ParElem>() {
            let children =
                self.block_children(locator.next(&elem.span()), &elem.body, styles, Mode::Par)?;
            // Spacing alone (`#h(1em)`) has no paragraph on the web.
            if !children
                .iter()
                .all(|child| matches!(child, Node::Text(text) if text.trim().is_empty()))
            {
                let mut p = Element::new("p");
                if let Some(style) = self.block_style(styles) {
                    p = p.attr("style", style);
                }
                out.push(p.children(children).into());
            }
        } else if let Some(elem) = content.to_packed::<HeadingElem>() {
            let mut heading = self.heading(locator, elem, styles)?;
            if let Some(style) = self.block_style(styles) {
                heading = heading.attr("style", style);
            }
            out.push(heading.into());
        } else if let Some(elem) = content.to_packed::<ListElem>() {
            let tight = elem.tight.get(styles);
            let Depth(depth) = styles.get(ListElem::depth);
            let mut ul = Element::new("ul");
            // Typst's default bullets are left to the theme; any other text
            // marker is kept, like Typst shows it.
            let marker = elem
                .marker
                .get_ref(styles)
                .resolve(self.engine, styles, depth)?
                .plain_text();
            if !marker.is_empty() && marker != DEFAULT_BULLETS[depth % DEFAULT_BULLETS.len()] {
                ul = ul.attr("style", marker_style(&marker));
            }
            for item in &elem.children {
                // Nested lists pick their marker by depth.
                let body = item.body.clone().set(ListElem::depth, Depth(1));
                let children = self.list_item(locator, &body, tight, styles)?;
                ul = ul.child(Element::new("li").children(children));
            }
            out.push(ul.into());
        } else if let Some(elem) = content.to_packed::<EnumElem>() {
            out.push(self.numbered_list(locator, elem, styles)?.into());
        } else if let Some(elem) = content.to_packed::<TermsElem>() {
            let tight = elem.tight.get(styles);
            let mut dl = Element::new("dl");
            for item in &elem.children {
                let term = self.block_children(
                    locator.next(&item.term.span()),
                    &item.term,
                    styles,
                    Mode::Fragment,
                )?;
                let description = self.list_item(locator, &item.description, tight, styles)?;
                dl = dl
                    .child(Element::new("dt").children(term))
                    .child(Element::new("dd").children(description));
            }
            out.push(dl.into());
        } else if let Some(elem) = content.to_packed::<RawElem>()
            && elem.block.get(styles)
        {
            let (code, highlighted) = self.code(elem, &raw_text(elem), styles);
            let mut pre = Element::new("pre");
            if highlighted {
                pre = pre.attr("class", CODE_CLASS);
            }
            out.push(pre.child(code).into());
        } else if content.is::<DividerElem>() {
            out.push(Element::new("hr").into());
        } else if let Some(elem) = content.to_packed::<LineElem>()
            && !self.inline
            && is_rule(elem, styles)
        {
            // A full-width horizontal line between blocks is a thematic
            // break; other lines are drawings (SVG).
            out.push(Element::new("hr").into());
        } else if let Some(elem) = content.to_packed::<GridElem>() {
            out.push(self.grid(locator, elem, styles)?.into());
        } else if let Some(elem) = content.to_packed::<ColumnsElem>() {
            // How many columns, and whether at all, is the theme's choice.
            let mut children = Vec::new();
            self.block_wrapper(locator, &elem.body, styles, &mut children)?;
            out.push(
                Element::new("div")
                    .attr("class", "columns")
                    .attr("data-count", elem.count.get(styles).to_string())
                    .children(children)
                    .into(),
            );
        } else if let Some(elem) = content.to_packed::<TitleElem>() {
            // The document title; Typst headings start at `<h2>` (see `heading`).
            let body = elem.resolve_body(styles).at(elem.span())?;
            let children =
                self.block_children(locator.next(&elem.span()), &body, styles, Mode::Fragment)?;
            out.push(Element::new("h1").children(children).into());
        } else if let Some(elem) = content.to_packed::<BibliographyElem>() {
            out.push(self.bibliography(locator, elem, styles)?.into());
        } else if let Some(elem) = content.to_packed::<CslIndentElem>() {
            let mut children = Vec::new();
            self.block_wrapper(locator, &elem.body, styles, &mut children)?;
            out.push(
                Element::new("div")
                    .attr("class", "indent")
                    .children(children)
                    .into(),
            );
        } else if let Some(elem) = content.to_packed::<EquationElem>() {
            if let Some(math) = self.equation(locator, elem, styles)? {
                out.push(math.into());
            }
        } else if let Some(elem) = content.to_packed::<OutlineElem>() {
            out.push(self.outline(locator, elem, styles)?.into());
        } else if let Some(elem) = content.to_packed::<TableElem>() {
            out.push(self.table(locator, elem, styles)?.into());
        } else if let Some(elem) = content.to_packed::<FigureElem>() {
            out.push(self.figure(locator, elem, styles)?.into());
        } else if let Some(elem) = content.to_packed::<ImageElem>() {
            if let Some(img) = self.image(elem, styles)? {
                out.push(img.into());
            }
        } else if let Some(elem) = content.to_packed::<QuoteElem>()
            && elem.block.get(styles)
        {
            out.push(self.block_quote(locator, elem, styles)?.into());
        } else if let Some(elem) = content.to_packed::<BlockElem>() {
            // A layout wrapper (unless it is an `@tfw/web` mark): its look
            // (background, border, padding, size) on a `<div>`; without one,
            // only its content.
            if let Some(BlockBody::Content(body)) = elem.body.get_ref(styles)
                && !self.mark(locator, content, body, false, styles, out)?
            {
                let css = BoxLook {
                    fill: elem.fill.get_ref(styles),
                    stroke: &elem.stroke.get_cloned(styles),
                    radius: &elem.radius.get(styles),
                    inset: &elem.inset.get(styles),
                    width: elem.width.get(styles).custom(),
                    height: match elem.height.get(styles) {
                        Sizing::Rel(height) => Some(height),
                        _ => None,
                    },
                }
                .css();
                self.styled_wrapper(locator, body, &css, styles, out)?;
            }
        } else if let Some(elem) = content.to_packed::<AlignElem>() {
            // The alignment reaches the paragraphs inside (`text-align`).
            let body = elem.body.clone().aligned(elem.alignment.get(styles));
            self.block_wrapper(locator, &body, styles, out)?;
        } else if let Some(elem) = content.to_packed::<PadElem>() {
            let css = padding([
                elem.top.get(styles),
                elem.right.get(styles),
                elem.bottom.get(styles),
                elem.left.get(styles),
            ])
            .unwrap_or_default();
            self.styled_wrapper(locator, &elem.body, &css, styles, out)?;
        } else if let Some(elem) = content.to_packed::<StackElem>() {
            out.push(self.stack(locator, elem, styles)?.into());
        } else if let Some(elem) = content.to_packed::<PlaceElem>() {
            // A web page has no page to place on: the content stays in the
            // flow, as text rather than a picture.
            self.block_wrapper(locator, &elem.body, styles, out)?;
        } else if let Some(elem) = content.to_packed::<ArtifactElem>() {
            // Decoration (in a PDF: not part of the logical content): shown,
            // but hidden from assistive technology.
            let mut children = Vec::new();
            self.block_wrapper(locator, &elem.body, styles, &mut children)?;
            out.push(
                Element::new("div")
                    .attr("aria-hidden", "true")
                    .children(children)
                    .into(),
            );
        } else {
            return Ok(false);
        }
        Ok(true)
    }

    /// The content of a block-level layout wrapper (`block`, `align`, `pad`).
    /// The wrapper itself is dropped; inline content becomes a paragraph since
    /// it stands on its own between blocks.
    pub(super) fn block_wrapper(
        &mut self,
        locator: &mut SplitLocator<'_>,
        body: &Content,
        styles: StyleChain<'_>,
        out: &mut Vec<Node>,
    ) -> SourceResult<()> {
        let body = body.clone() + ParbreakElem::shared().clone();
        let children =
            self.block_children(locator.next(&body.span()), &body, styles, Mode::Fragment)?;
        out.extend(children);
        Ok(())
    }

    /// [`Self::block_wrapper`] inside `<div style>` when `css` is not empty.
    fn styled_wrapper(
        &mut self,
        locator: &mut SplitLocator<'_>,
        body: &Content,
        css: &str,
        styles: StyleChain<'_>,
        out: &mut Vec<Node>,
    ) -> SourceResult<()> {
        if css.is_empty() {
            return self.block_wrapper(locator, body, styles, out);
        }
        let mut children = Vec::new();
        self.block_wrapper(locator, body, styles, &mut children)?;
        out.push(
            Element::new("div")
                .attr("style", css)
                .children(children)
                .into(),
        );
        Ok(())
    }

    /// A flexbox `<div class="stack">` with a `<div>` per child, in the stack's direction
    /// and spacing; spacing children are left to the gap.
    fn stack(
        &mut self,
        locator: &mut SplitLocator<'_>,
        elem: &Packed<StackElem>,
        styles: StyleChain<'_>,
    ) -> SourceResult<Element> {
        let direction = match elem.dir.get(styles) {
            Dir::LTR => "row",
            Dir::RTL => "row-reverse",
            Dir::BTT => "column-reverse",
            _ => "column",
        };
        let mut css = format!("display: flex; flex-direction: {direction}");
        if let Some(Spacing::Rel(gap)) = elem.spacing.get(styles) {
            css.push_str(&format!("; gap: {}", rel(gap)));
        }
        // The class lets the theme place it (e.g. centered in a figure).
        let mut div = Element::new("div")
            .attr("class", "stack")
            .attr("style", css);
        for child in &elem.children {
            if let StackChild::Block(body) = child {
                let mut children = Vec::new();
                self.block_wrapper(locator, body, styles, &mut children)?;
                // Spacing given as content (`v(1em)`) leaves nothing.
                if !children.is_empty() {
                    div = div.child(Element::new("div").children(children));
                }
            }
        }
        Ok(div)
    }

    /// `<blockquote>`; with an attribution, wrapped in `<figure>` with the
    /// attribution as `<figcaption>`, as the HTML standard recommends.
    fn block_quote(
        &mut self,
        locator: &mut SplitLocator<'_>,
        elem: &Packed<QuoteElem>,
        styles: StyleChain<'_>,
    ) -> SourceResult<Element> {
        let span = elem.span();
        let mut body = elem.body.clone();
        if elem.quotes.get(styles) == Smart::Custom(true) {
            body = QuoteElem::quoted(body, styles);
        }
        body += ParbreakElem::shared().clone();
        let children = self.block_children(locator.next(&span), &body, styles, Mode::Fragment)?;

        let mut blockquote = Element::new("blockquote");
        let attribution = elem.attribution.get_ref(styles);
        if let Some(Attribution::Content(content)) = attribution
            && let Some(link) = content.to_packed::<LinkElem>()
            && let LinkTarget::Dest(Destination::Url(url)) = &link.dest
        {
            blockquote = blockquote.attr("cite", url.clone().into_inner().as_str());
        }
        let blockquote = blockquote.children(children);

        let Some(attribution) = attribution else {
            return Ok(blockquote);
        };
        let text = attribution.realize(span);
        let caption = self.block_children(locator.next(&span), &text, styles, Mode::Fragment)?;
        Ok(Element::new("figure")
            .attr("class", "quote")
            .child(blockquote)
            .child(Element::new("figcaption").children(caption)))
    }

    /// Body of a list item, term description or similar. Items of wide
    /// (non-tight) lists always become paragraphs, like in `typst-html`.
    /// `<ol>` with the numbering of the Typst list: the theme's numbers for
    /// `1.`, the `type` attribute for `a.`, `A.`, `i.` and `I.`, and every
    /// other numbering (`a)`, `(1)`, `1.a.` with `full`, a function) as the
    /// text marker Typst computes for each item.
    fn numbered_list(
        &mut self,
        locator: &mut SplitLocator<'_>,
        elem: &Packed<EnumElem>,
        styles: StyleChain<'_>,
    ) -> SourceResult<Element> {
        let tight = elem.tight.get(styles);
        let reversed = elem.reversed.get(styles);
        let full = elem.full.get(styles);
        let numbering = elem.numbering.get_ref(styles);
        let parents = styles.get_cloned(EnumElem::parents);

        let mut ol = Element::new("ol");
        if reversed {
            ol = ol.attr("reversed", "");
        }
        if let Some(start) = elem.start.get(styles).custom() {
            ol = ol.attr("start", start.to_string());
        }
        let pattern = |text: &str| Numbering::Pattern(text.parse().expect("valid pattern"));
        let typed = OL_TYPES
            .iter()
            .find(|(text, _)| !full && *numbering == pattern(text));
        let markers = match typed {
            Some((_, kind)) => {
                ol = ol.attr("type", *kind);
                false
            }
            None => full || *numbering != pattern("1."),
        };

        let mut number = elem.start.get(styles).unwrap_or_else(|| {
            if reversed {
                elem.children.len() as u64
            } else {
                1
            }
        });
        for item in &elem.children {
            let mut li = Element::new("li");
            if let Smart::Custom(custom) = item.number.get(styles) {
                number = custom;
                li = li.attr("value", number.to_string());
            }
            if markers {
                let span = item.span();
                let marker = match numbering {
                    Numbering::Pattern(pattern) if !full => {
                        pattern.apply_kth(self.engine, span, parents.len(), number)
                    }
                    _ => {
                        let mut numbers = parents.clone();
                        if !full {
                            numbers.clear();
                        }
                        numbers.push(number);
                        let context = Context::new(None, Some(styles));
                        numbering
                            .apply(self.engine, context.track(), span, &numbers)?
                            .display()
                            .plain_text()
                    }
                };
                if !marker.is_empty() {
                    li = li.attr("style", marker_style(&marker));
                }
            }
            // Nested lists number from their parents (`full`).
            let body = item
                .body
                .clone()
                .set(EnumElem::parents, std::iter::once(number).collect());
            let children = self.list_item(locator, &body, tight, styles)?;
            ol = ol.child(li.children(children));
            number = if reversed {
                number.saturating_sub(1)
            } else {
                number.saturating_add(1)
            };
        }
        Ok(ol)
    }

    fn list_item(
        &mut self,
        locator: &mut SplitLocator<'_>,
        body: &Content,
        tight: bool,
        styles: StyleChain<'_>,
    ) -> SourceResult<Vec<Node>> {
        let locator = locator.next(&body.span());
        if tight {
            self.block_children(locator, body, styles, Mode::Fragment)
        } else {
            let body = body.clone() + ParbreakElem::shared().clone();
            self.block_children(locator, &body, styles, Mode::Fragment)
        }
    }

    /// Typst headings start at level 1 for sections, while the page title is
    /// the `<h1>` (rendered by the template). So level 1 becomes `<h2>`, like
    /// in `typst-html`. Levels beyond `<h6>` become an ARIA heading.
    fn heading(
        &mut self,
        locator: &mut SplitLocator<'_>,
        elem: &Packed<HeadingElem>,
        styles: StyleChain<'_>,
    ) -> SourceResult<Element> {
        let span = elem.span();
        let mut children = Vec::new();

        if let Some(numbering) = elem.numbering.get_ref(styles).as_ref() {
            let location = elem.location().expect("headings are locatable");
            let number = Counter::of(HeadingElem::ELEM).display_at(
                self.engine,
                location,
                styles,
                numbering,
                span,
            )?;
            let number =
                self.block_children(locator.next(&span), &number, styles, Mode::Fragment)?;
            children.push(
                Element::new("span")
                    .attr("class", "heading-number")
                    .children(number)
                    .into(),
            );
            children.push(Node::Text(" ".into()));
            self.last_char = Some(' ');
        }
        let body = self.children(locator.next(&span), &elem.body, styles, Mode::Fragment)?;
        children.extend(body);

        let level = elem.resolve_level(styles).get();
        let element = match level {
            1 => Element::new("h2"),
            2 => Element::new("h3"),
            3 => Element::new("h4"),
            4 => Element::new("h5"),
            5 => Element::new("h6"),
            _ => {
                self.engine.sink.warn(warning!(
                    span,
                    "heading of level {level} became <div role=\"heading\" aria-level=\"{}\">",
                    level + 1;
                    hint: "HTML only has <h1> to <h6>; the page title is <h1>, so Typst levels 1 to 5 map to <h2> to <h6>"
                ));
                Element::new("div")
                    .attr("role", "heading")
                    .attr("aria-level", (level + 1).to_string())
            }
        };
        let base = match elem.label() {
            Some(label) => label.resolve().as_str().to_owned(),
            None => tfw_html::slug(&elem.body.plain_text()),
        };
        let location = elem.location().expect("headings are locatable");
        let id = self.anchor(location, &base);
        Ok(element.attr("id", id).children(children))
    }
}

/// Whether a line is horizontal and as wide as its container: `line(length:
/// 100%)`, starting at the origin.
fn is_rule(elem: &Packed<LineElem>, styles: StyleChain<'_>) -> bool {
    let length = elem.length.get(styles);
    elem.start.get(styles) == Axes::splat(Rel::zero())
        && elem.end.get(styles).is_none()
        && elem.angle.get(styles).is_zero()
        && length.rel.is_one()
        && length.abs.is_zero()
}

/// Typst's bullets by depth (`list.marker`'s default).
const DEFAULT_BULLETS: [&str; 3] = ["\u{2022}", "\u{2023}", "\u{2013}"];

/// Numbering patterns with an HTML `type` for `<ol>`; the browser adds the dot.
const OL_TYPES: [(&str, &str); 4] = [("a.", "a"), ("A.", "A"), ("i.", "i"), ("I.", "I")];

/// A list marker shown as the given text, then a space.
fn marker_style(marker: &str) -> String {
    let mut css = String::from("list-style-type: '");
    for c in marker.chars() {
        match c {
            '\'' | '\\' => {
                css.push('\\');
                css.push(c);
            }
            '\n' => css.push_str("\\a "),
            _ => css.push(c),
        }
    }
    css.push_str(" '");
    css
}
