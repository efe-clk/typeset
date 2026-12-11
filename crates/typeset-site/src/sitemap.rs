//! `sitemap.xml` and `robots.txt`.
//!
//! - The sitemap lists every page, generated list and term pages included,
//!   except pages with `noindex: true` and pages whose `canonical` points
//!   elsewhere. `lastmod` is the page's `updated`, else its `date` (taken as
//!   UTC); generated pages have none.
//! - A page with translations lists them all, itself and `x-default`
//!   included, as `<xhtml:link rel="alternate" hreflang>`.
//! - Over 50,000 URLs (the protocol's limit) the sitemap is split into
//!   `sitemap-1.xml`, `sitemap-2.xml`, ... and `sitemap.xml` becomes their
//!   index.
//! - `robots.txt` allows everything and names the sitemap. A `robots.txt` in
//!   `static/` wins. Crawlers only read it at the root of a host, so it is
//!   not generated when `base_url` has a path (`https://example.com/blog/`).
//! - `[build] sitemap = false` and `robots = false` turn them off.

use std::fmt::Write as _;

use crate::config::Config;
use crate::feeds::{rfc3339, xml};
use crate::render::{GeneratedFile, RenderedPage};

/// The sitemap, at the root of the site.
pub const SITEMAP: &str = "sitemap.xml";

/// `robots.txt`, at the root of the site.
pub const ROBOTS: &str = "robots.txt";

/// The most URLs one sitemap file may have.
const MAX_URLS: usize = 50_000;

/// The sitemap and `robots.txt`, as configured. `static_robots`: whether
/// `static/` has a `robots.txt`.
pub(crate) fn generate(
    config: &Config,
    pages: &[RenderedPage],
    static_robots: bool,
) -> Vec<GeneratedFile> {
    let mut files = Vec::new();
    if config.build.sitemap {
        let mut urls: Vec<Url> = pages
            .iter()
            .filter(|page| page.sitemap)
            .map(|page| {
                (
                    absolute(config, &page.url),
                    page.lastmod.as_deref().map(lastmod),
                    page.alternates.clone(),
                )
            })
            .collect();
        urls.sort();
        urls.dedup_by(|a, b| a.0 == b.0);
        files.extend(sitemaps(config, &urls, MAX_URLS));
    }
    let at_host_root = config.base_url.path() == "/";
    if config.build.robots && !static_robots && at_host_root {
        let mut text = String::from("User-agent: *\nAllow: /\n");
        if config.build.sitemap {
            let _ = write!(text, "\nSitemap: {}\n", absolute(config, SITEMAP));
        }
        files.push(GeneratedFile {
            url: format!("/{ROBOTS}"),
            data: text,
            origin: format!("generated {ROBOTS}"),
        });
    }
    files
}

/// A URL of the sitemap: full URL, `lastmod`, alternates (language, full
/// URL).
type Url = (String, Option<String>, Vec<(String, String)>);

/// The sitemap files for `urls`, at most `max` URLs per file.
fn sitemaps(config: &Config, urls: &[Url], max: usize) -> Vec<GeneratedFile> {
    let origin = || format!("generated {SITEMAP}");
    if urls.len() <= max {
        return vec![GeneratedFile {
            url: format!("/{SITEMAP}"),
            data: urlset(urls),
            origin: origin(),
        }];
    }
    let mut files = Vec::new();
    let mut index = String::from(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
         <sitemapindex xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for (i, chunk) in urls.chunks(max).enumerate() {
        let url = format!("/sitemap-{}.xml", i + 1);
        let _ = writeln!(
            index,
            "<sitemap><loc>{}</loc></sitemap>",
            xml(&absolute(config, &url))
        );
        files.push(GeneratedFile {
            url,
            data: urlset(chunk),
            origin: origin(),
        });
    }
    index.push_str("</sitemapindex>\n");
    files.push(GeneratedFile {
        url: format!("/{SITEMAP}"),
        data: index,
        origin: origin(),
    });
    files
}

fn urlset(urls: &[Url]) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
         <urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\"",
    );
    if urls.iter().any(|(_, _, alternates)| !alternates.is_empty()) {
        out.push_str(" xmlns:xhtml=\"http://www.w3.org/1999/xhtml\"");
    }
    out.push_str(">\n");
    for (url, lastmod, alternates) in urls {
        let _ = write!(out, "<url><loc>{}</loc>", xml(url));
        if let Some(lastmod) = lastmod {
            let _ = write!(out, "<lastmod>{lastmod}</lastmod>");
        }
        for (lang, href) in alternates {
            let _ = write!(
                out,
                "<xhtml:link rel=\"alternate\" hreflang=\"{}\" href=\"{}\"/>",
                xml(lang),
                xml(href)
            );
        }
        out.push_str("</url>\n");
    }
    out.push_str("</urlset>\n");
    out
}

/// A date stays a date; a date with a time gets its zone (UTC).
fn lastmod(date: &str) -> String {
    if date.contains('T') {
        rfc3339(date)
    } else {
        date.to_owned()
    }
}

/// A URL relative to `base_url` as a full URL.
fn absolute(config: &Config, url: &str) -> String {
    config
        .base_url
        .join(url.trim_start_matches('/'))
        .map(String::from)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> Config {
        let options = crate::config::LoadOptions {
            default_profile: "production".into(),
            ..Default::default()
        };
        let text = "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/\"\n";
        Config::parse(text, &options).unwrap()
    }

    #[test]
    fn splits_large_sitemaps() {
        let urls: Vec<Url> = (1..=5)
            .map(|i| (format!("https://example.com/{i}/"), None, Vec::new()))
            .collect();
        let files = sitemaps(&config(), &urls, 2);
        let names: Vec<&str> = files.iter().map(|file| file.url.as_str()).collect();
        assert_eq!(
            names,
            [
                "/sitemap-1.xml",
                "/sitemap-2.xml",
                "/sitemap-3.xml",
                "/sitemap.xml"
            ]
        );
        assert!(files[2].data.contains("<loc>https://example.com/5/</loc>"));
        assert!(
            files[3]
                .data
                .contains("<sitemap><loc>https://example.com/sitemap-3.xml</loc></sitemap>")
        );
    }

    #[test]
    fn lastmod_has_a_zone_with_a_time() {
        assert_eq!(lastmod("2026-12-01"), "2026-12-01");
        assert_eq!(lastmod("2026-12-01T09:30:00"), "2026-12-01T09:30:00Z");
    }
}
