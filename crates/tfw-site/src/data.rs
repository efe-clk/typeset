//! The site data pages see through `@tfw/web`, as JSON.
//!
//! In this data, `path` is the source file relative to the site root with a
//! leading `/` (`/content/news/first.typ`, ready for `page-link`), and `url`
//! is ready for a link: it includes the path of `base_url`
//! (`/blog/news/first/` on a site published at `https://example.com/blog/`).

use std::sync::Arc;

use serde_json::{Value, json};

use crate::collections::Collection;
use crate::config::Config;
use crate::site::IndexEntry;

/// The path of `base_url` without the trailing `/`: `""` or `/blog`.
pub(crate) fn base_path(config: &Config) -> &str {
    config.base_url.path().trim_end_matches('/')
}

/// `site` in Typst.
pub(crate) fn site(config: &Config) -> Arc<str> {
    site_value(config).to_string().into()
}

/// `site` in Typst and templates.
pub(crate) fn site_value(config: &Config) -> Value {
    json!({
        "title": config.title,
        "base_url": config.base_url.as_str(),
        "default_lang": config.default_lang,
        "languages": config.languages,
        "menus": config.menus.iter().map(|(name, items)| {
            let items: Vec<Value> = items
                .iter()
                .map(|item| json!({ "title": item.title, "url": item.url }))
                .collect();
            (name.clone(), Value::Array(items))
        }).collect::<serde_json::Map<String, Value>>(),
        "extra": config.extra,
    })
}

/// One page, as `page()` and the items of `pages()` show it.
pub(crate) fn entry(entry: &IndexEntry, config: &Config) -> Value {
    let mut value = serde_json::to_value(entry).expect("index entries are plain data");
    value["path"] = Value::String(format!("/{}", entry.path));
    value["url"] = Value::String(format!("{}{}", base_path(config), entry.url));
    value
}

/// `pages()` and `collection()` in Typst: all pages, and per collection and
/// language the positions of its sorted pages in that list.
pub(crate) fn index(
    entries: &[IndexEntry],
    collections: &[Collection],
    config: &Config,
) -> Arc<str> {
    let pages: Vec<Value> = entries.iter().map(|e| entry(e, config)).collect();
    let mut groups = serde_json::Map::new();
    for collection in collections {
        let languages = groups
            .entry(collection.name.clone())
            .or_insert_with(|| json!({}));
        languages[&collection.lang] = json!(collection.pages);
    }
    json!({ "pages": pages, "collections": groups })
        .to_string()
        .into()
}
