//! Feeds: Atom 1.0, RSS 2.0 and JSON Feed 1.1.
//!
//! - A collection with `feed = true` gets a feed in every language it
//!   exists in, next to its list page: `/news/atom.xml`, `/news/rss.xml`,
//!   `/news/feed.json`. A taxonomy with `feed = true` gives every term one:
//!   `/tags/typst/atom.xml`. `[feeds]` in `site.toml` chooses the formats
//!   and how many pages a feed shows.
//! - A feed shows the newest pages first, by `date`, whatever order the
//!   collection has. Pages without a date come last.
//! - Every link is absolute, and the content is the page's whole body, not
//!   minified, with every URL in it absolute.
//! - Dates have no time zone in Typst; feeds take them as UTC. A page's
//!   `updated` defaults to its `date`, a feed's to the newest of its pages
//!   (or the build time, if no page has a date).

use std::collections::HashMap;
use std::fmt::Write as _;

use rayon::prelude::*;
use serde_json::{Map, Value, json};
use url::Url;

use crate::collections::{self, Order, SortBy};
use crate::config::{Config, FeedFormat};
use crate::passes;
use crate::render::GeneratedFile;
use crate::site::{Compilation, CompiledPage, IndexEntry, slash_path};

/// What typeset names itself in feeds.
const GENERATOR: &str = "typeset";

impl FeedFormat {
    /// The file name, next to the list page.
    pub fn file_name(self) -> &'static str {
        match self {
            Self::Atom => "atom.xml",
            Self::Rss => "rss.xml",
            Self::Json => "feed.json",
        }
    }

    /// The media type, for `<link rel="alternate" type>`.
    pub fn media_type(self) -> &'static str {
        match self {
            Self::Atom => "application/atom+xml",
            Self::Rss => "application/rss+xml",
            Self::Json => "application/feed+json",
        }
    }
}

/// A list of pages that gets feeds: a collection or a term, in a language.
#[derive(Debug, Clone)]
pub(crate) struct FeedSource {
    /// Where the feed comes from, for error messages:
    /// ``collection `news` (tr)``.
    pub origin: String,
    pub title: String,
    /// The list page's summary, if it has one.
    pub description: Option<String>,
    pub lang: String,
    /// The URL of the list page, relative to `base_url`; the feeds are
    /// next to it.
    pub url: String,
    /// The pages, as positions in the site index.
    pub pages: Vec<usize>,
    /// A term's feeds belong to the term page only; a collection's to every
    /// page in its language.
    pub term: bool,
}

impl FeedSource {
    /// The URL of the feed in `format`, relative to `base_url`.
    pub fn feed_url(&self, format: FeedFormat) -> String {
        format!("{}{}", self.url, format.file_name())
    }
}

/// The collections and terms that get feeds.
pub(crate) fn sources(config: &Config, compilation: &Compilation) -> Vec<FeedSource> {
    let mut sources = Vec::new();
    for collection in compilation.collections.iter().filter(|c| c.config.feed) {
        let list_page = collection.list_page.as_ref().and_then(|path| {
            compilation
                .pages
                .iter()
                .find(|page| &page.source.path == path)
        });
        let name = list_page
            .and_then(|page| page.meta.title.clone())
            .or_else(|| collection.config.title.clone())
            .unwrap_or_else(|| collection.name.clone());
        sources.push(FeedSource {
            origin: format!("collection `{}` ({})", collection.name, collection.lang),
            title: format!("{} – {name}", config.title(&collection.lang)),
            description: list_page.and_then(|page| page.meta.summary.clone()),
            lang: collection.lang.clone(),
            url: collection.url.clone(),
            pages: collection.pages.clone(),
            term: false,
        });
    }
    for taxonomy in compilation.taxonomies.iter().filter(|t| t.config.feed) {
        for term in &taxonomy.terms {
            sources.push(FeedSource {
                origin: format!("{} term `{}` ({})", taxonomy.name, term.name, taxonomy.lang),
                title: format!("{} – {}", config.title(&taxonomy.lang), term.name),
                description: None,
                lang: taxonomy.lang.clone(),
                url: term.url.clone(),
                pages: term.pages.clone(),
                term: true,
            });
        }
    }
    sources
}

