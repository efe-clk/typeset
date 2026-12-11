//! Text and inline-level elements.

use std::sync::Arc;

use syntect::parsing::SyntaxSet;
use typeset_html::{Element, Node};
use typst_library::diag::{SourceResult, warning};
use typst_library::foundations::{Content, Packed, Smart, StyleChain};
use typst_library::introspection::SplitLocator;
use typst_library::layout::{BoxElem, HElem, Sizing, VElem};
use typst_library::loading::Load;
use typst_library::math::EquationElem;
use typst_library::model::{
    CiteGroup, CslLightElem, Destination, DirectLinkElem, EmphElem, FootnoteElem, LinkElem,
    QuoteElem, StrongElem,
};
use typst_library::text::{
    HighlightElem, LinebreakElem, OverlineElem, RawElem, SmallcapsElem, SmartQuoteElem,
    SmartQuotes, SpaceElem, StrikeElem, SubElem, SuperElem, TextElem, UnderlineElem,
};

use typst_syntax::Spanned;

use super::style::BoxLook;
use super::{Converter, Mode};
use crate::highlight::{self, CODE_CLASS};

impl Converter<'_, '_> {
    /// Converts an inline-level element. Returns `false` if `content` is not one.
    pub(super) fn inline(
        &mut self,
        locator: &mut SplitLocator<'_>,
        content: &Content,
        styles: StyleChain<'_>,
        out: &mut Vec<Node>,
    ) -> SourceResult<bool> {
        if let Some(elem) = content.to_packed::<TextElem>() {
            match styles.get(TextElem::case) {
                Some(case) => self.styled_text(out, &case.apply(&elem.text), styles),
                None => self.styled_text(out, &elem.text, styles),
            }
        } else if content.is::<SpaceElem>() {
            self.styled_text(out, " ", styles);
        } else if content.is::<LinebreakElem>() {
            out.push(Element::new("br").into());
            self.last_char = Some('\n');
        } else if let Some(elem) = content.to_packed::<SmartQuoteElem>() {
            let double = elem.double.get(styles);
            if elem.enabled.get(styles) {
                let quotes = SmartQuotes::get(
                    elem.quotes.get_ref(styles),
                    styles.get(TextElem::lang),
                    styles.get(TextElem::region),
                    elem.alternative.get(styles),
                );
                let quote = self.quoter.quote(self.last_char, &quotes, double);
                self.styled_text(out, quote, styles);
            } else {
                self.styled_text(out, SmartQuotes::fallback(double), styles);
            }
        } else if let Some(elem) = content.to_packed::<HElem>() {
            // Spacing is the stylesheet's job (KR-5), but horizontal space
            // still separates words.
            if !elem.amount.is_zero() && !self.last_char.is_some_and(char::is_whitespace) {
                self.text(out, " ");
            }
        } else if content.is::<VElem>() {
            // Vertical spacing is the stylesheet's job (KR-5).
        } else if let Some(elem) = content.to_packed::<StrongElem>() {
            let children = self.children(
                locator.next(&elem.span()),
                &elem.body,
                styles,
                Mode::Fragment,
            )?;
            out.push(Element::new("strong").children(children).into());
        } else if let Some(elem) = content.to_packed::<EmphElem>() {
            let children = self.children(
                locator.next(&elem.span()),
                &elem.body,
                styles,
                Mode::Fragment,
            )?;
            out.push(Element::new("em").children(children).into());
        } else if let Some(elem) = content.to_packed::<LinkElem>() {
            let mut a = Element::new("a");
            match elem.dest.resolve_early(self.engine, elem.span())? {
                Destination::Url(url) => a = a.attr("href", url.clone().into_inner().as_str()),
                Destination::Location(location) => a = self.internal_link(location, elem.span()),
                Destination::Position(_) => self.engine.sink.warn(warning!(
                    elem.span(),
                    "links to a page position have no meaning on the web and were ignored"
                )),
            }
            let children = self.children(
                locator.next(&elem.span()),
                &elem.body,
                styles,
                Mode::Fragment,
            )?;
            out.push(a.children(children).into());
        } else if let Some(elem) = content.to_packed::<DirectLinkElem>() {
            // Internal link created by Typst itself (references, footnotes).
            let a = self.internal_link(elem.loc, elem.span());
            let children = self.children(
                locator.next(&elem.span()),
                &elem.body,
                styles,
                Mode::Fragment,
            )?;
            out.push(a.children(children).into());
        } else if let Some(elem) = content.to_packed::<FootnoteElem>() {
            out.push(self.footnote(locator, elem, styles)?.into());
        } else if let Some(elem) = content.to_packed::<CiteGroup>() {
            out.push(self.cite_group(locator, elem, styles)?.into());
        } else if let Some(elem) = content.to_packed::<CslLightElem>() {
            let children = self.children(
                locator.next(&elem.span()),
                &elem.body,
                styles,
                Mode::Fragment,
            )?;
            let span = Element::new("span").attr("class", "light");
            out.push(span.children(children).into());
        } else if let Some(elem) = content.to_packed::<UnderlineElem>() {
            let span = Element::new("span").attr("class", "underline");
            out.push(self.wrap(locator, span, &elem.body, styles)?.into());
        } else if let Some(elem) = content.to_packed::<OverlineElem>() {
            let span = Element::new("span").attr("class", "overline");
            out.push(self.wrap(locator, span, &elem.body, styles)?.into());
        } else if let Some(elem) = content.to_packed::<StrikeElem>() {
            out.push(
                self.wrap(locator, Element::new("s"), &elem.body, styles)?
                    .into(),
            );
        } else if let Some(elem) = content.to_packed::<HighlightElem>() {
            out.push(
                self.wrap(locator, Element::new("mark"), &elem.body, styles)?
                    .into(),
            );
        } else if let Some(elem) = content.to_packed::<SmallcapsElem>() {
            let class = if elem.all.get(styles) {
                "smallcaps all"
            } else {
                "smallcaps"
            };
            let span = Element::new("span").attr("class", class);
            out.push(self.wrap(locator, span, &elem.body, styles)?.into());
        } else if let Some(elem) = content.to_packed::<EquationElem>()
            && !elem.block.get(styles)
        {
            if let Some(math) = self.equation(locator, elem, styles)? {
                out.push(math.into());
            }
        } else if let Some(elem) = content.to_packed::<SuperElem>() {
            let children = self.children(
                locator.next(&elem.span()),
                &elem.body,
                styles,
                Mode::Fragment,
            )?;
            out.push(Element::new("sup").children(children).into());
        } else if let Some(elem) = content.to_packed::<SubElem>() {
            let children = self.children(
                locator.next(&elem.span()),
                &elem.body,
                styles,
                Mode::Fragment,
            )?;
            out.push(Element::new("sub").children(children).into());
        } else if let Some(elem) = content.to_packed::<RawElem>()
            && !elem.block.get(styles)
        {
            let text = raw_text(elem);
            self.last_char = text.chars().next_back().or(self.last_char);
            let (code, highlighted) = self.code(elem, &text, styles);
            let code = match (highlighted, code.get_attr("class")) {
                (true, Some(class)) => {
                    let class = format!("{class} {CODE_CLASS}");
                    code.attr("class", class)
                }
                _ => code,
            };
            out.push(code.into());
        } else if let Some(elem) = content.to_packed::<QuoteElem>()
            && !elem.block.get(styles)
        {
            // Inline quote: the browser adds language-appropriate quotation
            // marks for `<q>` (from the page's `lang`).
            let children = self.children(
                locator.next(&elem.span()),
                &elem.body,
                styles,
                Mode::Fragment,
            )?;
            out.push(Element::new("q").children(children).into());
        } else if let Some(elem) = content.to_packed::<BoxElem>() {
            // Layout wrapper with no HTML meaning (KR-5): keep the content,
            // unless the box is an `@typeset/web` mark.
            if let Some(body) = elem.body.get_ref(styles)
                && !self.mark(locator, content, body, true, styles, out)?
            {
                let outer = std::mem::replace(&mut self.inline, true);
                let children =
                    self.children(locator.next(&elem.span()), body, styles, Mode::Fragment);
                self.inline = outer;
                // Its look (background, border, padding, size) on an
                // inline-block `<span>`, like Typst's atomic box.
                let css = BoxLook {
                    fill: elem.fill.get_ref(styles),
                    stroke: &elem.stroke.get_cloned(styles),
                    radius: &elem.radius.get(styles),
                    inset: &elem.inset.get(styles),
                    width: match elem.width.get(styles) {
                        Sizing::Rel(width) => Some(width),
                        _ => None,
                    },
                    height: elem.height.get(styles).custom(),
                }
                .css();
                if css.is_empty() {
                    out.extend(children?);
                } else {
                    let style = format!("display: inline-block; {css}");
                    out.push(
                        Element::new("span")
                            .attr("style", style)
                            .children(children?)
                            .into(),
                    );
                }
            }
        } else {
            return Ok(false);
        }
        Ok(true)
    }

