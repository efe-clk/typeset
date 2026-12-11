//! Search engines and link previews: Open Graph and Twitter cards.
//!
//! - A page's preview image is its frontmatter `image`, else `[seo] image`.
//!   `image` is an absolute http(s) URL, a site path (`/images/card.png`,
//!   under `base_url`) or a path relative to the page's file
//!   (`card.jpg`); a file is published like the images of pages, at
//!   `/news/card.jpg` next to the page.
//! - Pages with a `date` are articles (`og:type` `article`, with their
//!   dates, authors and terms); every other page is a `website`.
//! - The card is `summary_large_image` with an image, `summary` without.
//! - `og:locale` is written only for languages with a region (`en-US` →
//!   `en_US`); a region is never guessed.
//! - JSON-LD: the home page of a language is a `WebSite`, a dated page an
//!   `Article`; every other page has a `BreadcrumbList` (home, then each
//!   folder above it that is a page, then itself).

use std::path::{Component, Path};

use serde_json::{Value as Json, json};
use url::Url;

use crate::config::Config;
use crate::feeds::rfc3339;

/// Where a frontmatter `image` points.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ImageRef {
    /// A full URL.
    Url(String),
    /// A file of the project, relative to the site root, `/`-separated:
    /// `content/news/card.jpg`.
    File(String),
}

/// Reads a frontmatter `image` of the page at `source` (relative to the
/// site root).
pub(crate) fn image_ref(image: &str, source: &Path, config: &Config) -> Result<ImageRef, String> {
    let wrong = |why: &str| {
        format!(
            "frontmatter field `image` must be an absolute http(s) URL, a site path starting \
             with `/` or a path relative to the page's file; `{image}` {why}"
        )
    };
    if image.trim().is_empty() {
        return Err(wrong("is empty"));
    }
    if image.starts_with("//") || image.contains('\\') {
        return Err(wrong("is none of these"));
    }
    if let Some(path) = image.strip_prefix('/') {
        return config
            .base_url
            .join(path)
            .map(String::from)
            .map(ImageRef::Url)
            .map_err(|_| wrong("is not a valid path"));
    }
    if let Ok(url) = Url::parse(image) {
        return if matches!(url.scheme(), "http" | "https") && url.has_host() {
            Ok(ImageRef::Url(url.into()))
        } else {
            Err(wrong("is none of these"))
        };
    }
    // A path relative to the page's folder, which must stay in the site.
    let mut parts: Vec<String> = Vec::new();
    let folder = source.parent().unwrap_or(Path::new(""));
    for component in folder.join(image).components() {
        match component {
            Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
            Component::CurDir => {}
            Component::ParentDir => {
                if parts.pop().is_none() {
                    return Err(wrong("leads out of the site"));
                }
            }
            Component::RootDir | Component::Prefix(_) => return Err(wrong("is none of these")),
        }
    }
    if parts.is_empty() {
        return Err(wrong("is not a file"));
    }
    Ok(ImageRef::File(parts.join("/")))
}

/// The full URL of `[seo] image`, if set.
pub(crate) fn default_image(config: &Config) -> Option<String> {
    let image = config.seo.image.as_deref()?;
    let path = image.strip_prefix('/').unwrap_or(image);
    config.base_url.join(path).ok().map(String::from)
}

/// `og:locale` for a language: `en-US` → `en_US`; `None` without a region.
pub(crate) fn locale(lang: &str) -> Option<String> {
    let (language, region) = lang.split_once('-')?;
    (region.len() == 2 && region.chars().all(|c| c.is_ascii_alphabetic()))
        .then(|| format!("{language}_{}", region.to_ascii_uppercase()))
}

/// What a page tells search engines and link previews.
pub(crate) struct PageSeo<'a> {
    pub title: Option<&'a str>,
    pub description: Option<&'a str>,
    pub lang: &'a str,
    /// The full URL of the preview image, if any.
    pub image: Option<&'a str>,
    /// ISO 8601; a page with a date is an article.
    pub date: Option<&'a str>,
    pub updated: Option<&'a str>,
    pub authors: &'a [String],
    /// The page's terms of every taxonomy.
    pub tags: Vec<&'a str>,
}

/// `page.seo` in templates.
pub(crate) fn page_json(page: &PageSeo<'_>, config: &Config) -> Json {
    let article = page.date.is_some();
    let mut tags: Vec<&str> = Vec::new();
    if article {
        for tag in &page.tags {
            if !tags.contains(tag) {
                tags.push(tag);
            }
        }
    }
    json!({
        "type": if article { "article" } else { "website" },
        "title": page.title.unwrap_or(config.title(page.lang)),
        "description": page.description,
        "image": page.image,
        "locale": locale(page.lang),
        "published": page.date.map(rfc3339),
        "modified": page.updated.or(page.date).map(rfc3339),
        "authors": page.authors,
        "tags": tags,
        "twitter_card": if page.image.is_some() { "summary_large_image" } else { "summary" },
        "twitter_site": config.seo.twitter,
    })
}

