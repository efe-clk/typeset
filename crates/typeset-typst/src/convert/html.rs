//! Typst's `html` module (7.7): `html.elem` (and the typed `html.div` …)
//! becomes that element, `html.frame` an inline SVG.
//!
//! Like `raw-html`, an element written by the author is their explicit
//! choice and is not restricted, but it must be well-formed: the tag and
//! attribute names are checked by `typeset-html`, void elements take no body,
//! and the text of `<script>` and `<style>` is written as is but cannot end
//! the element early. `<html>`, `<head>` and `<body>` belong to the page
//! templates.

use typeset_html::{Element, Node};
use typst_html::{FrameElem, HtmlElem};
use typst_library::diag::{SourceResult, bail};
use typst_library::foundations::{Content, SequenceElem, StyleChain};
use typst_library::introspection::SplitLocator;
use typst_library::text::{LinebreakElem, RawElem, SpaceElem, TextElem};

use super::{Converter, Mode};

/// Elements whose text is not escaped (HTML's raw text elements).
const RAW_TEXT: &[&str] = &["script", "style"];

/// Elements the page templates write.
const DOCUMENT: &[&str] = &["html", "head", "body"];

impl Converter<'_, '_> {
    /// Converts an element of the `html` module. Returns `false` if
    /// `content` is not one.
    pub(super) fn html(
        &mut self,
        locator: &mut SplitLocator<'_>,
        content: &Content,
        styles: StyleChain<'_>,
        out: &mut Vec<Node>,
    ) -> SourceResult<bool> {
        if let Some(frame) = content.to_packed::<FrameElem>() {
            let label = frame.body.plain_text();
            let inline = self.inline;
            if let Some(svg) = self.svg(locator, &frame.body, styles, Some(&label), inline)? {
                if inline {
                    out.push(svg.into());
                } else {
                    out.push(Element::new("div").attr("class", "frame").child(svg).into());
                }
            }
            return Ok(true);
        }
        let Some(elem) = content.to_packed::<HtmlElem>() else {
            return Ok(false);
        };
        let span = elem.span();
        let tag = elem.tag.resolve();
        let tag = tag.as_str();
        if DOCUMENT.contains(&tag) {
            bail!(
                span, "<{tag}> is written by the page templates";
                hint: "put elements for the page head in the template, see docs/templates.md"
            );
        }
        let mut element = match Element::try_new(tag) {
            Ok(element) => element,
            Err(error) => bail!(span, "invalid HTML tag: {error}"),
        };
        for (name, value) in elem.attrs.get_cloned(styles).0.iter() {
            let name = name.resolve();
            element = match element.try_attr(name.as_str(), value.as_str()) {
                Ok(element) => element,
                Err(error) => bail!(span, "invalid HTML attribute: {error}"),
            };
        }

        let body = elem.body.get_ref(styles);
        match body {
            Some(body) if element.is_void() => {
                if !body.is_empty() {
                    bail!(span, "<{tag}> cannot have a body");
                }
            }
            Some(body) if RAW_TEXT.contains(&tag) => {
                element = element.child(raw_text(tag, body, span)?);
            }
            Some(body) if self.inline => {
                let children = self.children(locator.next(&span), body, styles, Mode::Fragment)?;
                element = element.children(children);
            }
            // Like Typst's HTML export: inline content alone stays inline
            // (`<summary>More</summary>`); next to blocks it is a paragraph.
            Some(body) => {
                let children =
                    self.block_children(locator.next(&span), body, styles, Mode::Fragment)?;
                element = element.children(children);
            }
            None => {}
        }
        out.push(element.into());
        Ok(true)
    }
}

/// The text of a `<script>` or `<style>`, unescaped. It must be plain text
/// (a string or `raw` code) and must not contain the end tag.
fn raw_text(tag: &str, body: &Content, span: typst_syntax::Span) -> SourceResult<Node> {
    if !is_text(body) {
        bail!(
            span, "the body of <{tag}> must be text";
            hint: "use a string or `raw` code"
        );
    }
    let text = body.plain_text();
    if text.to_ascii_lowercase().contains(&format!("</{tag}")) {
        bail!(span, "the text of <{tag}> cannot contain `</{tag}`");
    }
    Ok(Node::Raw(text.to_string()))
}

/// Whether `content` is only text: strings, spaces and `raw` code.
fn is_text(content: &Content) -> bool {
    if let Some(sequence) = content.to_packed::<SequenceElem>() {
        return sequence.children.iter().all(is_text);
    }
    content.is::<TextElem>()
        || content.is::<SpaceElem>()
        || content.is::<LinebreakElem>()
        || content.is::<RawElem>()
}