    /// `element` with `body` converted as its children.
    fn wrap(
        &mut self,
        locator: &mut SplitLocator<'_>,
        element: Element,
        body: &Content,
        styles: StyleChain<'_>,
    ) -> SourceResult<Element> {
        let children = self.children(locator.next(&body.span()), body, styles, Mode::Fragment)?;
        Ok(element.children(children))
    }
}

/// The text of a raw element, lines joined with `\n`.
impl Converter<'_, '_> {
    /// `<code>` with the highlighted text, and whether it was highlighted.
    /// The language is kept as a `language-*` class, a common convention.
    pub(super) fn code(
        &mut self,
        elem: &Packed<RawElem>,
        text: &str,
        styles: StyleChain<'_>,
    ) -> (Element, bool) {
        let mut code = Element::new("code");
        let Some(lang) = elem.lang.get_ref(styles) else {
            return (code.text(text), false);
        };
        code = code.attr("class", format!("language-{lang}"));
        // `raw(theme: none)` turns highlighting off.
        if matches!(elem.theme.get_ref(styles), Smart::Custom(None)) {
            return (code.text(text), false);
        }
        let extra = self.user_syntaxes(elem, styles);
        match highlight::highlight(text, lang, &extra) {
            Some(nodes) => (code.children(nodes), true),
            None => (code.text(text), false),
        }
    }

