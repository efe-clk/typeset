//! Accessibility checks on a finished page (templates included).
//!
//! They find what a screen reader user would stumble over and what can be
//! found reliably in HTML alone:
//!
//! - the page has no language (`<html lang>`),
//! - an image has no `alt` attribute,
//! - heading levels skip one (`h2` followed by `h4`),
//! - a link has no text (nor `aria-label`, `title` or an image with `alt`).
//!
//! Images from Typst's `image()` without `alt` are already reported with
//! their source location while compiling, so they are left out here.

use scraper::{ElementRef, Html, Selector};

/// One problem on a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Problem {
    /// An `img` without `alt`, with its `src` as written.
    MissingAlt(String),
    /// Anything else, as a message.
    Other(String),
}

/// The accessibility problems of a parsed page, in document order.
pub(crate) fn problems(document: &Html) -> Vec<Problem> {
    let mut problems = Vec::new();
    let root = document.root_element();
    if root.value().name() == "html" && root.value().attr("lang").is_none_or(blank) {
        problems.push(Problem::Other(
            "the page has no language (`<html lang=\"...\">`)".into(),
        ));
    }

    for image in document.select(&selector("img")) {
        if image.value().attr("alt").is_none() {
            let src = image.value().attr("src").unwrap_or_default();
            problems.push(Problem::MissingAlt(src.to_owned()));
        }
    }

    let mut previous = None;
    for heading in document.select(&selector(
        "h1, h2, h3, h4, h5, h6, [role=heading][aria-level]",
    )) {
        let Some(level) = level(heading) else {
            continue;
        };
        if let Some(previous) = previous
            && level > previous + 1
        {
            problems.push(Problem::Other(format!(
                "heading levels skip from {} to {} at \"{}\"",
                previous,
                level,
                shorten(&text(heading))
            )));
        }
        previous = Some(level);
    }

    for link in document.select(&selector("a[href]")) {
        if !has_name(link) {
            problems.push(Problem::Other(format!(
                "the link to `{}` has no text for screen readers",
                link.value().attr("href").unwrap_or_default()
            )));
        }
    }
    problems
}

fn selector(css: &str) -> Selector {
    Selector::parse(css).expect("valid selector")
}

fn blank(text: &str) -> bool {
    text.trim().is_empty()
}

/// A heading's level: `h3` and `role="heading" aria-level="3"` are 3.
fn level(element: ElementRef<'_>) -> Option<u32> {
    let value = element.value();
    if let Some(level) = value.attr("aria-level") {
        return level.trim().parse().ok();
    }
    value.name().strip_prefix('h')?.parse().ok()
}

fn text(element: ElementRef<'_>) -> String {
    element
        .text()
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn shorten(text: &str) -> String {
    const MAX: usize = 60;
    if text.chars().count() <= MAX {
        return text.to_owned();
    }
    let short: String = text.chars().take(MAX - 1).collect();
    format!("{}…", short.trim_end())
}

/// Whether a link has an accessible name.
fn has_name(link: ElementRef<'_>) -> bool {
    let named = |element: ElementRef<'_>| {
        ["aria-label", "aria-labelledby", "title"]
            .iter()
            .any(|attr| element.value().attr(attr).is_some_and(|v| !blank(v)))
    };
    !blank(&text(link))
        || named(link)
        || link
            .select(&selector(
                "img[alt], svg[aria-label], [role=img][aria-label]",
            ))
            .any(|inner| {
                let value = inner.value();
                value
                    .attr("alt")
                    .or_else(|| value.attr("aria-label"))
                    .is_some_and(|v| !blank(v))
            })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(body: &str) -> Vec<Problem> {
        problems(&Html::parse_document(&format!(
            "<!doctype html><html lang=\"tr\"><body>{body}</body></html>"
        )))
    }

    fn other(message: &str) -> Problem {
        Problem::Other(message.into())
    }

    #[test]
    fn a_good_page_has_no_problems() {
        assert_eq!(
            check(
                "<h1>T</h1><h2>A</h2><h3>B</h3><h2>C</h2><img src=\"a.png\" alt=\"\">\
                 <a href=\"/\">Home</a><a href=\"/x\" aria-label=\"X\"></a>\
                 <a href=\"/y\"><img src=\"y.png\" alt=\"Y\"></a>\
                 <a href=\"/z\"><svg role=\"img\" aria-label=\"Z\"></svg></a>\
                 <div role=\"heading\" aria-level=\"3\">D</div>"
            ),
            []
        );
    }

    #[test]
    fn finds_every_problem() {
        assert_eq!(
            check(
                "<h1>T</h1><h3>Too   deep</h3><img src=\"a.png\">\
                 <a href=\"/x\"> </a><a href=\"/y\"><img src=\"y.png\" alt=\"\"></a>\
                 <h4>Fine</h4><div role=\"heading\" aria-level=\"7\">Seven</div>"
            ),
            [
                Problem::MissingAlt("a.png".into()),
                other("heading levels skip from 1 to 3 at \"Too deep\""),
                other("heading levels skip from 4 to 7 at \"Seven\""),
                other("the link to `/x` has no text for screen readers"),
                other("the link to `/y` has no text for screen readers"),
            ]
        );
    }

    #[test]
    fn a_page_without_language() {
        let document = Html::parse_document("<!doctype html><html><body>x</body></html>");
        assert_eq!(
            problems(&document),
            [other("the page has no language (`<html lang=\"...\">`)")]
        );
    }

    #[test]
    fn long_heading_texts_are_shortened() {
        let long = "word ".repeat(30);
        let found = check(&format!("<h2>A</h2><h4>{long}</h4>"));
        let Problem::Other(message) = &found[0] else {
            panic!()
        };
        assert!(message.ends_with("word…\""), "{message}");
        assert!(message.chars().count() < 120);
    }
}
