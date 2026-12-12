//! Typed access to a page's frontmatter.
//!
//! `typeset-typst` already checked the types of the known fields, so reading
//! them cannot fail. Fields of taxonomies other than `tags` and `categories`
//! (defined in `site.toml`) are checked here.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::config::Config;
use crate::menus::{self, MenuPlace};

/// The fields of a page's frontmatter the site engine uses.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageMeta {
    pub title: Option<String>,
    pub summary: Option<String>,
    /// ISO 8601: `2026-12-01` or `2026-12-01T09:30:00`.
    pub date: Option<String>,
    pub updated: Option<String>,
    pub draft: bool,
    pub noindex: bool,
    pub weight: i64,
    /// The place in its series (`series_order`).
    pub series_order: Option<i64>,
    /// The menus it is in (`menu`).
    pub menu: Vec<MenuPlace>,
    pub template: Option<String>,
    pub slug: Option<String>,
    pub lang: Option<String>,
    pub translation_key: Option<String>,
    pub image: Option<String>,
    /// Where the page really lives, if not here: a site path (`/x/`) or an
    /// absolute http(s) URL.
    pub canonical: Option<String>,
    /// Whether the page gets a PDF version, if it says (`pdf`).
    pub pdf: Option<bool>,
    pub aliases: Vec<String>,
    /// The page's own authors (`author`), trimmed; empty if it names none.
    pub authors: Vec<String>,
    /// Terms per taxonomy of `site.toml`, e.g. `tags` → `["news"]`.
    pub terms: BTreeMap<String, Vec<String>>,
    /// Scripts of the assets for this page only (`scripts`): `js/chart.ts`.
    pub scripts: Vec<String>,
    /// When the page's islands are loaded, if their calls do not say
    /// (`islands_load`).
    pub islands_load: Option<String>,
}

impl PageMeta {
    /// Reads the fields from a frontmatter.
    pub fn new(frontmatter: &Map<String, Value>, config: &Config) -> Result<Self, String> {
        let text = |key: &str| {
            frontmatter
                .get(key)
                .and_then(Value::as_str)
                .map(str::to_owned)
        };
        let flag = |key: &str| {
            frontmatter
                .get(key)
                .and_then(Value::as_bool)
                .unwrap_or(false)
        };
        let mut terms = BTreeMap::new();
        for taxonomy in config.taxonomies.keys() {
            if let Some(value) = frontmatter.get(taxonomy) {
                terms.insert(taxonomy.clone(), text_list(taxonomy, value)?);
            }
        }
        Ok(Self {
            title: text("title"),
            summary: text("summary"),
            date: text("date"),
            updated: text("updated"),
            draft: flag("draft"),
            noindex: flag("noindex"),
            weight: frontmatter
                .get("weight")
                .and_then(Value::as_i64)
                .unwrap_or(0),
            series_order: frontmatter.get("series_order").and_then(Value::as_i64),
            menu: match frontmatter.get("menu") {
                Some(value) => menus::places(value)
                    .map_err(|message| format!("frontmatter field `menu`: {message}"))?,
                None => Vec::new(),
            },
            template: text("template"),
            slug: text("slug"),
            lang: text("lang"),
            translation_key: text("translation_key"),
            image: text("image"),
            canonical: text("canonical"),
            pdf: frontmatter.get("pdf").and_then(Value::as_bool),
            aliases: match frontmatter.get("aliases") {
                Some(value) => text_list("aliases", value)?,
                None => Vec::new(),
            },
            authors: match frontmatter.get("author") {
                Some(value) => authors(value)?,
                None => Vec::new(),
            },
            terms,
            scripts: match frontmatter.get("scripts") {
                Some(value) => text_list("scripts", value)?,
                None => Vec::new(),
            },
            islands_load: match text("islands_load") {
                Some(load) => {
                    typeset_typst::check_load(&load).map_err(|message| {
                        format!("frontmatter field `islands_load`: {message}")
                    })?;
                    Some(load)
                }
                None => None,
            },
        })
    }
}

/// The names in `author`, trimmed. A blank name is an error.
fn authors(value: &Value) -> Result<Vec<String>, String> {
    let names = text_list("author", value)?;
    if names.iter().any(|name| name.trim().is_empty()) {
        return Err("frontmatter field `author` must not contain an empty name".into());
    }
    Ok(names.iter().map(|name| name.trim().to_owned()).collect())
}

/// A string or an array of strings, as a list.
fn text_list(key: &str, value: &Value) -> Result<Vec<String>, String> {
    let error = || {
        format!(
            "frontmatter field `{key}` must be a string or an array of strings, like `(\"a\", \"b\")`"
        )
    };
    match value {
        Value::String(text) => Ok(vec![text.clone()]),
        Value::Array(items) => items
            .iter()
            .map(|item| item.as_str().map(str::to_owned).ok_or_else(error))
            .collect(),
        _ => Err(error()),
    }
}
