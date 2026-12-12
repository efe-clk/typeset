//! Taxonomies (`tags`, `categories`, and others from `site.toml`) and their
//! terms.
//!
//! - A taxonomy exists once per language that has terms. Its list page is at
//!   `/<taxonomy>/` (`/en/<taxonomy>/` in other languages), each term's page
//!   at `/<taxonomy>/<slug>/`.
//! - Term names become slugs with the same rules as headings and files, so
//!   `Typst` and `typst` are one term. Its name is the spelling of the first
//!   page (in path order) that uses it.
//! - Terms are ordered by slug; a term's pages newest first, like a
//!   collection sorted by date. With `paginate`, term pages are split like
//!   collections: `<url>page/2/`, ...

use std::collections::BTreeMap;

use crate::collections::{self, Order, SortBy};
use crate::config::{Config, Taxonomy as TaxonomyConfig};
use crate::site::IndexEntry;

/// A taxonomy in one language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Taxonomy {
    pub name: String,
    pub lang: String,
    /// The URL of the list of terms, relative to `base_url`.
    pub url: String,
    pub config: TaxonomyConfig,
    /// Ordered by slug.
    pub terms: Vec<Term>,
}

/// A term of a taxonomy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Term {
    pub name: String,
    pub slug: String,
    /// The URL of the (first) term page, relative to `base_url`.
    pub url: String,
    /// The pages with this term, newest first, as positions in the index.
    pub pages: Vec<usize>,
}

impl Taxonomy {
    /// Its name for people: `title` from `site.toml` in its language, else
    /// its name.
    pub fn title(&self) -> &str {
        self.config.title(&self.name, &self.lang)
    }
}

impl Term {
    /// How many term pages there are (at least one).
    pub fn page_count(&self, taxonomy: &Taxonomy) -> usize {
        collections::page_count(self.pages.len(), taxonomy.config.paginate)
    }

    /// The URL of term page `number` (1-based).
    pub fn page_url(&self, number: usize) -> String {
        collections::page_url(&self.url, number)
    }

    /// The pages on term page `number` (1-based).
    pub fn page_items(&self, taxonomy: &Taxonomy, number: usize) -> &[usize] {
        collections::page_items(&self.pages, taxonomy.config.paginate, number)
    }
}

/// The URL of the list of a taxonomy's terms in a language.
pub fn taxonomy_url(name: &str, lang: &str, config: &Config) -> String {
    if lang == config.default_lang {
        format!("/{name}/")
    } else {
        format!("/{lang}/{name}/")
    }
}

/// The URL of a term's page; `None` if the term has no letters or digits.
pub fn term_url(taxonomy: &str, term: &str, lang: &str, config: &Config) -> Option<String> {
    let slug = typeset_html::slug(term);
    (!slug.is_empty()).then(|| format!("{}{slug}/", taxonomy_url(taxonomy, lang, config)))
}

/// Collects the terms of every taxonomy from the site index.
pub fn build(entries: &[IndexEntry], config: &Config) -> Vec<Taxonomy> {
    // (taxonomy, lang) → slug → term. Entries are visited in path order, so
    // the first spelling is the one of the first page.
    let mut found: BTreeMap<(String, String), BTreeMap<String, Term>> = BTreeMap::new();
    let mut order: Vec<usize> = (0..entries.len()).collect();
    order.sort_by(|&a, &b| entries[a].path.cmp(&entries[b].path));
    for i in order {
        let entry = &entries[i];
        for (taxonomy, names) in &entry.terms {
            if !config.taxonomies.contains_key(taxonomy) {
                continue;
            }
            let terms = found
                .entry((taxonomy.clone(), entry.lang.clone()))
                .or_default();
            for name in names {
                let Some(url) = term_url(taxonomy, name, &entry.lang, config) else {
                    continue;
                };
                let slug = typeset_html::slug(name);
                let term = terms.entry(slug.clone()).or_insert_with(|| Term {
                    name: name.clone(),
                    slug,
                    url,
                    pages: Vec::new(),
                });
                if !term.pages.contains(&i) {
                    term.pages.push(i);
                }
            }
        }
    }

    found
        .into_iter()
        .map(|((name, lang), terms)| {
            let mut terms: Vec<Term> = terms.into_values().collect();
            for term in &mut terms {
                collections::sort_pages(&mut term.pages, entries, SortBy::Date, Order::Desc, &lang);
            }
            Taxonomy {
                url: taxonomy_url(&name, &lang, config),
                config: config.taxonomies[&name].clone(),
                name,
                lang,
                terms,
            }
        })
        .collect()
}
