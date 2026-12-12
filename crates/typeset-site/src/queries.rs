//! Queries in templates: `pages(…)`, which filters, sorts and cuts the
//! site's pages, and the `group_by` filter. `pages(…)` and `group-by(…)` of
//! `@typeset/web` do the same in Typst (`lib.typ`); what they share is
//! described there.
//!
//! `pages` in a template is this list itself, so `pages[:3]` and
//! `{% for p in pages %}` work as well as `pages(limit=3)`.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use minijinja::value::{Enumerator, Kwargs, Object, ObjectRepr, ValueKind};
use minijinja::{Error, ErrorKind, State, Value};
use typeset_typst::Collation;

use crate::collections::Collection;
use crate::taxonomies::Taxonomy;

/// A term of a taxonomy: what it can be called, and its pages.
#[derive(Debug)]
struct Term {
    name: String,
    slug: String,
    pages: Vec<usize>,
}

/// The site's pages for templates.
#[derive(Debug)]
pub(crate) struct Pages {
    /// The pages as templates see them, in URL order.
    values: Vec<Value>,
    /// The pages of each collection, by name and language.
    collections: BTreeMap<String, BTreeMap<String, Vec<usize>>>,
    /// The terms of each taxonomy of `site.toml`, by name and language.
    taxonomies: BTreeMap<String, BTreeMap<String, Vec<Term>>>,
    languages: Vec<String>,
    default_lang: String,
}

impl Pages {
    pub(crate) fn new(
        values: Vec<Value>,
        collections: &[Collection],
        taxonomies: &[Taxonomy],
        config: &crate::Config,
    ) -> Self {
        let mut by_collection: BTreeMap<String, BTreeMap<String, Vec<usize>>> = BTreeMap::new();
        for c in collections {
            by_collection
                .entry(c.name.clone())
                .or_default()
                .insert(c.lang.clone(), c.pages.clone());
        }
        let mut by_taxonomy: BTreeMap<String, BTreeMap<String, Vec<Term>>> = config
            .taxonomies
            .keys()
            .map(|name| (name.clone(), BTreeMap::new()))
            .collect();
        for t in taxonomies {
            let terms = t
                .terms
                .iter()
                .map(|term| Term {
                    name: term.name.clone(),
                    slug: term.slug.clone(),
                    pages: term.pages.clone(),
                })
                .collect();
            by_taxonomy
                .entry(t.name.clone())
                .or_default()
                .insert(t.lang.clone(), terms);
        }
        Self {
            values,
            collections: by_collection,
            taxonomies: by_taxonomy,
            languages: config.languages.clone(),
            default_lang: config.default_lang.clone(),
        }
    }

