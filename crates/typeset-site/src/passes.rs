//! Passes over the HTML of compiled pages.
//!
//! - [`root_relative`]: links and sources starting with `/` are paths on the
//!   site; they get the path of `base_url` in front, and files the page uses
//!   (images) get their published URL.
//! - [`toc`]: the table of contents, from the headings.
//! - [`absolute`]: every URL made absolute, for feeds.
//!
//! Page links (`page-link`) are resolved in [`crate::links`]; repeated SVG
//! definitions are removed by `typeset-typst` already.

use std::collections::HashMap;

use serde::Serialize;
use typeset_html::{AttrName, Element, Node};
use typeset_typst::{Diagnostic, Island};
use unicode_normalization::UnicodeNormalization;

use crate::islands::{self, Loaded, Loading};

/// Where a file a page uses is published, relative to `base_url`: its path in
/// the project, without `content/` for files in the content folder
/// (`/content/news/photo.jpg` → `/news/photo.jpg`, next to the page).
pub fn asset_url(src: &str) -> String {
    match src.strip_prefix("/content/") {
        Some(rest) => format!("/{rest}"),
        None => src.to_owned(),
    }
}

/// Rewrites `href` and `src` values that are paths on the site (starting with
/// `/` but not `//`): files in `assets` (by their `src`) get their published
/// URL, and every such path gets `base` (the path of `base_url`, `""` or
/// `/blog`) in front.
pub(crate) fn root_relative(nodes: &mut [Node], base: &str, assets: &HashMap<&str, String>) {
    for node in nodes {
        let Node::Element(element) = node else {
            continue;
        };
        for name in ["href", "src", islands::ISLAND_ATTR] {
            let Some(value) = element.get_attr(name) else {
                continue;
            };
            if !value.starts_with('/') || value.starts_with("//") {
                continue;
            }
            let path = assets
                .get(value)
                .cloned()
                .unwrap_or_else(|| value.to_owned());
            let rewritten = format!("{base}{path}");
            element.set_attr(AttrName::new(name).expect("valid name"), rewritten);
        }
        root_relative(element.child_nodes_mut(), base, assets);
    }
}

/// A placeholder for one of the page's own scripts (`script()` of
/// `@typeset/web`, `scripts` in the frontmatter), resolved by [`scripts`].
pub(crate) fn script_placeholder(logical: &str) -> Node {
    Element::new("script")
        .attr(typeset_typst::SCRIPT_ATTR, logical)
        .into()
}

/// Turns the page's script placeholders into the published scripts: a
/// `<link rel="modulepreload">` for each part it imports, then
/// `<script type="module" src>`, as the template function `script()`
/// writes them. Paths start with `/`, for [`root_relative`]. A script
/// already on the page is not added again. Returns the scripts that do not
/// exist.
pub(crate) fn scripts(nodes: &mut Vec<Node>, assets: &typeset_assets::Assets) -> Vec<String> {
    let mut missing = Vec::new();
    let mut seen = std::collections::HashSet::new();
    scripts_in(nodes, assets, &mut seen, &mut missing);
    missing
}

fn scripts_in(
    nodes: &mut Vec<Node>,
    assets: &typeset_assets::Assets,
    seen: &mut std::collections::HashSet<String>,
    missing: &mut Vec<String>,
) {
    let mut out = Vec::with_capacity(nodes.len());
    for mut node in std::mem::take(nodes) {
        let Node::Element(element) = &mut node else {
            out.push(node);
            continue;
        };
        let Some(logical) = element.get_attr(typeset_typst::SCRIPT_ATTR) else {
            scripts_in(element.child_nodes_mut(), assets, seen, missing);
            out.push(node);
            continue;
        };
        let logical = logical.trim_start_matches('/').to_owned();
        if !seen.insert(logical.clone()) {
            continue;
        }
        let Some(path) = assets.path(&logical) else {
            missing.push(logical);
            continue;
        };
        let with_integrity = |element: Element, path: &str| match assets.integrity.get(path) {
            Some(value) => element.attr("integrity", value.as_str()),
            None => element,
        };
        for part in assets.preload.get(&logical).into_iter().flatten() {
            let link = Element::new("link")
                .attr("rel", "modulepreload")
                .attr("href", format!("/{part}"));
            out.push(with_integrity(link, part).into());
        }
        let script = Element::new("script")
            .attr("type", "module")
            .attr("src", format!("/{path}"));
        out.push(with_integrity(script, path).into());
    }
    *nodes = out;
}

