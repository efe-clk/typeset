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

use std::sync::{Arc, LazyLock};

use typeset_html::{Element, Node};
use typeset_typst::content_hash;

use crate::site::SiteAsset;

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