    /// Syntaxes added with `raw(syntaxes: ..)`. Typst keeps its parsed form
    /// private, so the files are loaded again (cheaply: through the world's
    /// cache and a memoized parser). Relative paths resolve against the file
    /// of the code block.
    fn user_syntaxes(
        &mut self,
        elem: &Packed<RawElem>,
        styles: StyleChain<'_>,
    ) -> Vec<Arc<SyntaxSet>> {
        let sources = elem.syntaxes.get_cloned(styles).source;
        if sources.0.is_empty() {
            return Vec::new();
        }
        let loaded = match Spanned::new(&sources, elem.span()).load(self.engine.world) {
            Ok(loaded) => loaded,
            Err(errors) => {
                for error in errors {
                    self.engine.sink.warn(warning!(
                        error.span,
                        "could not load a syntax for highlighting: {}",
                        error.message
                    ));
                }
                return Vec::new();
            }
        };
        let mut sets = Vec::new();
        for data in loaded {
            match highlight::load_syntax(&data.data) {
                Ok(set) => sets.push(set),
                Err(message) => self.engine.sink.warn(warning!(
                    elem.span(),
                    "could not load a syntax for highlighting: {message}"
                )),
            }
        }
        sets
    }
}

pub(super) fn raw_text(elem: &RawElem) -> String {
    let lines = elem.lines.as_deref().unwrap_or_default();
    let mut text = String::new();
    for (i, line) in lines.iter().enumerate() {
        if i > 0 {
            text.push('\n');
        }
        text.push_str(&line.text);
    }
    text
}