    fn query(&self, state: &State<'_, '_>, args: &[Value]) -> Result<Value, Error> {
        let (rest, kwargs): (&[Value], Kwargs) = minijinja::value::from_args(args)?;
        if !rest.is_empty() {
            return Err(invalid(
                "expected named arguments only, like pages(collection=\"blog\", limit=3)",
            ));
        }
        let collection: Option<&str> = kwargs.get("collection")?;
        let taxonomy: Option<&str> = kwargs.get("taxonomy")?;
        let term: Option<&str> = kwargs.get("term")?;
        let sort: Option<Value> = kwargs.get("sort")?;
        let wanted: Option<Value> = kwargs.get("where")?;
        let limit: Option<usize> = kwargs.get("limit")?;
        let offset: Option<usize> = kwargs.get("offset")?;
        // Not given: the page's language with a collection or a taxonomy,
        // else all of them. `none`: all of them.
        let own_lang = state
            .lookup("lang")
            .and_then(|lang| lang.as_str().map(str::to_owned));
        let lang: Option<String> = if kwargs.has("lang") {
            kwargs.get("lang")?
        } else if collection.is_some() || taxonomy.is_some() {
            own_lang.clone()
        } else {
            None
        };
        kwargs.assert_all_used()?;
        if let Some(lang) = &lang
            && !self.languages.contains(lang)
        {
            return Err(invalid(format!(
                "there is no language `{lang}`; languages: {}",
                self.languages.join(", ")
            )));
        }
        if term.is_some() && taxonomy.is_none() {
            return Err(invalid(
                "`term` needs its `taxonomy`, like taxonomy=\"tags\", term=\"rust\"",
            ));
        }

        let in_lang = |other: &str| lang.as_deref().is_none_or(|lang| lang == other);
        // The pages with the term, or with any term; in `found`'s order.
        let tagged: Option<Vec<usize>> = match taxonomy {
            None => None,
            Some(name) => {
                let languages = named(&self.taxonomies, "taxonomy", "taxonomies", name)?;
                let mut pages: Vec<usize> = languages
                    .iter()
                    .filter(|(lang, _)| in_lang(lang))
                    .flat_map(|(_, terms)| terms)
                    .filter(|t| term.is_none_or(|term| t.name == term || t.slug == term))
                    .flat_map(|t| t.pages.iter().copied())
                    .collect();
                if term.is_none() {
                    pages.sort_unstable();
                    pages.dedup();
                }
                Some(pages)
            }
        };
        let mut found: Vec<usize> = match collection {
            Some(name) => {
                let tagged: Option<HashSet<usize>> = tagged.map(|t| t.into_iter().collect());
                let languages = named(&self.collections, "collection", "collections", name)?;
                languages
                    .iter()
                    .filter(|(lang, _)| in_lang(lang))
                    .flat_map(|(_, pages)| pages.iter().copied())
                    .filter(|i| tagged.as_ref().is_none_or(|tagged| tagged.contains(i)))
                    .collect()
            }
            None => tagged.unwrap_or_else(|| (0..self.values.len()).collect()),
        };
        if collection.is_none() && taxonomy.is_none() {
            found.retain(|&i| {
                let own = self.values[i].get_attr("lang").unwrap_or_default();
                own.as_str().is_none_or(in_lang)
            });
        }

        if let Some(wanted) = wanted {
            let conditions = conditions(&wanted)?;
            for (name, _) in &conditions {
                self.check_field(name)?;
            }
            found.retain(|&i| {
                conditions
                    .iter()
                    .all(|(name, value)| matches(&field(&self.values[i], name), value))
            });
        }
        if let Some(sort) = sort {
            let keys = sort_keys(&sort)?;
            for (name, _) in &keys {
                self.check_field(name)?;
            }
            let order_of = lang.or(own_lang);
            let collation = Collation::new(order_of.as_deref().unwrap_or(&self.default_lang));
            self.sort(&mut found, &keys, &collation);
        }
        let pages: Vec<Value> = found
            .into_iter()
            .skip(offset.unwrap_or(0))
            .take(limit.unwrap_or(usize::MAX))
            .map(|i| self.values[i].clone())
            .collect();
        Ok(Value::from(pages))
    }

    /// An error if no page of the site has the field: a typing mistake.
    fn check_field(&self, name: &str) -> Result<(), Error> {
        if self.values.is_empty() || self.values.iter().any(|p| !field(p, name).is_undefined()) {
            return Ok(());
        }
        Err(invalid(format!("no page has a field `{name}`")))
    }

    /// Sorts by each key in turn, pages without it last; ties by path.
    fn sort(&self, found: &mut [usize], keys: &[(String, bool)], collation: &Collation) {
        found.sort_by_cached_key(|&i| {
            let page = &self.values[i];
            let values = keys
                .iter()
                .map(|(name, descending)| SortValue {
                    value: sortable(field(page, name), collation),
                    descending: *descending,
                })
                .collect::<Vec<_>>();
            let path = page.get_attr("path").unwrap_or_default().to_string();
            (values, path)
        });
    }
}