/// Every feed file of every source. `now` is the build time
/// (`YYYY-MM-DDTHH:MM:SS`, UTC).
pub(crate) fn generate(
    config: &Config,
    compilation: &Compilation,
    sources: &[FeedSource],
    now: &str,
) -> Vec<GeneratedFile> {
    let entries = &compilation.index.pages;
    let compiled: HashMap<String, &CompiledPage> = compilation
        .pages
        .iter()
        .map(|page| (slash_path(&page.source.path), page))
        .collect();
    // Each feed's newest pages.
    let chosen: Vec<Vec<usize>> = sources
        .par_iter()
        .map(|source| {
            let mut pages = source.pages.clone();
            collections::sort_pages(&mut pages, entries, SortBy::Date, Order::Desc, &source.lang);
            pages.truncate(config.feeds.limit);
            pages
        })
        .collect();
    // The absolute HTML of each page, made once even if it is in several
    // feeds.
    let mut needed: Vec<usize> = chosen.iter().flatten().copied().collect();
    needed.sort_unstable();
    needed.dedup();
    let contents: HashMap<usize, String> = needed
        .into_par_iter()
        .map(|i| {
            let entry = &entries[i];
            let html = compiled
                .get(&entry.path)
                .map(|page| content(page, &absolute(config, &entry.url)))
                .unwrap_or_default();
            (i, html)
        })
        .collect();
    sources
        .par_iter()
        .zip(&chosen)
        .flat_map_iter(|(source, pages)| {
            let items: Vec<Item> = pages
                .iter()
                .map(|&i| {
                    let entry = &entries[i];
                    let permalink = absolute(config, &entry.url);
                    Item::new(entry, config, permalink, contents[&i].clone())
                })
                .collect();
            let updated = items
                .iter()
                .filter_map(|item| item.updated.clone())
                .max()
                .unwrap_or_else(|| format!("{now}Z"));
            let feed = Feed {
                source,
                home: absolute(config, &source.url),
                author: config
                    .author
                    .as_deref()
                    .unwrap_or(config.title(&source.lang)),
                updated,
                items,
            };
            config
                .feeds
                .formats
                .iter()
                .map(|&format| {
                    let self_url = absolute(config, &source.feed_url(format));
                    let data = match format {
                        FeedFormat::Atom => feed.atom(&self_url),
                        FeedFormat::Rss => feed.rss(&self_url),
                        FeedFormat::Json => feed.json(&self_url),
                    };
                    GeneratedFile {
                        url: source.feed_url(format),
                        data,
                        origin: format!("{} feed of {}", format.file_name(), source.origin),
                    }
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// A URL relative to `base_url` as a full URL.
fn absolute(config: &Config, url: &str) -> String {
    config
        .base_url
        .join(url.trim_start_matches('/'))
        .map(String::from)
        .unwrap_or_default()
}

/// A page's body as HTML with absolute URLs.
fn content(page: &CompiledPage, permalink: &str) -> String {
    let mut body = page.page.body.clone();
    passes::without_scripts(&mut body);
    if let Ok(base) = Url::parse(permalink) {
        passes::absolute(&mut body, &base);
    }
    typeset_html::serialize(&body)
}

struct Feed<'a> {
    source: &'a FeedSource,
    /// The list page's full URL.
    home: String,
    author: &'a str,
    /// RFC 3339.
    updated: String,
    items: Vec<Item>,
}

struct Item {
    title: String,
    /// The page's full URL; also its id.
    url: String,
    summary: Option<String>,
    content: String,
    /// RFC 3339.
    published: Option<String>,
    updated: Option<String>,
    /// The page's terms of every taxonomy.
    categories: Vec<String>,
    /// The page's own authors; empty if they are the feed's.
    authors: Vec<String>,
}

impl Item {
    fn new(entry: &IndexEntry, config: &Config, url: String, content: String) -> Self {
        let published = entry.date.as_deref().map(rfc3339);
        let mut categories: Vec<String> = Vec::new();
        for taxonomy in config.taxonomies.keys() {
            for name in entry.terms.get(taxonomy).into_iter().flatten() {
                if !categories.contains(name) {
                    categories.push(name.clone());
                }
            }
        }
        // Pages without their own `author` have the site's, which is the
        // feed's.
        let inherited = entry.authors.iter().eq(config.author.iter());
        Self {
            authors: if inherited {
                Vec::new()
            } else {
                entry.authors.clone()
            },
            title: entry.title.clone().unwrap_or_else(|| url.clone()),
            summary: entry.summary.clone(),
            content,
            updated: entry.updated.as_deref().map(rfc3339).or(published.clone()),
            published,
            categories,
            url,
        }
    }
}

impl Feed<'_> {
    fn atom(&self, self_url: &str) -> String {
        let source = self.source;
        let mut out = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n");
        let _ = writeln!(
            out,
            "<feed xmlns=\"http://www.w3.org/2005/Atom\" xml:lang=\"{}\">",
            xml(&source.lang)
        );
        let _ = writeln!(out, "<title>{}</title>", xml(&source.title));
        if let Some(description) = &source.description {
            let _ = writeln!(out, "<subtitle>{}</subtitle>", xml(description));
        }
        let _ = writeln!(
            out,
            "<link href=\"{}\" rel=\"self\" type=\"application/atom+xml\"/>",
            xml(self_url)
        );
        let _ = writeln!(
            out,
            "<link href=\"{}\" rel=\"alternate\" type=\"text/html\"/>",
            xml(&self.home)
        );
        let _ = writeln!(out, "<id>{}</id>", xml(&self.home));
        let _ = writeln!(out, "<updated>{}</updated>", self.updated);
        let _ = writeln!(out, "<author><name>{}</name></author>", xml(self.author));
        let _ = writeln!(out, "<generator>{GENERATOR}</generator>");
        for item in &self.items {
            out.push_str("<entry>\n");
            let _ = writeln!(out, "<title type=\"text\">{}</title>", xml(&item.title));
            let _ = writeln!(
                out,
                "<link href=\"{}\" rel=\"alternate\" type=\"text/html\"/>",
                xml(&item.url)
            );
            let _ = writeln!(out, "<id>{}</id>", xml(&item.url));
            if let Some(published) = &item.published {
                let _ = writeln!(out, "<published>{published}</published>");
            }
            let updated = item.updated.as_deref().unwrap_or(&self.updated);
            let _ = writeln!(out, "<updated>{updated}</updated>");
            for author in &item.authors {
                let _ = writeln!(out, "<author><name>{}</name></author>", xml(author));
            }
            for category in &item.categories {
                let _ = writeln!(out, "<category term=\"{}\"/>", xml(category));
            }
            if let Some(summary) = &item.summary {
                let _ = writeln!(out, "<summary type=\"text\">{}</summary>", xml(summary));
            }
            let _ = writeln!(
                out,
                "<content type=\"html\" xml:base=\"{}\">{}</content>",
                xml(&item.url),
                xml(&item.content)
            );
            out.push_str("</entry>\n");
        }
        out.push_str("</feed>\n");
        out
    }

    fn rss(&self, self_url: &str) -> String {
        let source = self.source;
        let mut out = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n");
        out.push_str(
            "<rss version=\"2.0\" xmlns:atom=\"http://www.w3.org/2005/Atom\" \
             xmlns:content=\"http://purl.org/rss/1.0/modules/content/\" \
             xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n<channel>\n",
        );
        let _ = writeln!(out, "<title>{}</title>", xml(&source.title));
        let _ = writeln!(out, "<link>{}</link>", xml(&self.home));
        let description = source.description.as_deref().unwrap_or(&source.title);
        let _ = writeln!(out, "<description>{}</description>", xml(description));
        let _ = writeln!(out, "<language>{}</language>", xml(&source.lang));
        if let Some(date) = rfc822(&self.updated) {
            let _ = writeln!(out, "<lastBuildDate>{date}</lastBuildDate>");
        }
        let _ = writeln!(out, "<generator>{GENERATOR}</generator>");
        let _ = writeln!(
            out,
            "<atom:link href=\"{}\" rel=\"self\" type=\"application/rss+xml\"/>",
            xml(self_url)
        );
        for item in &self.items {
            out.push_str("<item>\n");
            let _ = writeln!(out, "<title>{}</title>", xml(&item.title));
            let _ = writeln!(out, "<link>{}</link>", xml(&item.url));
            let _ = writeln!(out, "<guid isPermaLink=\"true\">{}</guid>", xml(&item.url));
            if let Some(date) = item.published.as_deref().and_then(rfc822) {
                let _ = writeln!(out, "<pubDate>{date}</pubDate>");
            }
            // RSS's own `<author>` wants an email address.
            for author in &item.authors {
                let _ = writeln!(out, "<dc:creator>{}</dc:creator>", xml(author));
            }
            for category in &item.categories {
                let _ = writeln!(out, "<category>{}</category>", xml(category));
            }
            // The summary as the description if there is one, the content
            // otherwise; the content always in `content:encoded`.
            let description = item.summary.as_deref().unwrap_or(&item.content);
            let _ = writeln!(out, "<description>{}</description>", xml(description));
            let _ = writeln!(
                out,
                "<content:encoded>{}</content:encoded>",
                xml(&item.content)
            );
            out.push_str("</item>\n");
        }
        out.push_str("</channel>\n</rss>\n");
        out
    }

    fn json(&self, self_url: &str) -> String {
        let source = self.source;
        let mut feed = Map::new();
        feed.insert("version".into(), "https://jsonfeed.org/version/1.1".into());
        feed.insert("title".into(), source.title.clone().into());
        feed.insert("home_page_url".into(), self.home.clone().into());
        feed.insert("feed_url".into(), self_url.into());
        if let Some(description) = &source.description {
            feed.insert("description".into(), description.clone().into());
        }
        feed.insert("authors".into(), json!([{ "name": self.author }]));
        feed.insert("language".into(), source.lang.clone().into());
        let items: Vec<Value> = self
            .items
            .iter()
            .map(|item| {
                let mut out = Map::new();
                out.insert("id".into(), item.url.clone().into());
                out.insert("url".into(), item.url.clone().into());
                out.insert("title".into(), item.title.clone().into());
                out.insert("content_html".into(), item.content.clone().into());
                if let Some(summary) = &item.summary {
                    out.insert("summary".into(), summary.clone().into());
                }
                if let Some(published) = &item.published {
                    out.insert("date_published".into(), published.clone().into());
                }
                if let Some(updated) = &item.updated {
                    out.insert("date_modified".into(), updated.clone().into());
                }
                if !item.authors.is_empty() {
                    let authors: Vec<Value> = item
                        .authors
                        .iter()
                        .map(|name| json!({ "name": name }))
                        .collect();
                    out.insert("authors".into(), Value::Array(authors));
                }
                if !item.categories.is_empty() {
                    out.insert("tags".into(), json!(item.categories));
                }
                Value::Object(out)
            })
            .collect();
        feed.insert("items".into(), Value::Array(items));
        let mut text =
            serde_json::to_string_pretty(&Value::Object(feed)).expect("feeds are plain data");
        text.push('\n');
        text
    }
}

/// Text for XML content and attribute values: `& < > " '` escaped, and
/// characters XML 1.0 does not allow left out.
pub(crate) fn xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\t' | '\n' | '\r' => out.push(c),
            '\u{0}'..='\u{1F}' | '\u{FFFE}' | '\u{FFFF}' => {}
            _ => out.push(c),
        }
    }
    out
}

