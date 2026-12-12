//! The schemas of content: `[schema]` of `_collection.toml` for the
//! frontmatter of a collection's pages, `data/<name>.schema.toml` for a data
//! file. The engine is [`crate::schema`].
//!
//! - `strict = true` among the fields: a field the schema does not have is an
//!   error. The frontmatter fields typeset itself reads (`title`, `draft`,
//!   …) and the site's taxonomies are always allowed.
//! - A schema may narrow a field typeset reads (`date` required, `title` at
//!   most 60 characters), but not give it another type.
//! - References (`ref`, `page`) are checked once all pages are known, the
//!   rest when the page or the file is read.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};
use typeset_typst::FrontmatterKind;

use crate::collections::{Collection, CollectionDef};
use crate::data_files::DataFiles;
use crate::schema::{Checked, Context, Field, Issue, Kind, Schema, Target, suggestion};
use crate::site::IndexEntry;

/// The key for "no other fields".
const STRICT: &str = "strict";

/// A schema with its setting `strict`.
#[derive(Debug, Clone, Default)]
pub(crate) struct ContentSchema {
    pub schema: Schema,
    pub strict: bool,
}

impl ContentSchema {
    /// Reads a table of fields, with `strict` among them.
    pub(crate) fn parse(table: &toml::Table) -> Result<Self, Vec<Issue>> {
        let mut table = table.clone();
        // A field may have this name: then it is a table or a type.
        let strict = match table.get(STRICT) {
            Some(&toml::Value::Boolean(strict)) => {
                table.remove(STRICT);
                strict
            }
            _ => false,
        };
        Ok(Self {
            schema: Schema::parse(&table, &[])?,
            strict,
        })
    }

    /// [`ContentSchema::parse`] for frontmatter: the fields typeset reads
    /// keep their types.
    pub(crate) fn parse_frontmatter(table: &toml::Table) -> Result<Self, Vec<Issue>> {
        let mut schema = Self::parse(table)?;
        let errors: Vec<Issue> = schema
            .schema
            .fields
            .iter_mut()
            .filter_map(|(name, field)| {
                let known = typeset_typst::frontmatter_kind(name)?;
                let allowed = narrow(field, known).err()?;
                Some(Issue {
                    path: vec![name.clone()],
                    message: format!("typeset reads this field itself; its type can be {allowed}"),
                })
            })
            .collect();
        if errors.is_empty() {
            Ok(schema)
        } else {
            Err(errors)
        }
    }

    /// Checks fields and fills in defaults. `own`: fields that are allowed
    /// without being in the schema, and have no value rather than `null`.
    pub(crate) fn check(
        &self,
        values: &Map<String, Value>,
        own: &dyn Fn(&str) -> bool,
        context: Context<'_>,
    ) -> Checked {
        let context = Context {
            allow_unknown: !self.strict,
            content: true,
            ..context
        };
        let other = |name: &str| own(name) && self.schema.field(name).is_none();
        let (own_values, values): (Map<_, _>, Map<_, _>) = values
            .clone()
            .into_iter()
            .partition(|(name, _)| other(name));
        let mut checked = self.schema.check(&values, &context);
        checked
            .value
            .retain(|name, value| !(value.is_null() && own(name)));
        checked.value.extend(own_values);
        checked
    }

    /// Its fields as a TypeScript type.
    pub(crate) fn typescript(&self, depth: usize) -> String {
        crate::schema::typescript(&self.schema, depth, true)
    }
}

/// Whether a field typeset reads as `known` may have the type `field` says;
/// if not, which it may have. A list of texts may be said to be one text: then
/// it has one item at most.
fn narrow(field: &mut Field, known: FrontmatterKind) -> Result<(), &'static str> {
    let text = |kind: &Kind| {
        matches!(
            kind,
            Kind::String { .. }
                | Kind::Enum(_)
                | Kind::Url
                | Kind::Image
                | Kind::Markup
                | Kind::Ref(_)
        )
    };
    let (fits, allowed) = match known {
        FrontmatterKind::Text => (text(&field.kind), "`string`, or another kind of text"),
        FrontmatterKind::Date => (
            matches!(field.kind, Kind::Date | Kind::Datetime),
            "`date` or `datetime`",
        ),
        FrontmatterKind::Bool => (matches!(field.kind, Kind::Bool), "`bool`"),
        FrontmatterKind::Int => (matches!(field.kind, Kind::Int { .. }), "`int`"),
        FrontmatterKind::Menu => (false, "no other: leave it out of the schema"),
        FrontmatterKind::TextList => {
            if text(&field.kind) {
                field.kind = Kind::List {
                    items: Box::new(field.kind.clone()),
                    min: None,
                    max: Some(1),
                };
                field.default = field.default.take().map(|text| Value::Array(vec![text]));
            }
            (
                matches!(&field.kind, Kind::List { items, .. } if text(items)),
                "a `list` of `string`s, or `string` for a single one",
            )
        }
    };
    if fits { Ok(()) } else { Err(allowed) }
}