impl Object for Pages {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Seq
    }

    fn get_value(self: &Arc<Self>, key: &Value) -> Option<Value> {
        self.values.get(key.as_usize()?).cloned()
    }

    fn enumerate(self: &Arc<Self>) -> Enumerator {
        Enumerator::Seq(self.values.len())
    }

    fn call(self: &Arc<Self>, state: &mut State<'_, '_>, args: &[Value]) -> Result<Value, Error> {
        self.query(state, args).map_err(|err| {
            let detail = err.detail().unwrap_or_default().to_owned();
            Error::new(err.kind(), format!("pages(): {detail}"))
        })
    }
}

fn invalid(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::InvalidOperation, message.into())
}

/// What `map` has by `name`, or an error with the names there are.
fn named<'a, T>(
    map: &'a BTreeMap<String, T>,
    one: &str,
    many: &str,
    name: &str,
) -> Result<&'a T, Error> {
    map.get(name).ok_or_else(|| {
        let names: Vec<&str> = map.keys().map(String::as_str).collect();
        let names = if names.is_empty() {
            "none".to_owned()
        } else {
            names.join(", ")
        };
        invalid(format!("there is no {one} `{name}`; {many}: {names}"))
    })
}

/// A field of a page: its own (`date`), else of its frontmatter (`level`).
fn field(page: &Value, name: &str) -> Value {
    let own = page.get_attr(name).unwrap_or_default();
    if !own.is_undefined() {
        return own;
    }
    page.get_attr("frontmatter")
        .and_then(|frontmatter| frontmatter.get_attr(name))
        .unwrap_or_default()
}

/// `where={"level": "easy"}`.
fn conditions(wanted: &Value) -> Result<Vec<(String, Value)>, Error> {
    let wrong = || invalid("`where` must be a map of fields, like {\"level\": \"easy\"}");
    if wanted.kind() != ValueKind::Map {
        return Err(wrong());
    }
    wanted
        .try_iter()?
        .map(|key| {
            let value = wanted.get_item(&key)?;
            Ok((key.as_str().ok_or_else(wrong)?.to_owned(), value))
        })
        .collect()
}

/// Whether a field is the wanted value, or a list with it. A missing field
/// is `none`.
fn matches(value: &Value, wanted: &Value) -> bool {
    if value.is_undefined() || value.is_none() {
        return wanted.is_none();
    }
    if value == wanted {
        return true;
    }
    value.kind() == ValueKind::Seq
        && value
            .try_iter()
            .is_ok_and(|mut items| items.any(|item| item == *wanted))
}

/// `sort="-date"` or `sort=["weight", "title"]`: fields, and whether each
/// is descending.
fn sort_keys(sort: &Value) -> Result<Vec<(String, bool)>, Error> {
    let wrong = || {
        invalid(
            "`sort` must be a field or a list of them, like \"-date\" or [\"weight\", \"title\"]",
        )
    };
    let names: Vec<Value> = match sort.kind() {
        ValueKind::String => vec![sort.clone()],
        ValueKind::Seq => sort.try_iter()?.collect(),
        _ => return Err(wrong()),
    };
    names
        .iter()
        .map(|name| {
            let name = name.as_str().ok_or_else(wrong)?;
            Ok(match name.strip_prefix('-') {
                Some(name) => (name.to_owned(), true),
                None => (name.to_owned(), false),
            })
        })
        .collect()
}

/// A value to sort by: text in alphabetical order, like collections sort
/// titles.
fn sortable(value: Value, collation: &Collation) -> Option<Value> {
    if value.is_undefined() || value.is_none() {
        return None;
    }
    Some(match value.as_str() {
        Some(text) => Value::from(collation.key(text)),
        None => value,
    })
}

struct SortValue {
    value: Option<Value>,
    descending: bool,
}

impl Ord for SortValue {
    fn cmp(&self, other: &Self) -> Ordering {
        match (&self.value, &other.value) {
            (Some(a), Some(b)) if self.descending => b.cmp(a),
            (Some(a), Some(b)) => a.cmp(b),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        }
    }
}

