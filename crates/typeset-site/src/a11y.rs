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

use crate::problems::Problem;

/// The accessibility problems of a parsed page, in document order.
pub(crate) fn problems(document: &Html) -> Vec<Problem> {
    let mut problems = Vec::new();
    let root = document.root_element();
    if root.value().name() == "html" && root.value().attr("lang").is_none_or(blank) {
        problems.push(Problem::NoLanguage);
    }

    for image in document.select(&selector("img")) {
        if image.value().attr("alt").is_none() {
            let src = image.value().attr("src").unwrap_or_default().to_owned();
            problems.push(Problem::MissingAlt { src });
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
            problems.push(Problem::HeadingSkip {
                from: previous,
                to: level,
                heading: shorten(&text(heading)),
            });
        }
        previous = Some(level);
    }

    for link in document.select(&selector("a[href]")) {
        if !has_name(link) {
            problems.push(Problem::NamelessLink {
                target: link.value().attr("href").unwrap_or_default().to_owned(),
            });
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

    fn skip(from: u32, to: u32, heading: &str) -> Problem {
        Problem::HeadingSkip {
            from,
            to,
            heading: heading.into(),
        }
    }

    fn nameless(target: &str) -> Problem {
        Problem::NamelessLink {
            target: target.into(),
        }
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
                Problem::MissingAlt {
                    src: "a.png".into()
                },
                skip(1, 3, "Too deep"),
                skip(4, 7, "Seven"),
                nameless("/x"),
                nameless("/y"),
            ]
        );
    }

    #[test]
    fn a_page_without_language() {
        let document = Html::parse_document("<!doctype html><html><body>x</body></html>");
        assert_eq!(problems(&document), [Problem::NoLanguage]);
    }

    #[test]
    fn long_heading_texts_are_shortened() {
        let long = "word ".repeat(30);
        let found = check(&format!("<h2>A</h2><h4>{long}</h4>"));
        let Problem::HeadingSkip { heading, .. } = &found[0] else {
            panic!()
        };
        assert!(heading.ends_with("word…"), "{heading}");
        assert!(heading.chars().count() <= 60);
    }
}