/// Turns the placeholders of the page's `island()` calls into islands
/// ([`islands::nodes`]); `load` is the page's `islands_load`. Paths start
/// with `/`, for [`root_relative`]. Returns the calls whose script does
/// not exist.
pub(crate) fn islands(
    nodes: &mut Vec<Node>,
    calls: &[Island],
    assets: &typeset_assets::Assets,
    load: Option<&str>,
) -> Vec<Diagnostic> {
    let mut errors = Vec::new();
    if !calls.is_empty() {
        islands_in(nodes, calls, assets, load.unwrap_or("load"), &mut errors);
    }
    errors
}

fn islands_in(
    nodes: &mut Vec<Node>,
    calls: &[Island],
    assets: &typeset_assets::Assets,
    load: &str,
    errors: &mut Vec<Diagnostic>,
) {
    let mut out = Vec::with_capacity(nodes.len());
    for mut node in std::mem::take(nodes) {
        let Node::Element(element) = &mut node else {
            out.push(node);
            continue;
        };
        islands_in(element.child_nodes_mut(), calls, assets, load, errors);
        let Some(call) = element
            .get_attr(typeset_typst::ISLAND_ATTR)
            .and_then(|index| calls.get(index.parse::<usize>().ok()?))
        else {
            out.push(node);
            continue;
        };
        let loaded = |path: &str| Loaded {
            url: format!("/{path}"),
            integrity: assets.integrity.get(path).cloned(),
        };
        let Some(path) = assets.path(&call.script) else {
            let mut error = Diagnostic::error(format!(
                "island: there is no `assets/{}`, or it could not be compiled",
                call.script
            ));
            error.location.clone_from(&call.location);
            errors.push(error);
            continue;
        };
        let scripts = islands::Scripts {
            script: loaded(path),
            parts: assets
                .preload
                .get(&call.script)
                .into_iter()
                .flatten()
                .map(|part| loaded(part))
                .collect(),
            runtime: loaded(&islands::RUNTIME.0),
        };
        let element = without_attrs(element, |name| name == typeset_typst::ISLAND_ATTR);
        let loading = Loading {
            load: call.load.as_deref().unwrap_or(load),
            margin: call.margin.as_deref(),
            timeout: call.timeout,
        };
        out.extend(islands::nodes(element, &call.props, &loading, &scripts));
    }
    *nodes = out;
}

/// The element without the attributes `leave_out` names. Its children are
/// taken from it.
fn without_attrs(element: &mut Element, leave_out: impl Fn(&str) -> bool) -> Element {
    let mut kept = Element::with_tag(element.tag().clone());
    for (name, value) in element.attrs() {
        if !leave_out(name.as_str()) {
            kept.set_attr(name.clone(), value.clone());
        }
    }
    kept.children(std::mem::take(element.child_nodes_mut()))
}