/// `2026-12-01` or `2026-12-01T09:30:00` (UTC) as RFC 3339:
/// `2026-12-01T00:00:00Z`.
pub(crate) fn rfc3339(date: &str) -> String {
    if date.contains('T') {
        format!("{date}Z")
    } else {
        format!("{date}T00:00:00Z")
    }
}

/// An RFC 3339 time in UTC (as [`rfc3339`] makes them) as RFC 822, for RSS:
/// `Tue, 01 Dec 2026 00:00:00 +0000`. `None` if it cannot be read.
fn rfc822(date: &str) -> Option<String> {
    const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let (day, time) = date.strip_suffix('Z')?.split_once('T')?;
    let mut parts = day.splitn(3, '-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: i64 = parts.next()?.parse().ok()?;
    let day: i64 = parts.next()?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || !(0..=9999).contains(&year) {
        return None;
    }
    // Days since 1970-01-01 (Howard Hinnant's algorithm); that was a Thursday.
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(format!(
        "{}, {day:02} {} {year:04} {time} +0000",
        DAYS[days.rem_euclid(7) as usize],
        MONTHS[month as usize - 1]
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(rfc3339("2026-12-01"), "2026-12-01T00:00:00Z");
        assert_eq!(rfc3339("2026-12-01T09:30:05"), "2026-12-01T09:30:05Z");
        assert_eq!(
            rfc822("2026-12-01T09:30:05Z").unwrap(),
            "Tue, 01 Dec 2026 09:30:05 +0000"
        );
        assert_eq!(
            rfc822("1970-01-01T00:00:00Z").unwrap(),
            "Thu, 01 Jan 1970 00:00:00 +0000"
        );
        assert_eq!(
            rfc822("2000-02-29T23:59:59Z").unwrap(),
            "Tue, 29 Feb 2000 23:59:59 +0000"
        );
        assert_eq!(rfc822("garbage"), None);
    }

    #[test]
    fn escapes_xml() {
        assert_eq!(
            xml("a & <b> \"c\" 'd'\u{0}\u{C}\n"),
            "a &amp; &lt;b&gt; &quot;c&quot; &apos;d&apos;\n"
        );
    }
}
