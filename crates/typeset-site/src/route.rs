//! URLs of pages.
//!
//! - `content/index.typ` → `/`, `content/news/index.typ` → `/news/`,
//!   `content/news/first.typ` → `/news/first/`.
//! - Pages in another language than the default get a language prefix:
//!   `/en/news/first/`.
//! - The frontmatter field `slug` replaces the file's segment.
//! - `404.typ` in the content folder (or a language folder) is the page
//!   servers show for unknown addresses: `/404.html`, `/en/404.html`.
//!
//! URLs are paths relative to the site's `base_url`, always starting with
//! `/` and ending with `/`, except `404.html`. Two pages with the same URL
//! are an error.

use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;

use crate::config::Config;
use crate::discover::Source;

/// The file name of the page for unknown addresses.
pub const NOT_FOUND: &str = "404.html";

/// Whether a page is the 404 page of its language: `content/404.typ`,
/// `content/en/404.typ`.
pub fn is_not_found(source: &Source) -> bool {
    source.dirs.is_empty() && source.name.as_deref() == Some("404")
}

/// The URL of a page, with the `slug` from its frontmatter, if any.
pub fn url(source: &Source, slug: Option<&str>, config: &Config) -> Result<String, String> {
    let mut segments: Vec<&str> = Vec::new();
    if source.lang != config.default_lang {
        segments.push(&source.lang);
    }
    if is_not_found(source) {
        if slug.is_some() {
            return Err(format!(
                "`slug` cannot be used in the 404 page; it is always at `{NOT_FOUND}`"
            ));
        }
        let mut url = String::from("/");
        for segment in segments {
            url.push_str(segment);
            url.push('/');
        }
        url.push_str(NOT_FOUND);
        return Ok(url);
    }
    segments.extend(source.dirs.iter().map(String::as_str));
    match (slug, &source.name) {
        (Some(_), None) => {
            return Err("`slug` cannot be used in an index page; rename its folder instead".into());
        }
        (Some(slug), Some(_)) => {
            let normalized = typeset_html::slug(slug);
            if normalized != slug {
                return Err(if normalized.is_empty() {
                    format!("the slug `{slug}` has no letters or digits")
                } else {
                    format!("the slug `{slug}` is not URL-friendly; use `{normalized}`")
                });
            }
            segments.push(slug);
        }
        (None, Some(name)) => segments.push(name),
        (None, None) => {}
    }

    let mut url = String::from("/");
    for segment in segments {
        url.push_str(segment);
        url.push('/');
    }
    Ok(url)
}

/// Several pages with the same URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    pub url: String,
    /// The pages, in path order.
    pub paths: Vec<PathBuf>,
}

impl fmt::Display for Conflict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "several pages have the URL `{}`:", self.url)?;
        for path in &self.paths {
            write!(f, " {}", crate::site::slash_path(path))?;
        }
        Ok(())
    }
}

/// Finds URLs used by more than one page, in URL order.
pub fn conflicts<'a>(routes: impl IntoIterator<Item = (&'a str, &'a PathBuf)>) -> Vec<Conflict> {
    let mut by_url: BTreeMap<&str, Vec<PathBuf>> = BTreeMap::new();
    for (url, path) in routes {
        by_url.entry(url).or_default().push(path.clone());
    }
    by_url
        .into_iter()
        .filter(|(_, paths)| paths.len() > 1)
        .map(|(url, mut paths)| {
            paths.sort();
            Conflict {
                url: url.to_owned(),
                paths,
            }
        })
        .collect()
}
