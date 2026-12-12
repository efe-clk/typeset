//! Islands: interactive parts of pages (`island()` of `@typeset/web` and of
//! the templates).
//!
//! An island is an element with the URL of its script (`data-island`), when
//! to load it (`data-load`) and the id of its props (`data-props`), a
//! `<script type="application/json">` in front of it; nothing inline runs,
//! so a strict Content-Security-Policy is kept. The runtime
//! (`assets/islands/runtime.js`) is published under `/assets/typeset/` and
//! loaded only by pages with an island. [`crate::passes::dedupe_scripts`]
//! drops what several islands of a page share.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

use serde_json::Value;
use typeset_assets::IslandProps;
use typeset_html::{Element, Node};
use typeset_typst::{Diagnostic, SourceLocation, content_hash};

use crate::render::RenderedPage;
use crate::site::{CompiledPage, SiteAsset};

/// The attribute every island has; also how a page with islands is known.
pub(crate) const ISLAND_ATTR: &str = "data-island";
/// The start of the `id` of the props' `<script>`.
pub(crate) const PROPS_ID_PREFIX: &str = "typeset-props-";

/// The runtime, as published: its path (`assets/typeset/islands.….js`) and
/// code, without the comments and indentation of the source.
pub(crate) static RUNTIME: LazyLock<(String, Arc<[u8]>)> = LazyLock::new(|| {
    let code: String = include_str!("../assets/islands/runtime.js")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("//"))
        .flat_map(|line| [line, "\n"])
        .collect();
    let path = format!(
        "{}/islands.{}.js",
        crate::math::DIR,
        &content_hash(code.as_bytes())[..10]
    );
    (path, code.into_bytes().into())
});

/// The runtime as a file of the site.
pub(crate) fn runtime_asset() -> SiteAsset {
    let (path, code) = &*RUNTIME;
    SiteAsset {
        url: format!("/{path}"),
        data: code.clone(),
    }
}

/// Whether a page's HTML has an island.
pub(crate) fn has_islands(html: &str) -> bool {
    html.contains(" data-island=\"")
}

/// A published script: its URL and its `integrity`, if sites want it.
#[derive(Debug, Clone)]
pub(crate) struct Loaded {
    pub url: String,
    pub integrity: Option<String>,
}

/// What an island's element needs from the assets.
pub(crate) struct Scripts {
    pub script: Loaded,
    /// The parts the script imports before it runs.
    pub parts: Vec<Loaded>,
    pub runtime: Loaded,
}

/// When an island is loaded.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Loading<'a> {
    pub load: &'a str,
    pub margin: Option<&'a str>,
    pub timeout: Option<u32>,
}

/// `element` as an island, with what goes before and after it. `props` is
/// JSON text.
pub(crate) fn nodes(
    element: Element,
    props: &str,
    loading: &Loading<'_>,
    scripts: &Scripts,
) -> Vec<Node> {
    let with = |element: Element, name: &'static str, value: Option<&str>| match value {
        Some(value) => element.attr(name, value),
        None => element,
    };
    let mut out = Vec::new();
    let mut element = element
        .attr(ISLAND_ATTR, &scripts.script.url)
        .attr("data-load", loading.load);
    element = with(element, "data-margin", loading.margin);
    if let Some(timeout) = loading.timeout {
        element = element.attr("data-timeout", timeout.to_string());
    }
    if props != "{}" {
        let id = &content_hash(props.as_bytes())[..10];
        element = element.attr("data-props", id);
        out.push(
            Element::new("script")
                .attr("type", "application/json")
                .attr("id", format!("{PROPS_ID_PREFIX}{id}"))
                .child(Node::Raw(typeset_typst::script_json(props)))
                .into(),
        );
    }
    // The others are fetched when they are needed.
    if loading.load == "load" {
        for part in scripts.parts.iter().chain([&scripts.script]) {
            let link = Element::new("link")
                .attr("rel", "modulepreload")
                .attr("href", &part.url);
            out.push(with(link, "integrity", part.integrity.as_deref()).into());
        }
    }
    out.push(element.into());
    let runtime = Element::new("script")
        .attr("type", "module")
        .attr("src", &scripts.runtime.url);
    out.push(with(runtime, "integrity", scripts.runtime.integrity.as_deref()).into());
    out
}

/// Checks the props of every island against its script's type: those of the
/// pages at their `island()` call, then those only in the rendered pages,
/// which are the templates'.
pub(crate) fn check_props(
    pages: &[CompiledPage],
    rendered: &[RenderedPage],
    assets: &typeset_assets::Assets,
    base: &str,
) -> Vec<Diagnostic> {
    typeset_html::guard::catch("while checking island props", || {
        check_props_unguarded(pages, rendered, assets, base)
    })
    .unwrap_or_else(|crash| {
        let mut error = Diagnostic::error(crash.to_string());
        error.hints.push(typeset_html::guard::REPORT.into());
        vec![error]
    })
}

