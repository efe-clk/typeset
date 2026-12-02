//! URLs of pages.
//!
//! - `content/index.typ` → `/`, `content/news/index.typ` → `/news/`,
//!   `content/news/first.typ` → `/news/first/`.
//! - Pages in another language than the default get a language prefix:
//!   `/en/news/first/`.
//! - The frontmatter field `slug` replaces the file's segment.
//!
//! URLs are paths relative to the site's `base_url`, always starting and
//! ending with `/`. Two pages with the same URL are an error.

use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;

use crate::config::Config;
use crate::discover::Source;

/// The URL of a page, with the `slug` from its frontmatter, if any.
pub fn url(source: &Source, slug: Option<&str>, config: &Config) -> Result<String, String> {
    let mut segments: Vec<&str> = Vec::new();
    if source.lang != config.default_lang {
        segments.push(&source.lang);
    }
    segments.extend(source.dirs.iter().map(String::as_str));
    match (slug, &source.name) {
        (Some(_), None) => {
            return Err("`slug` cannot be used in an index page; rename its folder instead".into());
        }
        (Some(slug), Some(_)) => {
            let normalized = tfw_html::slug(slug);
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
            write!(f, " {}", path.display())?;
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
