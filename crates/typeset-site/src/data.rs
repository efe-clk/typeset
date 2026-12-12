//! The site data pages see through `@typeset/web`, as JSON.
//!
//! In this data, `path` is the source file relative to the site root with a
//! leading `/` (`/content/news/first.typ`, ready for `page-link`), and `url`
//! is ready for a link. In Typst that is the path on the site
//! (`/news/first/`): links of a page get the path of `base_url` later
//! (`passes::root_relative`). In templates it includes that path
//! (`/blog/news/first/` on a site published at `https://example.com/blog/`).

use std::sync::Arc;

use rayon::prelude::*;
use serde_json::{Value, json};

use crate::collections::Collection;
use crate::config::{Config, MenuItem};
use crate::menus::Menus;
use crate::relations::{Relations, Series};
use crate::site::IndexEntry;
use crate::taxonomies::{self, Taxonomy};
use crate::theme::Theme;

/// The path of `base_url` without the trailing `/`: `""` or `/blog`.
pub(crate) fn base_path(config: &Config) -> &str {
    config.base_url.path().trim_end_matches('/')
}

/// `site` in Typst, for pages in `lang`.
pub(crate) fn site(config: &Config, theme: Option<&Theme>, lang: &str) -> Arc<str> {
    site_value(config, theme, lang).to_string().into()
}

/// `site.theme`: the theme's name, version, settings and the URL of the
/// stylesheet of its CSS settings (or `null`); `null` without a theme.
pub(crate) fn theme_value(config: &Config, theme: Option<&Theme>) -> Value {
    match theme {
        None => Value::Null,
        Some(theme) => json!({
            "name": theme.name,
            "version": theme.manifest.as_ref().map(|m| m.version.to_string()),
            "options": theme.options,
            "css": theme.css_file().map(|(name, _)| {
                format!("{}/{}/{name}", base_path(config), crate::math::DIR)
            }),
        }),
    }
}

/// `site` in Typst and templates, for pages in `lang`: the language's
/// title and menus.
pub(crate) fn site_value(config: &Config, theme: Option<&Theme>, lang: &str) -> Value {
    json!({
        "title": config.title(lang),
        "author": config.author,
        "base_url": config.base_url.as_str(),
        "default_lang": config.default_lang,
        "languages": config.languages,
        "menus": config.menus(lang).into_iter().map(|(name, items)| {
            (name.to_owned(), Value::Array(items.iter().map(menu_item).collect()))
        }).collect::<serde_json::Map<String, Value>>(),
        "taxonomies": config.taxonomies.keys().collect::<Vec<_>>(),
        "extra": config.extra,
        "theme": theme_value(config, theme),
    })
}

/// An item of a menu as `site.toml` has it.
fn menu_item(item: &MenuItem) -> Value {
    json!({
        "title": item.title,
        "url": item.url,
        "children": item.children.iter().map(menu_item).collect::<Vec<_>>(),
    })
}

/// One page, as `page()` and the items of `pages()` show it.
/// `base` is put before each URL: nothing in Typst, [`base_path`] in templates.
pub(crate) fn entry(entry: &IndexEntry, config: &Config, base: &str) -> Value {
    let mut value = serde_json::to_value(entry).expect("index entries are plain data");
    value["path"] = Value::String(format!("/{}", entry.path));
    value["url"] = Value::String(format!("{base}{}", entry.url));
    value["translations"] = entry
        .translations
        .iter()
        .map(|t| json!({ "lang": t.lang, "url": format!("{base}{}", t.url), "title": t.title }))
        .collect();
    // Terms and links to them for every taxonomy of `site.toml`, empty if
    // the page has none, so that the shape of the data never changes.
    let mut terms = serde_json::Map::new();
    let mut links = serde_json::Map::new();
    for taxonomy in config.taxonomies.keys() {
        let names = entry
            .terms
            .get(taxonomy)
            .map(Vec::as_slice)
            .unwrap_or_default();
        terms.insert(taxonomy.clone(), json!(names));
        let urls: Vec<Value> = names
            .iter()
            .filter_map(|name| {
                let url = taxonomies::term_url(taxonomy, name, &entry.lang, config)?;
                let slug = typeset_html::slug(name);
                Some(json!({ "name": name, "slug": slug, "url": format!("{base}{url}") }))
            })
            .collect();
        links.insert(taxonomy.clone(), Value::Array(urls));
    }
    value["terms"] = Value::Object(terms);
    value["term_links"] = Value::Object(links);
    value
}

