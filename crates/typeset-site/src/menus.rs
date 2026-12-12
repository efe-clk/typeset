//! Menus: the items written in `site.toml` together with the pages that put
//! themselves into a menu with `menu` in their frontmatter.
//!
//! - A page is in the menus of its own language. `menu: "main"`, or
//!   `menu: (name: "main", weight: 10, title: "Short", parent: "/guide/")`,
//!   or an array of these.
//! - Items are ordered by `weight` (0 if not given). At the same weight those
//!   of `site.toml` come first, in their order, then pages by title (in the
//!   alphabetical order of the language), then by path.
//! - `parent` is the URL of another item of the menu, which the page's item
//!   is put below; in `site.toml`, items have `children`.
//! - Templates see the menus as `site.menus`, where each item also says
//!   whether it is the current page or the page is below it; Typst as
//!   `menu("main")` (`lib.typ`), by the same rules. URLs are site paths, as
//!   `site.toml` has them: without the path of `base_url`.

use std::collections::BTreeMap;

use minijinja::Value;
use serde::{Deserialize, Serialize};
use typeset_typst::Collation;

use crate::config::{Config, MenuItem};
use crate::site::IndexEntry;

/// One place in a menu a page asks for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MenuPlace {
    /// The menu: `main`.
    pub name: String,
    /// The text of the link; the page's title if missing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default)]
    pub weight: i64,
    /// The URL of the item it is below.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
}

/// The places in a frontmatter's `menu`: a name, a map, or a list of both.
pub(crate) fn places(value: &serde_json::Value) -> Result<Vec<MenuPlace>, String> {
    use serde_json::Value as Json;
    let place = |value: &Json| -> Result<MenuPlace, String> {
        match value {
            Json::String(name) => Ok(MenuPlace {
                name: name.clone(),
                title: None,
                weight: 0,
                parent: None,
            }),
            Json::Object(_) => serde_json::from_value(value.clone()).map_err(|err| err.to_string()),
            other => Err(format!(
                "expected the name of a menu, or a map with its `name`, found `{other}`"
            )),
        }
    };
    let places = match value {
        Json::Array(items) => items.iter().map(place).collect::<Result<Vec<_>, _>>()?,
        other => vec![place(other)?],
    };
    if places.iter().any(|place| place.name.trim().is_empty()) {
        return Err("the name of the menu must not be empty".into());
    }
    Ok(places)
}

/// An item of a menu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Item {
    pub title: String,
    /// A site path (`/guide/`), or an absolute URL.
    pub url: String,
    pub children: Vec<Item>,
}

/// The menus of each language, by name.
pub type Menus = BTreeMap<String, BTreeMap<String, Vec<Item>>>;

/// Why a page cannot be where it wants to be in a menu.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct MenuProblem {
    /// The page: its position in the index.
    pub page: usize,
    pub message: String,
    /// Whether the menu is right without the page's item.
    pub warning: bool,
}

/// An item while its menu is put together.
struct Draft {
    title: String,
    url: String,
    weight: i64,
    /// The page it comes from; `None` for those of `site.toml`.
    page: Option<usize>,
    /// The item it is below.
    parent: Option<usize>,
}

/// Puts the menus of every language together.
pub(crate) fn build(entries: &[IndexEntry], config: &Config) -> (Menus, Vec<MenuProblem>) {
    let mut menus = Menus::new();
    let mut problems = Vec::new();
    for lang in &config.languages {
        let mut drafts: BTreeMap<String, Vec<Draft>> = BTreeMap::new();
        for (name, items) in config.menus(lang) {
            written(items, None, drafts.entry(name.to_owned()).or_default());
        }
        let mut wanted: BTreeMap<String, Vec<(usize, &MenuPlace)>> = BTreeMap::new();
        for (i, entry) in entries.iter().enumerate() {
            if entry.lang == *lang {
                for place in &entry.menu {
                    wanted
                        .entry(place.name.clone())
                        .or_default()
                        .push((i, place));
                }
            }
        }
        for (name, places) in wanted {
            let menu = drafts.entry(name.clone()).or_default();
            add_pages(&name, menu, &places, entries, &mut problems);
        }
        let collation = Collation::new(lang);
        let done = drafts
            .into_iter()
            .map(|(name, menu)| (name, below(&menu, None, entries, &collation)))
            .collect();
        menus.insert(lang.clone(), done);
    }
    (menus, problems)
}

/// Adds items of `site.toml`, each before its children.
fn written(items: &[MenuItem], parent: Option<usize>, menu: &mut Vec<Draft>) {
    for item in items {
        menu.push(Draft {
            title: item.title.clone(),
            url: item.url.clone(),
            weight: item.weight,
            page: None,
            parent,
        });
        let own = menu.len() - 1;
        written(&item.children, Some(own), menu);
    }
}

