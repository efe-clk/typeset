//! `build.minify`: the blog's pages minified mean the same as written.

use std::path::Path;

use scraper::{Html, Node};
use typeset_site::config::Override;
use typeset_site::output::OutputFile;
use typeset_site::{LoadOptions, Site, SiteOptions};

fn pages(minify: bool) -> Vec<(String, String)> {
    let options = SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            overrides: vec![Override::new("test", "build.minify", minify)],
            ..LoadOptions::default()
        },
        offline: true,
        now: Some(1_798_761_600),
        cache: false,
        ..SiteOptions::default()
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/sites/blog");
    let build = Site::load(&root, &options).unwrap().build();
    assert!(build.succeeded(), "{:#?}", build.errors);
    build
        .output
        .unwrap()
        .files
        .into_iter()
        .filter_map(|(path, file)| match file {
            OutputFile::Page { html, .. } => Some((path, html.to_string())),
            _ => None,
        })
        .collect()
}

/// What a page means: every element with its attributes, in order, every
/// text with white space collapsed (white space alone left out), and the
/// exact text inside `pre` and `code`.
fn meaning(html: &str) -> Vec<String> {
    let document = Html::parse_document(html);
    let mut out = Vec::new();
    for node in document.tree.nodes() {
        match node.value() {
            Node::Element(element) => {
                let attrs: Vec<String> = element
                    .attrs()
                    .map(|(name, value)| format!("{name}={value:?}"))
                    .collect();
                out.push(format!("<{} {}>", element.name(), attrs.join(" ")));
            }
            Node::Text(text) => {
                let verbatim = node.ancestors().any(|a| {
                    a.value()
                        .as_element()
                        .is_some_and(|e| matches!(e.name(), "pre" | "code" | "script" | "style"))
                });
                if verbatim {
                    out.push(format!("verbatim {:?}", &**text));
                } else if !text.trim().is_empty() {
                    out.push(text.split_whitespace().collect::<Vec<_>>().join(" "));
                }
            }
            _ => {}
        }
    }
    out
}

#[test]
fn minified_pages_mean_the_same() {
    let plain = pages(false);
    let minified = pages(true);
    assert_eq!(plain.len(), minified.len());
    for ((path, plain), (_, minified)) in plain.iter().zip(&minified) {
        assert_eq!(meaning(plain), meaning(minified), "{path}");
        assert!(minified.len() < plain.len(), "{path}");
    }
    // A code block is in the blog, so `pre` was really exercised.
    assert!(minified.iter().any(|(_, html)| html.contains("<pre")));
}