/// Whether an `image` field names an image: an `http(s)` address, a file of
/// `assets/` (as `asset()` takes it), one next to `source`, or a path
/// from the site's root (`/content/a.jpg`) or address (`/a.jpg`, from
/// `static/` or `content/`). `themes` are the theme's folder and those it
/// extends.
pub(crate) fn image_exists(
    root: &Path,
    themes: &[&Path],
    source: Option<&Path>,
    image: &str,
) -> bool {
    if image.starts_with("https://") || image.starts_with("http://") {
        return true;
    }
    let layers = |folder: &str, path: &str| {
        std::iter::once(Path::new(""))
            .chain(themes.iter().copied())
            .any(|layer| root.join(layer).join(folder).join(path).is_file())
    };
    match image.strip_prefix('/') {
        Some(path) => {
            layers(crate::output::STATIC_DIR, path)
                || root.join(crate::discover::CONTENT_DIR).join(path).is_file()
                || root.join(path).is_file()
        }
        None => {
            layers(crate::site::ASSETS_DIR, image)
                || source
                    .and_then(Path::parent)
                    .is_some_and(|folder| root.join(folder).join(image).is_file())
        }
    }
}

/// The types of pages for scripts: `PageData`, the fields of each collection's
/// pages and `CollectionPage`, in the module `typeset`.
pub(crate) fn typescript(defs: &[CollectionDef]) -> String {
    // A collection may have other fields in one language.
    let mut collections: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for def in defs {
        let fields = def.schema.as_ref().map_or_else(
            || "Readonly<Record<string, unknown>>".to_owned(),
            |schema| schema.typescript(1),
        );
        let known = collections.entry(def.dir.dirs.join("/")).or_default();
        if !known.contains(&fields) {
            known.push(fields);
        }
    }
    let collections: String = collections
        .iter()
        .map(|(name, fields)| {
            format!(
                "    readonly {}: {};\n",
                Value::from(name.as_str()),
                fields.join(" | ")
            )
        })
        .collect();
    PAGE_TYPES.replace("COLLECTIONS", &collections)
}

const PAGE_TYPES: &str = r#"
// The site's pages, as `data("<name>", collection("blog"))` gives them.
declare module "typeset" {
  /** A page, as `page()`, `pages()` and `collection()` of `@typeset/web` give it. */
  export interface PageData<Fields = Readonly<Record<string, unknown>>> {
    /** The source file: `/content/blog/first.typ`. */
    readonly path: string;
    readonly url: string;
    readonly lang: string;
    readonly title: string | null;
    /** `2026-12-01` or `2026-12-01T09:30:00`. */
    readonly date: string | null;
    readonly updated: string | null;
    readonly summary: string | null;
    readonly draft: boolean;
    readonly noindex: boolean;
    readonly weight: number;
    /** Minutes; `null` for a page that reads the site data itself. */
    readonly reading_time: number | null;
    readonly translation_key: string | null;
    readonly translations: readonly {
      readonly lang: string;
      readonly url: string;
      readonly title: string | null;
    }[];
    readonly authors: readonly string[];
    /** By taxonomy: `terms.tags`. */
    readonly terms: Readonly<Record<string, readonly string[]>>;
    readonly term_links: Readonly<
      Record<string, readonly { readonly name: string; readonly slug: string; readonly url: string }[]>
    >;
    readonly frontmatter: Fields;
  }
  /** The current page, as `page()` gives it: with the pages that belong with it. */
  export interface CurrentPageData<Fields = Readonly<Record<string, unknown>>>
    extends PageData<Fields> {
    /** `null` in the page itself, whose text is not final yet. */
    readonly word_count: number | null;
    readonly related: readonly PageData[];
    readonly series: {
      readonly name: string;
      readonly slug: string;
      readonly url: string;
      /** The page's place in `pages`, from 1. */
      readonly position: number;
      readonly total: number;
      readonly pages: readonly PageData[];
      readonly previous: PageData | null;
      readonly next: PageData | null;
    } | null;
    /** The pages before and after it in its collection. */
    readonly previous: PageData | null;
    readonly next: PageData | null;
    readonly backlinks: readonly PageData[];
  }
  /** The frontmatter of each collection's pages, from `[schema]` of its `_collection.toml`. */
  export interface Collections {
COLLECTIONS  }
  /** A page of a collection: `data<CollectionPage<"blog">[]>("posts")`. */
  export type CollectionPage<Name extends keyof Collections> = PageData<Collections[Name]>;
}
"#;