/// What JSON-LD needs besides [`PageSeo`].
pub(crate) struct LinkedData<'a> {
    /// The page's canonical URL.
    pub canonical: &'a str,
    /// Whether it is the home page of its language.
    pub home: bool,
    /// Name and full URL of the pages above this one, from the home page
    /// down, without the page itself.
    pub ancestors: Vec<(String, String)>,
}

/// The page's JSON-LD, ready for `<script type="application/ld+json">`:
/// `<`, `>` and `&` are escaped, so it can never end the script. Empty if
/// there is nothing to say.
pub(crate) fn json_ld(page: &PageSeo<'_>, data: &LinkedData<'_>, config: &Config) -> String {
    let mut graph = Vec::new();
    let title = page.title.unwrap_or(config.title(page.lang));
    if data.home {
        let mut site = json!({
            "@type": "WebSite",
            "name": config.title(page.lang),
            "url": data.canonical,
            "inLanguage": page.lang,
        });
        if let Some(description) = page.description {
            site["description"] = description.into();
        }
        graph.push(site);
    } else if page.date.is_some() {
        let authors: Vec<Json> = if page.authors.is_empty() {
            vec![json!({ "@type": "Organization", "name": config.title(page.lang) })]
        } else {
            page.authors
                .iter()
                .map(|name| json!({ "@type": "Person", "name": name }))
                .collect()
        };
        let mut article = json!({
            "@type": "Article",
            "headline": title,
            "url": data.canonical,
            "mainEntityOfPage": data.canonical,
            "inLanguage": page.lang,
            "datePublished": page.date.map(rfc3339),
            "dateModified": page.updated.or(page.date).map(rfc3339),
            "author": authors,
            "publisher": { "@type": "Organization", "name": config.title(page.lang) },
        });
        if let Some(description) = page.description {
            article["description"] = description.into();
        }
        if let Some(image) = page.image {
            article["image"] = json!([image]);
        }
        let mut tags: Vec<&str> = Vec::new();
        for tag in &page.tags {
            if !tags.contains(tag) {
                tags.push(tag);
            }
        }
        if !tags.is_empty() {
            article["keywords"] = json!(tags);
        }
        graph.push(article);
    }
    if !data.home && !data.ancestors.is_empty() {
        let items: Vec<Json> = data
            .ancestors
            .iter()
            .map(|(name, url)| (name.as_str(), url.as_str()))
            .chain([(title, data.canonical)])
            .enumerate()
            .map(|(i, (name, url))| {
                json!({ "@type": "ListItem", "position": i + 1, "name": name, "item": url })
            })
            .collect();
        graph.push(json!({ "@type": "BreadcrumbList", "itemListElement": items }));
    }
    if graph.is_empty() {
        return String::new();
    }
    let document = json!({ "@context": "https://schema.org", "@graph": graph });
    serde_json::to_string(&document)
        .expect("JSON-LD is plain data")
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> Config {
        let options = crate::config::LoadOptions {
            default_profile: "production".into(),
            ..Default::default()
        };
        let text = "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/blog/\"\n";
        Config::parse(text, &options).unwrap()
    }

    #[test]
    fn image_refs() {
        let config = config();
        let page = Path::new("content/news/first.typ");
        let image = |text: &str| image_ref(text, page, &config);
        assert_eq!(
            image("/images/a.png"),
            Ok(ImageRef::Url(
                "https://example.com/blog/images/a.png".into()
            ))
        );
        assert_eq!(
            image("https://cdn.org/a.png"),
            Ok(ImageRef::Url("https://cdn.org/a.png".into()))
        );
        assert_eq!(
            image("a.jpg"),
            Ok(ImageRef::File("content/news/a.jpg".into()))
        );
        assert_eq!(
            image("./img/../../a.jpg"),
            Ok(ImageRef::File("content/a.jpg".into()))
        );
        for bad in [
            "",
            "//cdn.org/a.png",
            "ftp://x.org/a",
            "../../../a.png",
            "a\\b.png",
        ] {
            assert!(image(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn json_ld_cannot_end_the_script() {
        let config = config();
        let page = PageSeo {
            title: Some("</script><b>&"),
            description: None,
            lang: "en",
            image: None,
            date: Some("2026-12-01"),
            updated: None,
            authors: &[],
            tags: Vec::new(),
        };
        let data = LinkedData {
            canonical: "https://example.com/blog/a/",
            home: false,
            ancestors: Vec::new(),
        };
        let text = json_ld(&page, &data, &config);
        assert!(!text.contains('<') && !text.contains('&'), "{text}");
        let value: Json = serde_json::from_str(&text).unwrap();
        assert_eq!(value["@graph"][0]["headline"], "</script><b>&");
    }

    #[test]
    fn locales() {
        assert_eq!(locale("en-US").as_deref(), Some("en_US"));
        assert_eq!(locale("pt-br").as_deref(), Some("pt_BR"));
        assert_eq!(locale("tr"), None);
        assert_eq!(locale("zh-Hant"), None);
    }
}
