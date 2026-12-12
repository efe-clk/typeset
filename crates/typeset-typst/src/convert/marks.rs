//! Marks from the built-in `@typeset/web` package: a `box` (inline) or `block`
//! carrying a reserved label.
//!
//! - `typeset-class:<classes>`: the body in a `<span>` or `<div>` with classes,
//! - `typeset-raw-html`: the string of the `metadata` body, as raw HTML,
//! - `typeset-svg` / `typeset-svg:<alt>`: the body as an SVG image,
//! - `typeset-script`: a `<script data-typeset-script="js/x.ts">` the site engine
//!   turns into the published script,
//! - `typeset-island`: an element the site engine makes an island of,
//! - `typeset-data`: `<script type="application/json" id="typeset-data-<name>">`.

use ecow::eco_format;
use typeset_html::{Element, Node, TagName};
use typst_library::diag::{At, SourceResult, bail};
use typst_library::foundations::StyleChain;
use typst_library::foundations::{Content, SequenceElem, Value};
use typst_library::introspection::{MetadataElem, SplitLocator};

use super::{Converter, Mode};
use crate::island::{ISLAND_ATTR, Island};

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
            let json = script_json(&json);
            out.push(
                Element::new("script")
                    .attr("type", "application/json")
                    .attr("id", format!("{DATA_ID_PREFIX}{name}"))
                    .child(Node::Raw(json))
                    .into(),
            );
        } else if label == "typeset-island" {
            self.island(locator, body, inline, styles, out)?;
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

    /// `island()`: a placeholder with the body, and the call's data for the
    /// site engine.
    fn island(
        &mut self,
        locator: &mut SplitLocator<'_>,
        mark: &Content,
        inline: bool,
        styles: StyleChain<'_>,
        out: &mut Vec<Node>,
    ) -> SourceResult<()> {
        let dict = mark
            .to_packed::<SequenceElem>()
            .and_then(|sequence| sequence.children.first())
            .unwrap_or(mark)
            .to_packed::<MetadataElem>()
            .and_then(|metadata| match &metadata.value {
                Value::Dict(dict) => Some(dict.clone()),
                _ => None,
            });
        let Some((dict, Ok(Value::Args(args)))) = dict.map(|dict| {
            let args = dict.get("args").cloned();
            (dict, args)
        }) else {
            bail!(mark.span(), "internal error: malformed island mark");
        };
        let mut span = args.span;
        let mut positional = Vec::new();
        for arg in &args.items {
            match &arg.name {
                Some(name) => bail!(arg.span, "island: unexpected argument `{name}`"),
                None => positional.push(&arg.value),
            }
        }
        let mut positional = positional.into_iter();
        let script = match positional.next() {
            Some(script) => {
                span = script.span;
                match &script.v {
                    Value::Str(path) => path.as_str().trim_start_matches('/').to_owned(),
                    _ => bail!(span, "island: the first argument is the path of a script"),
                }
            }
            None => bail!(span, "island: missing the path of the script"),
        };
        if let Err(message) = crate::island::check_script(&script) {
            bail!(span, "island: {message}");
        }
        let body = match positional.next() {
            None => Content::empty(),
            Some(body) => match &body.v {
                Value::None => Content::empty(),
                other => other.clone().display(),
            },
        };
        if let Some(extra) = positional.next() {
            bail!(
                extra.span,
                "island: expected the script and at most one body"
            );
        }

        // A setting that is a string, or not given (`none`, `auto`).
        let text = |name: &str| match dict.get(name) {
            Ok(Value::Str(text)) => Ok(Some(text.as_str().to_owned())),
            Ok(Value::None | Value::Auto) => Ok(None),
            _ => Err(eco_format!("island: `{name}` must be a string")),
        };
        let load = text("load").at(span)?;
        if let Some(load) = &load
            && let Err(message) = crate::island::check_load(load)
        {
            bail!(span, "island: {message}");
        }
        let margin = text("margin").at(span)?;
        if let Some(margin) = &margin
            && let Err(message) = crate::island::check_margin(margin)
        {
            bail!(span, "island: {message}");
        }
        let timeout = match dict.get("timeout") {
            Ok(Value::None) => None,
            Ok(Value::Int(timeout)) if u32::try_from(*timeout).is_ok() => {
                u32::try_from(*timeout).ok()
            }
            _ => bail!(span, "island: `timeout` must be a number of milliseconds"),
        };
        let props = match dict.get("props") {
            Ok(props @ Value::Dict(_)) => match crate::frontmatter::json(props) {
                Ok(json) => json.to_string(),
                Err((path, message)) => bail!(span, "island: `props{path}` {message}"),
            },
            _ => bail!(
                span,
                "island: `props` must be a dictionary, like `(start: 3)`"
            ),
        };
        let tag = match text("tag").at(span)? {
            Some(tag) => match TagName::new(&tag) {
                Ok(tag) => tag,
                Err(err) => bail!(span, "island: `tag`: {err}"),
            },
            None => TagName::new(if inline { "span" } else { "div" }).expect("valid tag"),
        };

        let children = if inline {
            let outer = std::mem::replace(&mut self.inline, true);
            let children = self.children(locator.next(&span), &body, styles, Mode::Fragment);
            self.inline = outer;
            children?
        } else {
            let mut children = Vec::new();
            self.block_wrapper(locator, &body, styles, &mut children)?;
            children
        };
        let mut element = Element::with_tag(tag).attr(ISLAND_ATTR, self.islands.len().to_string());
        for name in ["id", "class"] {
            if let Some(value) = text(name).at(span)? {
                element = element.attr(name, value);
            }
        }
        out.push(element.children(children).into());
        self.islands.push((
            Island {
                script,
                props,
                load,
                margin,
                timeout,
                location: None,
            },
            span,
        ));
        Ok(())
    }
}

/// JSON to be put into a `<script>`: nothing is unescaped there, so `<`, `>`
/// and `&` are written as JSON escapes and no `</script>` can end it early.
pub fn script_json(json: &str) -> String {
    json.replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
}