/// The names references may have, for the targets the schemas refer to.
pub(crate) struct Targets {
    names: HashMap<Target, Result<BTreeSet<String>, String>>,
    /// Pages that are not published, by the same names, and why; without a
    /// reason, the page has errors of its own.
    left_out: HashMap<String, (String, Option<&'static str>)>,
}

impl Targets {
    /// `urls` are the addresses of every page, generated lists included;
    /// `entries` the pages with a file, which `collections` refer to;
    /// `left_out` the address and file of pages that are not published.
    pub(crate) fn new<'a>(
        wanted: impl Iterator<Item = &'a Target>,
        urls: &[(String, PathBuf)],
        entries: &[IndexEntry],
        collections: &[Collection],
        data: &DataFiles,
        left_out: &[(String, String, Option<&'static str>)],
    ) -> Self {
        let mut names = HashMap::new();
        for target in wanted {
            if names.contains_key(target) {
                continue;
            }
            let found = match target {
                Target::Page => Ok(urls
                    .iter()
                    .map(|(url, _)| url.clone())
                    .chain(entries.iter().map(|entry| format!("/{}", entry.path)))
                    .collect()),
                Target::Collection(name) => {
                    let own: Vec<&Collection> =
                        collections.iter().filter(|c| c.name == *name).collect();
                    if own.is_empty() {
                        let known: Vec<&str> =
                            collections.iter().map(|c| c.name.as_str()).collect();
                        Err(format!(
                            "there is no collection `{name}`{}",
                            suggestion(name, &known)
                        ))
                    } else {
                        Ok(own
                            .iter()
                            .flat_map(|c| c.pages.iter().map(|&i| (&c.url, &entries[i])))
                            .flat_map(|(list, entry)| page_names(&entry.url, &entry.path, list))
                            .collect())
                    }
                }
                Target::Data { path, key } => data.names(path, key),
            };
            names.insert(target.clone(), found);
        }
        let left_out = left_out
            .iter()
            .flat_map(|(url, path, why)| {
                page_names(url, path, "")
                    .into_iter()
                    .chain([url.clone()])
                    .map(move |name| (name, (path.clone(), *why)))
            })
            .collect();
        Self { names, left_out }
    }

    /// Why `target` has nothing named `name`.
    pub(crate) fn check(&self, target: &Target, name: &str) -> Result<(), String> {
        let names = match self.names.get(target) {
            Some(Ok(names)) => names,
            Some(Err(message)) => return Err(message.clone()),
            None => return Ok(()),
        };
        // An address without its last `/`.
        if names.contains(name) || (*target == Target::Page && names.contains(&format!("{name}/")))
        {
            return Ok(());
        }
        let hidden = self
            .left_out
            .get(name)
            .filter(|_| !matches!(target, Target::Data { .. }));
        if matches!(hidden, Some((_, None))) {
            return Ok(());
        }
        let mut message = match target {
            Target::Page => format!("there is no page `{name}`"),
            Target::Collection(collection) => {
                format!("there is no page `{name}` in the collection `{collection}`")
            }
            Target::Data { path, key } => {
                format!("there is no item with the `{key}` `{name}` in the data `{path}`")
            }
        };
        if let Some((path, Some(why))) = hidden {
            message += &format!("; `{path}` is left out of the site: it is {why}");
        } else {
            let known: Vec<&str> = names.iter().map(String::as_str).collect();
            message += &suggestion(name, &known);
        }
        Err(message)
    }
}

/// What a reference to a page of a collection may say: the last part of its
/// address, its address below the list page `list`, or its file.
fn page_names(url: &str, path: &str, list: &str) -> Vec<String> {
    let below = url.strip_prefix(list).unwrap_or(url).trim_matches('/');
    vec![
        below.rsplit('/').next().unwrap_or(below).to_owned(),
        below.to_owned(),
        format!("/{path}"),
    ]
}
