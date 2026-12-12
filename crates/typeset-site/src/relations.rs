//! How pages belong together: related pages, series, the pages before and
//! after one in its collection, and the pages that link to it. Also what is
//! counted in a page's own text: words, and the links to other pages.
//!
//! - Everything is worked out once, from the site index, the collections,
//!   the taxonomies and the links in the pages; `page()` and templates get
//!   the same.
//! - Only links somebody wrote count: those on a page that reads the site
//!   data (an archive, a list of the latest posts) do not. Their number
//!   depends on the data itself, which must be known before such a page is
//!   compiled.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rayon::prelude::*;
use typeset_html::Node;
use unicode_segmentation::UnicodeSegmentation;

use crate::collections::Collection;
use crate::config::Config;
use crate::links;
use crate::site::{CompiledPage, IndexEntry};
use crate::taxonomies::Taxonomy;

/// The taxonomy whose terms are series.
pub const SERIES: &str = "series";

/// How one page belongs with others, which are positions in the index.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Relations {
    /// The pages with the most terms in common, at most `[build] related
    /// limit`; ties newest first, then by path.
    pub related: Vec<usize>,
    pub series: Option<Series>,
    /// The pages before and after it in its collection's order.
    pub previous: Option<usize>,
    pub next: Option<usize>,
    /// The pages that link to it, in URL order.
    pub backlinks: Vec<usize>,
}

/// The series of a page: the first term of its `series`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Series {
    pub name: String,
    pub slug: String,
    /// The URL of the term's page, relative to `base_url`.
    pub url: String,
    /// Its pages in reading order: by `series_order`, then those without
    /// one, oldest first.
    pub pages: Arc<Vec<usize>>,
    /// Where the page is in `pages`.
    pub index: usize,
}

impl Series {
    pub fn previous(&self) -> Option<usize> {
        self.index.checked_sub(1).map(|i| self.pages[i])
    }

    pub fn next(&self) -> Option<usize> {
        self.pages.get(self.index + 1).copied()
    }
}

/// The relations of every page of the index, in its order.
pub(crate) fn build(
    entries: &[IndexEntry],
    pages: &[&CompiledPage],
    collections: &[Collection],
    taxonomies: &[Taxonomy],
    config: &Config,
) -> Vec<Relations> {
    let mut all = vec![Relations::default(); entries.len()];
    for collection in collections {
        for pair in collection.pages.windows(2) {
            all[pair[0]].next = Some(pair[1]);
            all[pair[1]].previous = Some(pair[0]);
        }
    }
    for (i, series) in series(entries, taxonomies) {
        all[i].series = Some(series);
    }
    let related = related(entries, taxonomies, config);
    for (relations, related) in all.iter_mut().zip(related) {
        relations.related = related;
    }
    for (from, to) in written_links(entries, pages) {
        all[to].backlinks.push(from);
    }
    all
}

/// Every page that is in a series.
fn series(entries: &[IndexEntry], taxonomies: &[Taxonomy]) -> Vec<(usize, Series)> {
    let mut found = Vec::new();
    for taxonomy in taxonomies.iter().filter(|t| t.name == SERIES) {
        for term in &taxonomy.terms {
            // A page belongs to the first series it names.
            let mut pages: Vec<usize> = term
                .pages
                .iter()
                .copied()
                .filter(|&i| {
                    let first = entries[i].terms.get(SERIES).and_then(|names| names.first());
                    first.is_some_and(|name| typeset_html::slug(name) == term.slug)
                })
                .collect();
            pages.sort_by_key(|&i| {
                let entry = &entries[i];
                let order = entry.series_order;
                (
                    (order.is_none(), order),
                    (entry.date.is_none(), &entry.date),
                    &entry.path,
                )
            });
            let pages = Arc::new(pages);
            for (index, &i) in pages.iter().enumerate() {
                let series = Series {
                    name: term.name.clone(),
                    slug: term.slug.clone(),
                    url: term.url.clone(),
                    pages: pages.clone(),
                    index,
                };
                found.push((i, series));
            }
        }
    }
    found
}

/// The related pages of every page.
fn related(entries: &[IndexEntry], taxonomies: &[Taxonomy], config: &Config) -> Vec<Vec<usize>> {
    let limit = config.build.related.limit;
    let by = config.related_by();
    // The lists of pages each page is on, one per term.
    let mut lists: Vec<Vec<&[usize]>> = vec![Vec::new(); entries.len()];
    if limit > 0 {
        for taxonomy in taxonomies.iter().filter(|t| by.contains(&t.name)) {
            for term in &taxonomy.terms {
                for &i in &term.pages {
                    lists[i].push(&term.pages);
                }
            }
        }
    }
    // Newest first, then by path: the order of pages with as many terms in
    // common.
    let mut order: Vec<usize> = (0..entries.len()).collect();
    order.sort_by_key(|&i| (Reverse(&entries[i].date), &entries[i].path));
    let mut rank = vec![0; entries.len()];
    for (position, &i) in order.iter().enumerate() {
        rank[i] = position;
    }
    lists
        .par_iter()
        .enumerate()
        .map(|(i, lists)| {
            let mut common: HashMap<usize, usize> = HashMap::new();
            for &other in lists.iter().copied().flatten() {
                if other != i {
                    *common.entry(other).or_default() += 1;
                }
            }
            let mut found: Vec<(usize, usize)> = common.into_iter().collect();
            found.sort_unstable_by_key(|&(other, count)| (Reverse(count), rank[other]));
            found.truncate(limit);
            found.into_iter().map(|(other, _)| other).collect()
        })
        .collect()
}