fn check_props_unguarded(
    pages: &[CompiledPage],
    rendered: &[RenderedPage],
    assets: &typeset_assets::Assets,
    base: &str,
) -> Vec<Diagnostic> {
    /// Where an island is: at a call, or on the page with this URL.
    enum Place {
        Call(SourceLocation),
        Page(String),
    }
    let mut islands: Vec<IslandProps> = Vec::new();
    let mut places: Vec<Vec<Place>> = Vec::new();
    let mut index: HashMap<(String, String), usize> = HashMap::new();
    for call in pages.iter().flat_map(|page| &page.page.islands) {
        let Ok(Value::Object(props)) = serde_json::from_str(&call.props) else {
            continue;
        };
        let key = (call.script.clone(), Value::from(props.clone()).to_string());
        let at = *index.entry(key).or_insert_with(|| {
            islands.push(IslandProps {
                script: call.script.clone(),
                props,
            });
            places.push(Vec::new());
            places.len() - 1
        });
        // A list page and its further pages have the same calls.
        if let Some(location) = &call.location
            && !places[at]
                .iter()
                .any(|place| matches!(place, Place::Call(other) if other == location))
        {
            places[at].push(Place::Call(location.clone()));
        }
    }
    let logical: HashMap<String, &String> = assets
        .files
        .iter()
        .map(|(logical, file)| (format!("{base}/{}", file.path), logical))
        .collect();
    for page in rendered {
        for (url, props) in in_html(&page.html) {
            let Some(script) = logical.get(url) else {
                continue;
            };
            let Ok(Value::Object(props)) = serde_json::from_str(props) else {
                continue;
            };
            let key = ((*script).clone(), Value::from(props.clone()).to_string());
            index.entry(key).or_insert_with(|| {
                islands.push(IslandProps {
                    script: (*script).clone(),
                    props,
                });
                places.push(vec![Place::Page(page.url.clone())]);
                places.len() - 1
            });
        }
    }
    let problems = match assets.check_props(&islands) {
        Ok(problems) => problems,
        Err(message) => {
            return vec![Diagnostic::error(format!(
                "the props of islands could not be checked: {message}"
            ))];
        }
    };
    let mut diagnostics = Vec::new();
    for problem in problems {
        let script = &islands[problem.island].script;
        for place in &places[problem.island] {
            diagnostics.push(match place {
                Place::Call(location) => {
                    let mut error =
                        Diagnostic::error(format!("island `{script}`: {}", problem.message));
                    error.location = Some(location.clone());
                    error
                }
                Place::Page(url) => Diagnostic::error(format!(
                    "island `{script}` in the template of `{url}`: {}",
                    problem.message
                )),
            });
        }
    }
    diagnostics
}

/// The islands of a page's HTML: the URL of the script and the props.
fn in_html(html: &str) -> Vec<(&str, &str)> {
    let attribute = |tag: &'_ str, name: &str| -> Option<(usize, usize)> {
        let start = tag.find(&format!(" {name}=\""))? + name.len() + 3;
        Some((start, start + tag[start..].find('"')?))
    };
    let mut found = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find(" data-island=\"") {
        let tag = &rest[at..];
        // `media((width >= 800px))`: a `>` in an attribute ends nothing.
        let mut quoted = false;
        let end = tag
            .find(|c| {
                quoted ^= c == '"';
                c == '>' && !quoted
            })
            .unwrap_or(tag.len());
        let (tag, after) = tag.split_at(end);
        rest = after;
        let Some((start, end)) = attribute(tag, ISLAND_ATTR) else {
            continue;
        };
        let url = &tag[start..end];
        let props = attribute(tag, "data-props")
            .and_then(|(start, end)| {
                let opening = format!("id=\"{PROPS_ID_PREFIX}{}\">", &tag[start..end]);
                let json = &html[html.find(&opening)? + opening.len()..];
                json.split_once("</script>").map(|(json, _)| json)
            })
            .unwrap_or("{}");
        found.push((url, props));
    }
    found
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn the_runtime_stays_small() {
        let code = &RUNTIME.1;
        let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
        gzip.write_all(code).unwrap();
        let size = gzip.finish().unwrap().len();
        assert!(size < 1536, "{size} bytes");
        assert!(!String::from_utf8_lossy(code).contains("\n//"));
    }
}
