//! Translations: the same page in the site's other languages.
//!
//! - Pages with the same frontmatter `translation_key` translate each other.
//! - A page without one is linked by its source path below `content/` and
//!   the language folder, language suffix removed: `content/about.typ`,
//!   `content/en/about.typ` and `content/about.en.typ` are one page.
//! - Two pages of one language with the same `translation_key` are an error.

use std::borrow::Borrow;
use std::collections::BTreeMap;

use serde::Serialize;

use crate::config::Config;
use crate::discover::Source;
use crate::site::{self, CompiledPage, slash_path};

/// The same page in another language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Translation {
    pub lang: String,
    /// The URL, relative to `base_url`.
    pub url: String,
    pub title: Option<String>,
    /// Whether search engines may index it: not `noindex`, and its
    /// canonical URL is its own.
    #[serde(skip)]
    pub indexable: bool,
}

/// What links a page to its translations.
fn key(source: &Source, translation_key: Option<&str>) -> String {
    match translation_key {
        Some(key) => format!("key:{key}"),
        None => {
            let mut path = source.dirs.join("/");
            path.push('/');
            path.push_str(source.name.as_deref().unwrap_or_default());
            format!("path:{path}")
        }
    }
}

/// Whether search engines may index the page.
pub(crate) fn indexable(page: &CompiledPage, config: &Config) -> bool {
    if page.meta.noindex || page.url.ends_with(crate::route::NOT_FOUND) {
        return false;
    }
    match &page.meta.canonical {
        None => true,
        Some(canonical) => {
            let own = config.base_url.join(page.url.trim_start_matches('/'));
            match (site::canonical_url(canonical, config), own) {
                (Ok(canonical), Ok(own)) => canonical == own.as_str(),
                _ => false,
            }
        }
    }
}

/// The translations of every page, in the order of `pages`; each list in
/// the order of `languages` in `site.toml`. Of two pages of one language
/// with the same key, the first in `pages` is taken.
pub(crate) fn find<P: Borrow<CompiledPage>>(pages: &[P], config: &Config) -> Vec<Vec<Translation>> {
    let pages: Vec<&CompiledPage> = pages.iter().map(Borrow::borrow).collect();
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, page) in pages.iter().enumerate() {
        let key = key(&page.source, page.meta.translation_key.as_deref());
        groups.entry(key).or_default().push(i);
    }
    let mut out = vec![Vec::new(); pages.len()];
    for members in groups.values() {
        for &i in members {
            let lang = &pages[i].source.lang;
            out[i] = config
                .languages
                .iter()
                .filter(|other| *other != lang)
                .filter_map(|other| members.iter().find(|&&j| pages[j].source.lang == *other))
                .map(|&j| Translation {
                    lang: pages[j].source.lang.clone(),
                    url: pages[j].url.clone(),
                    title: pages[j].meta.title.clone(),
                    indexable: indexable(pages[j], config),
                })
                .collect();
        }
    }
    out
}

/// An error for each `translation_key` used by two pages of one language.
pub(crate) fn conflicts(pages: &[CompiledPage]) -> Vec<String> {
    let mut seen: BTreeMap<(&str, &str), Vec<&CompiledPage>> = BTreeMap::new();
    for page in pages {
        if let Some(key) = page.meta.translation_key.as_deref() {
            seen.entry((key, page.source.lang.as_str()))
                .or_default()
                .push(page);
        }
    }
    seen.into_iter()
        .filter(|(_, pages)| pages.len() > 1)
        .map(|((key, lang), pages)| {
            let paths: Vec<String> = pages
                .iter()
                .map(|page| format!("`{}`", slash_path(&page.source.path)))
                .collect();
            format!(
                "{} have the same `translation_key` (`{key}`) in one language (`{lang}`); \
                 a page has at most one translation per language",
                paths.join(", ")
            )
        })
        .collect()
}