/// The current page, `page()` in Typst: what [`entry`] has, its words and
/// the pages that belong with it, which are positions in `entries`.
pub(crate) fn page(
    entry: &IndexEntry,
    relations: &Relations,
    entries: &[IndexEntry],
    config: &Config,
) -> Arc<str> {
    let one = |i: usize| self::entry(&entries[i], config, "");
    let all = |pages: &[usize]| Value::Array(pages.iter().map(|&i| one(i)).collect());
    let mut value = self::entry(entry, config, "");
    value["word_count"] = json!(entry.word_count);
    value["related"] = all(&relations.related);
    value["series"] = relations.series.as_ref().map_or(Value::Null, |series| {
        let mut value = series_fields(series, "");
        value["pages"] = all(&series.pages);
        value["previous"] = json!(series.previous().map(one));
        value["next"] = json!(series.next().map(one));
        value
    });
    value["previous"] = json!(relations.previous.map(one));
    value["next"] = json!(relations.next.map(one));
    value["backlinks"] = all(&relations.backlinks);
    value.to_string().into()
}

/// What `page.series` has besides pages.
pub(crate) fn series_fields(series: &Series, base: &str) -> Value {
    json!({
        "name": series.name,
        "slug": series.slug,
        "url": format!("{base}{}", series.url),
        "position": series.index + 1,
        "total": series.pages.len(),
    })
}

/// `pages()`, `collection()`, `terms()` and `menu()` in Typst: all pages; per
/// collection and language the positions of its sorted pages in that list;
/// per taxonomy and language its terms with the positions of their pages.
/// `complete`: not before the first pass, when only the paths are known.
pub(crate) fn index(
    entries: &[IndexEntry],
    collections: &[Collection],
    taxonomies: &[Taxonomy],
    menus: &Menus,
    config: &Config,
    complete: bool,
) -> Arc<str> {
    // The pages are most of it: written in parallel, then joined into the
    // same text `json!` would give.
    let pages: Vec<String> = entries
        .par_iter()
        .map(|e| entry(e, config, "").to_string())
        .collect();
    let mut groups = serde_json::Map::new();
    for collection in collections {
        let languages = groups
            .entry(collection.name.clone())
            .or_insert_with(|| json!({}));
        languages[&collection.lang] = json!(collection.pages);
    }
    let mut terms = serde_json::Map::new();
    for taxonomy in taxonomies {
        let languages = terms
            .entry(taxonomy.name.clone())
            .or_insert_with(|| json!({}));
        languages[&taxonomy.lang] = taxonomy
            .terms
            .iter()
            .map(|term| {
                json!({
                    "name": term.name,
                    "slug": term.slug,
                    "url": term.url,
                    "pages": term.pages,
                })
            })
            .collect();
    }
    let groups = Value::Object(groups).to_string();
    let terms = Value::Object(terms).to_string();
    let mut out = String::with_capacity(
        pages.iter().map(|page| page.len() + 1).sum::<usize>() + groups.len() + terms.len() + 48,
    );
    out.push_str("{\"pages\":[");
    for (i, page) in pages.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(page);
    }
    out.push_str("],\"collections\":");
    out.push_str(&groups);
    out.push_str(",\"taxonomies\":");
    out.push_str(&terms);
    out.push_str(",\"menus\":");
    out.push_str(&json!(menus).to_string());
    out.push_str(",\"complete\":");
    out.push_str(if complete { "true" } else { "false" });
    out.push('}');
    out.into()
}
