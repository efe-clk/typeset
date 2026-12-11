//! Marks from the built-in `@typeset/web` package: a `box` (inline) or `block`
//! carrying a reserved label.
//!
//! - `typeset-class:<classes>`: the body in a `<span>` or `<div>` with classes,
//! - `typeset-raw-html`: the string of the `metadata` body, as raw HTML,
//! - `typeset-svg` / `typeset-svg:<alt>`: the body as an SVG image,
//! - `typeset-script`: a `<script data-typeset-script="js/x.ts">` the site engine
//!   turns into the published script,
//! - `typeset-data`: `<script type="application/json" id="typeset-data-<name>">`.

use typeset_html::{Element, Node};
use typst_library::diag::{SourceResult, bail};
use typst_library::foundations::StyleChain;
use typst_library::foundations::{Content, Value};
use typst_library::introspection::{MetadataElem, SplitLocator};

use super::{Converter, Mode};

/// The attribute of a page's `script()` before the site engine resolves it.
pub const SCRIPT_ATTR: &str = "data-typeset-script";
/// The start of the `id` of a page's `data()`.
pub const DATA_ID_PREFIX: &str = "typeset-data-";

impl Converter<'_, '_> {
    /// Converts `wrapper` (a box or block with `body`) if it carries a mark.
    /// Returns `false` if it does not.
    pub(super) fn mark(
        &mut self,
        locator: &mut SplitLocator<'_>,
        wrapper: &Content,
        body: &Content,
        inline: bool,
        styles: StyleChain<'_>,
        out: &mut Vec<Node>,
    ) -> SourceResult<bool> {
        let Some(label) = wrapper.label() else {
            return Ok(false);
        };
        let label = label.resolve();
        let label = label.as_str();
        let span = wrapper.span();

        if let Some(classes) = label.strip_prefix("typeset-class:") {
            let element = if inline {
                let outer = std::mem::replace(&mut self.inline, true);
                let children = self.children(locator.next(&span), body, styles, Mode::Fragment);
                self.inline = outer;
                Element::new("span").children(children?)
            } else {
                let mut children = Vec::new();
                self.block_wrapper(locator, body, styles, &mut children)?;
                Element::new("div").children(children)
            };
            out.push(element.attr("class", classes).into());
        } else if label == "typeset-raw-html" {
            let Some(Value::Str(code)) = body
                .to_packed::<MetadataElem>()
                .map(|metadata| &metadata.value)
            else {
                bail!(span, "internal error: malformed raw-html mark");
            };
            // No warning: it would point into the package, not at the call,
            // and `raw-html` is an explicit choice of the author.
            out.push(Node::Raw(code.as_str().to_owned()));
            self.last_char = None;
        } else if label == "typeset-script" {
            let Some(Value::Str(path)) = body
                .to_packed::<MetadataElem>()
                .map(|metadata| &metadata.value)
            else {
                bail!(span, "internal error: malformed script mark");
            };
            out.push(
                Element::new("script")
                    .attr(SCRIPT_ATTR, path.as_str())
                    .into(),
            );
        } else if label == "typeset-data" {
            let Some(Value::Dict(dict)) = body
                .to_packed::<MetadataElem>()
                .map(|metadata| &metadata.value)
            else {
                bail!(span, "internal error: malformed data mark");
            };
            let (Ok(Value::Str(name)), Ok(value)) = (dict.get("name"), dict.get("value")) else {
                bail!(span, "internal error: malformed data mark");
            };
            if !self.data_names.insert(name.as_str().to_owned()) {
                bail!(
                    span,
                    "data(\"{name}\") is on this page twice; give each a name of its own"
                );
            }
            let json = match crate::frontmatter::json(value) {
                Ok(json) => json.to_string(),
                Err((path, message)) => bail!(span, "data(\"{name}\"): the value{path} {message}"),
            };
            // Inside `<script>` nothing is unescaped: `<`, `>` and `&` are
            // written as JSON escapes, so no `</script>` can end it early.
            let json = json
                .replace('<', "\\u003c")
                .replace('>', "\\u003e")
                .replace('&', "\\u0026");
            out.push(
                Element::new("script")
                    .attr("type", "application/json")
                    .attr("id", format!("{DATA_ID_PREFIX}{name}"))
                    .child(Node::Raw(json))
                    .into(),
            );
        } else if label == "typeset-svg" || label.starts_with("typeset-svg:") {
            let alt = match label.strip_prefix("typeset-svg:") {
                Some(alt) => alt.to_owned(),
                None => body.plain_text().to_string(),
            };
            if let Some(svg) = self.svg(locator, body, styles, Some(&alt), inline)? {
                if inline {
                    out.push(svg.into());
                } else {
                    out.push(Element::new("div").attr("class", "frame").child(svg).into());
                }
            }
        } else {
            return Ok(false);
        }
        Ok(true)
    }
}