/// Adds the pages that want to be in the menu `name`.
fn add_pages(
    name: &str,
    menu: &mut Vec<Draft>,
    places: &[(usize, &MenuPlace)],
    entries: &[IndexEntry],
    problems: &mut Vec<MenuProblem>,
) {
    let mut added: Vec<(usize, &MenuPlace)> = Vec::new();
    for &(page, place) in places {
        let entry = &entries[page];
        let mut problem = |warning: bool, message: String| {
            problems.push(MenuProblem {
                page,
                message,
                warning,
            });
        };
        if let Some(there) = menu.iter().find(|item| same(&item.url, &entry.url)) {
            let by = if there.page.is_some() {
                "the page names it twice"
            } else {
                "`site.toml` has it too, and its item is kept"
            };
            problem(
                true,
                format!("the menu `{name}` already has this page: {by}"),
            );
            continue;
        }
        let Some(title) = place.title.clone().or_else(|| entry.title.clone()) else {
            problem(
                false,
                format!("the menu `{name}` needs a text: give the page or its `menu` a `title`"),
            );
            continue;
        };
        added.push((menu.len(), place));
        menu.push(Draft {
            title,
            url: entry.url.clone(),
            weight: place.weight,
            page: Some(page),
            parent: None,
        });
    }
    for &(own, place) in &added {
        let Some(parent) = &place.parent else {
            continue;
        };
        let page = menu[own].page.expect("made from a page");
        let found = menu.iter().position(|item| same(&item.url, parent));
        let message = match found {
            Some(found) if !inside(menu, found, own) => {
                menu[own].parent = Some(found);
                continue;
            }
            Some(_) => format!("in the menu `{name}`, the page would be below itself"),
            None => {
                let mut urls: Vec<&str> = menu
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| *i != own)
                    .map(|(_, item)| item.url.as_str())
                    .collect();
                urls.sort_unstable();
                format!(
                    "the menu `{name}` has no item `{parent}` to be the parent; items: {}",
                    if urls.is_empty() {
                        "none".to_owned()
                    } else {
                        urls.join(", ")
                    }
                )
            }
        };
        problems.push(MenuProblem {
            page,
            message,
            warning: false,
        });
    }
}

/// Whether the item `i` is `top` or below it.
fn inside(menu: &[Draft], i: usize, top: usize) -> bool {
    let mut at = Some(i);
    while let Some(i) = at {
        if i == top {
            return true;
        }
        at = menu[i].parent;
    }
    false
}

/// The items right below `parent`, in order.
fn below(
    menu: &[Draft],
    parent: Option<usize>,
    entries: &[IndexEntry],
    collation: &Collation,
) -> Vec<Item> {
    let mut found: Vec<usize> = (0..menu.len())
        .filter(|&i| menu[i].parent == parent)
        .collect();
    found.sort_by_cached_key(|&i| {
        let item = &menu[i];
        let page = item
            .page
            .map(|page| (collation.key(&item.title), entries[page].path.as_str()));
        (item.weight, page)
    });
    found
        .into_iter()
        .map(|i| Item {
            title: menu[i].title.clone(),
            url: menu[i].url.clone(),
            children: below(menu, Some(i), entries, collation),
        })
        .collect()
}

/// Whether two URLs are the same address, with or without a `/` at the end.
fn same(a: &str, b: &str) -> bool {
    a.trim_end_matches('/') == b.trim_end_matches('/')
}

/// The menus of `lang` for templates, on the page at `url` (without the
/// path of `base_url`): items also have `current` (it is this page) and
/// `active` (this page, or the page is below it or one of its children).
pub(crate) fn for_page(menus: &Menus, lang: &str, url: &str, config: &Config) -> Value {
    let homes = homes(config);
    let shown: BTreeMap<String, Value> = menus
        .get(lang)
        .into_iter()
        .flatten()
        .map(|(name, items)| {
            let items: Vec<Value> = items.iter().map(|i| for_item(i, url, &homes).0).collect();
            (name.clone(), Value::from(items))
        })
        .collect();
    Value::from(shown)
}

/// An item for templates, and whether it is active.
fn for_item(item: &Item, url: &str, homes: &[String]) -> (Value, bool) {
    let (children, below): (Vec<Value>, Vec<bool>) = item
        .children
        .iter()
        .map(|child| for_item(child, url, homes))
        .unzip();
    let current = item.url.starts_with('/') && same(&item.url, url);
    let top = format!("{}/", item.url.trim_end_matches('/'));
    // Every page is below a home page.
    let around = item.url.starts_with('/') && !homes.contains(&top) && url.starts_with(&top);
    let active = current || around || below.contains(&true);
    let value = Value::from(BTreeMap::from([
        ("title", Value::from(item.title.clone())),
        ("url", Value::from(item.url.clone())),
        ("children", Value::from(children)),
        ("current", Value::from(current)),
        ("active", Value::from(active)),
    ]));
    (value, active)
}

/// The home pages: `/`, and `/en/` of each other language.
fn homes(config: &Config) -> Vec<String> {
    let mut homes = vec!["/".to_owned()];
    homes.extend(config.languages.iter().map(|lang| format!("/{lang}/")));
    homes
}