/// The links between pages, each pair once, sorted: (from, to).
fn written_links(entries: &[IndexEntry], pages: &[&CompiledPage]) -> Vec<(usize, usize)> {
    let mut by_path = HashMap::new();
    let mut by_url = HashMap::new();
    for (i, entry) in entries.iter().enumerate() {
        by_path.insert(entry.path.as_str(), i);
        by_url.insert(entry.url.trim_end_matches('/'), i);
    }
    let mut found = Vec::new();
    for page in pages.iter().filter(|page| !page.reads_site_data) {
        let path = crate::site::slash_path(&page.source.path);
        let Some(&from) = by_path.get(path.as_str()) else {
            continue;
        };
        for link in &page.links {
            let to = match link {
                Link::Page(path) => by_path.get(crate::site::slash_path(path).as_str()),
                Link::Url(url) => by_url.get(url.trim_end_matches('/')),
            };
            if let Some(&to) = to
                && to != from
            {
                found.push((from, to));
            }
        }
    }
    found.sort_unstable();
    found.dedup();
    found
}

/// A link to somewhere on the site.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Link {
    /// `page-link`: the source file, relative to the site root.
    Page(PathBuf),
    /// A path on the site, without `base_url`'s path: `/about/`.
    Url(String),
}

/// The links to the site in a page's HTML as it was compiled, each once.
pub(crate) fn links_of(nodes: &[Node], page_path: &Path) -> Vec<Link> {
    fn walk(nodes: &[Node], page_path: &Path, found: &mut Vec<Link>) {
        for node in nodes {
            let Node::Element(element) = node else {
                continue;
            };
            if element.tag().as_str() == "a"
                && let Some(href) = element.get_attr("href")
            {
                if let Some(target) = links::page_target(href, page_path) {
                    found.extend(target.map(Link::Page));
                } else if href.starts_with('/') && !href.starts_with("//") {
                    let end = href.find(['#', '?']).unwrap_or(href.len());
                    found.push(Link::Url(href[..end].to_owned()));
                }
            }
            walk(element.child_nodes(), page_path, found);
        }
    }
    let mut found = Vec::new();
    walk(nodes, page_path, &mut found);
    found.sort_unstable();
    found.dedup();
    found
}

/// How many words a page's HTML has. Scripts, drawings, equations and
/// unchecked HTML have none; in Chinese and Japanese each character is one.
pub(crate) fn count_words(nodes: &[Node]) -> usize {
    fn collect(nodes: &[Node], text: &mut String) {
        for node in nodes {
            match node {
                Node::Text(part) => text.push_str(part),
                Node::Element(element) => {
                    let tag = element.tag().as_str();
                    if matches!(tag, "script" | "style" | "svg" | "math" | "template") {
                        continue;
                    }
                    // Inside a word there can only be text-level elements.
                    let apart = !matches!(
                        tag,
                        "a" | "abbr"
                            | "b"
                            | "cite"
                            | "code"
                            | "del"
                            | "em"
                            | "i"
                            | "ins"
                            | "kbd"
                            | "mark"
                            | "s"
                            | "small"
                            | "span"
                            | "strong"
                            | "sub"
                            | "sup"
                            | "u"
                    );
                    if apart {
                        text.push('\n');
                    }
                    collect(element.child_nodes(), text);
                    if apart {
                        text.push('\n');
                    }
                }
                _ => {}
            }
        }
    }
    let mut text = String::new();
    collect(nodes, &mut text);
    text.unicode_words().count()
}

#[cfg(test)]
mod tests {
    use typeset_html::Element;

    use super::*;

    #[test]
    fn counts_words() {
        let count = |nodes: &[Node]| count_words(nodes);
        let p = |text: &str| Node::from(Element::new("p").text(text));
        assert_eq!(count(&[]), 0);
        assert_eq!(count(&[p("One, two — don't!"), p("Dört")]), 4);
        assert_eq!(count(&[p("日本語")]), 3);
        let split = Element::new("p")
            .text("wo")
            .child(Element::new("em").text("rd"))
            .child(Element::new("svg").text("not this"))
            .child(Element::new("br"))
            .text("two");
        assert_eq!(count(&[split.into()]), 2);
    }

    #[test]
    fn finds_links_to_the_site() {
        let a = |href: &str| Node::from(Element::new("a").attr("href", href).text("x"));
        let nodes = [
            a("/about/#team"),
            a("/about/?x=1"),
            a("//cdn.example.com/x"),
            a("https://example.com/"),
            a("#top"),
            a("typeset-page:../x.typ#y"),
            a("typeset-page:../../../../x.typ"),
        ];
        assert_eq!(
            links_of(&nodes, Path::new("content/blog/a.typ")),
            [
                Link::Page("content/x.typ".into()),
                Link::Url("/about/".into())
            ]
        );
    }
}