/// Drops the repeats of typeset's own module scripts and preloads in a rendered
/// page: a page script and the template's `script()` may load the same
/// script or shared chunk, which the page then loads once. The same for the
/// props of islands.
pub(crate) fn dedupe_scripts(html: &str) -> String {
    const OPENINGS: [&str; 3] = [
        "<script type=\"application/json\" id=\"typeset-props-",
        "<link rel=\"modulepreload\" href=\"",
        "<script type=\"module\" src=\"",
    ];
    let mut seen = std::collections::HashSet::new();
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some((start, opening)) = OPENINGS
        .iter()
        .filter_map(|opening| rest.find(opening).map(|start| (start, *opening)))
        .min()
    {
        out.push_str(&rest[..start]);
        let tag = &rest[start..];
        let mut end = tag.find('>').map_or(tag.len(), |end| end + 1);
        // JSON there has no `<`: the next one ends the script.
        if opening.starts_with("<script")
            && let Some(close) = tag[end..].find('<')
            && tag[end + close..].starts_with("</script>")
        {
            end += close + "</script>".len();
        }
        let (tag, after) = tag.split_at(end);
        if seen.insert(tag) {
            out.push_str(tag);
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

/// Leaves out every `<script>`, its preloads and what makes an element an
/// island, for feeds: readers run none.
pub(crate) fn without_scripts(nodes: &mut Vec<Node>) {
    nodes.retain(|node| {
        let Node::Element(element) = node else {
            return true;
        };
        match element.tag().as_str() {
            "script" => false,
            "link" => element.get_attr("rel") != Some("modulepreload"),
            _ => true,
        }
    });
    for node in nodes {
        if let Node::Element(element) = node {
            if element.get_attr(islands::ISLAND_ATTR).is_some() {
                *element = without_attrs(element, |name| {
                    name == islands::ISLAND_ATTR
                        || ["data-load", "data-margin", "data-timeout", "data-props"]
                            .contains(&name)
                });
            }
            without_scripts(element.child_nodes_mut());
        }
    }
}

/// Makes every link and source absolute, resolved against `page` (the
/// page's full URL), for feeds: readers show the HTML away from the site.
/// SVG and MathML are left alone: their `href="#id"` points into the same
/// element, wherever it is shown. Raw HTML (`raw-html`) is not rewritten.
pub(crate) fn absolute(nodes: &mut [Node], page: &url::Url) {
    for node in nodes {
        let Node::Element(element) = node else {
            continue;
        };
        if matches!(element.tag().as_str(), "svg" | "math") {
            continue;
        }
        for name in ["href", "src", "poster", "cite", "data", "action"] {
            let Some(value) = element.get_attr(name) else {
                continue;
            };
            if let Some(resolved) = resolve(value, page) {
                element.set_attr(attr(name), resolved);
            }
        }
        if let Some(srcset) = element.get_attr("srcset") {
            let candidates: Vec<String> = srcset
                .split(',')
                .map(|candidate| {
                    let candidate = candidate.trim();
                    let (url, descriptor) = candidate
                        .split_once(char::is_whitespace)
                        .unwrap_or((candidate, ""));
                    let url = resolve(url, page).unwrap_or_else(|| url.to_owned());
                    if descriptor.is_empty() {
                        url
                    } else {
                        format!("{url} {}", descriptor.trim())
                    }
                })
                .collect();
            element.set_attr(attr("srcset"), candidates.join(", "));
        }
        absolute(element.child_nodes_mut(), page);
    }
}

/// `value` resolved against `page`, unless it is empty or already absolute.
fn resolve(value: &str, page: &url::Url) -> Option<String> {
    if value.is_empty() || url::Url::parse(value).is_ok() {
        return None;
    }
    page.join(value).ok().map(String::from)
}

/// The smaller and AVIF versions of an image, by URL relative to
/// `base_url`, with their widths.
#[derive(Debug, Clone, Default)]
pub(crate) struct Picture {
    /// The width of the original.
    pub width: u32,
    pub original: Vec<(String, u32)>,
    pub avif: Vec<(String, u32)>,
}

/// Where a variant of the image at `url` is published:
/// `/news/photo.jpg` → `/news/photo-480w.jpg` or `/news/photo-480w.avif`.
pub(crate) fn variant_url(url: &str, variant: &typeset_assets::Variant) -> String {
    let (stem, extension) = url.rsplit_once('.').unwrap_or((url, ""));
    let extension = match variant.format {
        typeset_assets::VariantFormat::Avif => "avif",
        typeset_assets::VariantFormat::Original => extension,
    };
    format!("{stem}-{}w.{extension}", variant.width)
}

/// Turns `<img>`s of images with variants (keys: `src` with the base path)
/// into `<picture>`s: an AVIF `<source>` and a `srcset` on the `<img>`,
/// both with `sizes` from the image's width.
pub(crate) fn pictures(nodes: &mut [Node], base: &str, pictures: &HashMap<String, Picture>) {
    for node in nodes {
        let Node::Element(element) = node else {
            continue;
        };
        let picture = (element.tag().as_str() == "img")
            .then(|| element.get_attr("src"))
            .flatten()
            .and_then(|src| pictures.get(src));
        let Some(picture) = picture else {
            pictures_in(element, base, pictures);
            continue;
        };
        let src = element.get_attr("src").unwrap_or_default().to_owned();
        let width = element
            .get_attr("width")
            .and_then(|w| w.parse::<u32>().ok())
            .unwrap_or(picture.width);
        let sizes = format!("(max-width: {width}px) 100vw, {width}px");
        let srcset = |list: &[(String, u32)], full: Option<&str>| {
            let mut entries: Vec<String> = list
                .iter()
                .map(|(url, w)| format!("{base}{url} {w}w"))
                .collect();
            if let Some(full) = full {
                entries.push(format!("{full} {}w", picture.width));
            }
            entries.join(", ")
        };
        let mut img = element.clone();
        if !picture.original.is_empty() {
            img.set_attr(attr("srcset"), srcset(&picture.original, Some(&src)));
            img.set_attr(attr("sizes"), sizes.clone());
        }
        if picture.avif.is_empty() {
            *element = img;
            continue;
        }
        let source = Element::new("source")
            .attr("type", "image/avif")
            .attr("srcset", srcset(&picture.avif, None))
            .attr("sizes", sizes);
        *node = Node::Element(Element::new("picture").child(source).child(img));
    }
}

fn pictures_in(element: &mut Element, base: &str, map: &HashMap<String, Picture>) {
    pictures(element.child_nodes_mut(), base, map);
}

fn attr(name: &str) -> AttrName {
    AttrName::new(name).expect("valid name")
}

/// An entry of a page's table of contents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TocEntry {
    /// The HTML heading level: 2 for `<h2>` (Typst level 1), and so on.
    pub level: u32,
    /// The heading's `id`, for `#id` links.
    pub id: String,
    /// The heading's text, without its number.
    pub title: String,
    /// The heading's number, if it is numbered (`1.2`).
    pub number: Option<String>,
    /// Headings of deeper levels until the next heading of this level.
    pub children: Vec<TocEntry>,
}

/// The table of contents of a page: its headings with an `id`, nested by
/// level. Headings inside `<nav>` (a Typst outline's own title) are left out.
pub fn toc(nodes: &[Node]) -> Vec<TocEntry> {
    let mut entries = Vec::new();
    collect(nodes, &mut entries);
    entries
}

fn collect(nodes: &[Node], out: &mut Vec<TocEntry>) {
    for node in nodes {
        let Node::Element(element) = node else {
            continue;
        };
        let tag = element.tag().as_str();
        if tag == "nav" {
            continue;
        }
        let level = match tag {
            "h2" | "h3" | "h4" | "h5" | "h6" => tag[1..].parse().ok(),
            "div" if element.get_attr("role") == Some("heading") => {
                element.get_attr("aria-level").and_then(|l| l.parse().ok())
            }
            _ => None,
        };
        match (level, element.get_attr("id")) {
            (Some(level), Some(id)) => {
                let mut title = String::new();
                let mut number = None;
                heading_text(element.child_nodes(), &mut title, &mut number);
                insert(
                    out,
                    TocEntry {
                        level,
                        id: id.to_owned(),
                        title: title.trim().to_owned(),
                        number,
                        children: Vec::new(),
                    },
                );
            }
            _ => collect(element.child_nodes(), out),
        }
    }
}

/// Adds `entry` below the last entry of a lower level, or at the end.
fn insert(list: &mut Vec<TocEntry>, entry: TocEntry) {
    match list.last_mut() {
        Some(last) if entry.level > last.level => insert(&mut last.children, entry),
        _ => list.push(entry),
    }
}

/// The text of a heading; its `<span class="heading-number">` goes into
/// `number`. Math counts with its text alternative (`alt`); MathML without
/// one with its text, styled letters made plain (`𝑥` → `x`).
fn heading_text(nodes: &[Node], title: &mut String, number: &mut Option<String>) {
    for node in nodes {
        match node {
            Node::Text(text) => title.push_str(text),
            Node::Element(element) if is_number(element) => {
                let mut text = String::new();
                heading_text(element.child_nodes(), &mut text, &mut None);
                *number = Some(text.trim().to_owned());
            }
            Node::Element(element) if element.tag().as_str() == "svg" => {
                title.push_str(element.get_attr("aria-label").unwrap_or_default());
            }
            Node::Element(element) if element.tag().as_str() == "math" => {
                if let Some(label) = element.get_attr("aria-label") {
                    title.push_str(label);
                } else {
                    let mut text = String::new();
                    heading_text(element.child_nodes(), &mut text, &mut None);
                    title.extend(text.nfkc());
                }
            }
            Node::Element(element) => heading_text(element.child_nodes(), title, number),
            Node::Raw(_) => {}
        }
    }
}

fn is_number(element: &Element) -> bool {
    element.tag().as_str() == "span" && element.get_attr("class") == Some("heading-number")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_module_scripts_and_preloads_are_dropped() {
        let html = "<head><link rel=\"modulepreload\" href=\"/c.js\">\
                    <script type=\"module\" src=\"/a.js\"></script></head>\
                    <body><p>x</p><link rel=\"modulepreload\" href=\"/c.js\">\
                    <script type=\"module\" src=\"/b.js\"></script>\
                    <script type=\"module\" src=\"/a.js\"></script></body>";
        assert_eq!(
            dedupe_scripts(html),
            "<head><link rel=\"modulepreload\" href=\"/c.js\">\
             <script type=\"module\" src=\"/a.js\"></script></head>\
             <body><p>x</p><script type=\"module\" src=\"/b.js\"></script></body>"
        );
    }

    #[test]
    fn resolves_page_scripts_and_feeds_drop_them() {
        let mut assets = typeset_assets::Assets::default();
        assets.files.insert(
            "js/a.ts".into(),
            typeset_assets::Published {
                path: "assets/js/a.1234567890.js".into(),
                data: std::sync::Arc::from(&b""[..]),
            },
        );
        assets.preload.insert(
            "js/a.ts".into(),
            vec!["assets/chunks/s.0987654321.js".into()],
        );
        let mut nodes = vec![
            Element::new("div")
                .child(script_placeholder("js/a.ts"))
                .child(script_placeholder("/js/a.ts"))
                .into(),
            script_placeholder("js/missing.ts"),
        ];
        assert_eq!(
            scripts(&mut nodes, &assets),
            vec!["js/missing.ts".to_owned()]
        );
        assert_eq!(
            typeset_html::serialize(&nodes),
            "<div><link rel=\"modulepreload\" href=\"/assets/chunks/s.0987654321.js\">\
             <script type=\"module\" src=\"/assets/js/a.1234567890.js\"></script></div>"
        );
        without_scripts(&mut nodes);
        assert_eq!(typeset_html::serialize(&nodes), "<div></div>");
    }

    #[test]
    fn asset_urls() {
        assert_eq!(asset_url("/content/news/a.jpg"), "/news/a.jpg");
        assert_eq!(asset_url("/images/logo.svg"), "/images/logo.svg");
        assert_eq!(
            asset_url("/_typeset/packages/preview/x/1.0.0/a.png"),
            "/_typeset/packages/preview/x/1.0.0/a.png"
        );
    }

    #[test]
    fn rewrites_site_paths() {
        let mut nodes = vec![
            Element::new("a").attr("href", "/about/").into(),
            Element::new("a").attr("href", "https://x.org/").into(),
            Element::new("a").attr("href", "//cdn.org/x").into(),
            Element::new("a").attr("href", "#top").into(),
            Element::new("p")
                .child(Element::new("img").attr("src", "/content/a.png"))
                .into(),
        ];
        let assets = HashMap::from([("/content/a.png", "/a.png".to_owned())]);
        root_relative(&mut nodes, "/blog", &assets);
        assert_eq!(
            typeset_html::serialize(&nodes),
            "<a href=\"/blog/about/\"></a><a href=\"https://x.org/\"></a>\
             <a href=\"//cdn.org/x\"></a><a href=\"#top\"></a>\
             <p><img src=\"/blog/a.png\"></p>"
        );
    }

    #[test]
    fn makes_urls_absolute() {
        let mut nodes = vec![
            Element::new("a").attr("href", "/blog/about/").into(),
            Element::new("a").attr("href", "#fn-1").into(),
            Element::new("a").attr("href", "https://x.org").into(),
            Element::new("a").attr("href", "mailto:a@b.org").into(),
            Element::new("img")
                .attr("src", "/blog/a.jpg")
                .attr("srcset", "/blog/a-480w.jpg 480w, /blog/a.jpg 900w")
                .into(),
            Element::new("svg")
                .child(Element::new("use").attr("href", "#g1"))
                .into(),
        ];
        let page = url::Url::parse("https://example.com/blog/news/first/").unwrap();
        absolute(&mut nodes, &page);
        assert_eq!(
            typeset_html::serialize(&nodes),
            "<a href=\"https://example.com/blog/about/\"></a>\
             <a href=\"https://example.com/blog/news/first/#fn-1\"></a>\
             <a href=\"https://x.org\"></a><a href=\"mailto:a@b.org\"></a>\
             <img src=\"https://example.com/blog/a.jpg\" srcset=\"https://example.com/blog/a-480w.jpg 480w, \
             https://example.com/blog/a.jpg 900w\"><svg><use href=\"#g1\"></use></svg>"
        );
    }
}
