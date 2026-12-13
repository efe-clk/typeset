//! What is wrong on the site's pages, in a form programs can act on.
//!
//! The build's errors and warnings tell people the same, in words; the admin
//! panel uses this to say it in its own words and to help correct it.

use std::fmt;

use serde::Serialize;
use typeset_typst::Diagnostic;

use crate::discover::Source;

/// A page that did not compile.
#[derive(Debug, Clone)]
pub struct FailedPage {
    pub source: Source,
    /// Its title and URL, as far as its frontmatter says them in plain text.
    pub title: Option<String>,
    pub url: String,
    pub errors: Vec<Diagnostic>,
}

/// A problem, with the pages that have it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageProblem {
    pub problem: Problem,
    /// The URLs of the pages, in order.
    pub pages: Vec<String>,
    /// The one of the build's errors or warnings that says it.
    pub diagnostic: Diagnostic,
}

/// What is wrong.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Problem {
    /// A link into the site that leads nowhere, as it is in the HTML.
    BrokenLink { target: String, why: String },
    /// A `page-link` to a page that is not there or not published, as it is
    /// in the source.
    BrokenPageLink { target: String, why: String },
    /// An `<img>` without `alt`, by its `src`. (Images of Typst's `image()`
    /// are reported while compiling, with their place in the source.)
    MissingAlt { src: String },
    /// `h2` followed by `h4`.
    HeadingSkip { from: u32, to: u32, heading: String },
    /// A link nobody can read out: it has no text.
    NamelessLink { target: String },
    /// The page does not say its language.
    NoLanguage,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BrokenLink { target, why } => write!(f, "broken link `{target}` ({why})"),
            Self::BrokenPageLink { target, why } => write!(f, "page-link to `{target}`: {why}"),
            Self::MissingAlt { src } => write!(
                f,
                "accessibility: the image `{src}` has no alternative text (`alt`)"
            ),
            Self::HeadingSkip { from, to, heading } => write!(
                f,
                "accessibility: heading levels skip from {from} to {to} at \"{heading}\""
            ),
            Self::NamelessLink { target } => write!(
                f,
                "accessibility: the link to `{target}` has no text for screen readers"
            ),
            Self::NoLanguage => {
                f.write_str("accessibility: the page has no language (`<html lang=\"...\">`)")
            }
        }
    }
}