impl PartialOrd for SortValue {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for SortValue {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for SortValue {}

/// A group of [`group_by`].
struct Group {
    /// What makes it the same group: a term's slug, else the name.
    key: Value,
    name: Value,
    date: Value,
    url: Value,
    pages: Vec<Value>,
}

/// `pages | group_by("year")`: groups of pages with `name`, `date`, `url`
/// and `pages`, by the `"year"` or `"month"` of their date, by a taxonomy
/// or by a field.
///
/// Groups are in the order of their first page, those of a taxonomy by slug;
/// pages without the value are the last group, with the name `none`. A page
/// is in the group of each of its terms, or of each value of a list.
pub(crate) fn group_by(pages: &Value, by: &str) -> Result<Value, Error> {
    let mut groups: Vec<Group> = Vec::new();
    let mut rest: Vec<Value> = Vec::new();
    let mut known = false;
    let mut by_taxonomy = false;
    for page in pages.try_iter()? {
        // (key, name, date, url) of each group the page is in.
        let mut own: Vec<(Value, Value, Value, Value)> = Vec::new();
        let none = || Value::from(());
        let links = page
            .get_attr("term_links")
            .and_then(|links| links.get_attr(by))
            .unwrap_or_default();
        if by == "year" || by == "month" {
            known = true;
            let date = page.get_attr("date")?;
            let part = |length: usize| date.as_str().and_then(|date| date.get(..length));
            let found = if by == "year" {
                part(4).and_then(|year| {
                    let number: i64 = year.parse().ok()?;
                    Some((Value::from(number), format!("{year}-01-01")))
                })
            } else {
                part(7).map(|month| (Value::from(month), format!("{month}-01")))
            };
            own.extend(found.map(|(name, first)| (name.clone(), name, Value::from(first), none())));
        } else if !links.is_undefined() {
            known = true;
            by_taxonomy = true;
            for link in links.try_iter()? {
                own.push((
                    link.get_attr("slug")?,
                    link.get_attr("name")?,
                    none(),
                    link.get_attr("url")?,
                ));
            }
        } else {
            let value = field(&page, by);
            known |= !value.is_undefined();
            let values: Vec<Value> = match value.kind() {
                ValueKind::Undefined | ValueKind::None => Vec::new(),
                ValueKind::Seq => value.try_iter()?.collect(),
                _ => vec![value],
            };
            own.extend(
                values
                    .into_iter()
                    .map(|value| (value.clone(), value, none(), none())),
            );
        }
        if own.is_empty() {
            rest.push(page);
            continue;
        }
        let mut seen: Vec<Value> = Vec::new();
        for (key, name, date, url) in own {
            if seen.contains(&key) {
                continue;
            }
            seen.push(key.clone());
            match groups.iter_mut().find(|group| group.key == key) {
                Some(group) => group.pages.push(page.clone()),
                None => groups.push(Group {
                    key,
                    name,
                    date,
                    url,
                    pages: vec![page.clone()],
                }),
            }
        }
    }
    if !known && !rest.is_empty() {
        return Err(invalid(format!(
            "group_by: no page has a field `{by}`; expected \"year\", \"month\", a taxonomy or a field"
        )));
    }
    if by_taxonomy {
        groups.sort_by(|a, b| a.key.cmp(&b.key));
    }
    if !rest.is_empty() {
        groups.push(Group {
            key: Value::from(()),
            name: Value::from(()),
            date: Value::from(()),
            url: Value::from(()),
            pages: rest,
        });
    }
    Ok(groups
        .into_iter()
        .map(|group| {
            Value::from(BTreeMap::from([
                ("name", group.name),
                ("date", group.date),
                ("url", group.url),
                ("pages", Value::from(group.pages)),
            ]))
        })
        .collect())
}
