//! Schemas: the fields a table of settings may have, their types and rules.
//!
//! One engine checks a theme's settings (`[options]` of `theme.toml`
//! against `[theme.options]` of `site.toml`) and the fields of collections
//! and data files ([`crate::content_schema`]). A schema is written in TOML, one table per
//! field:
//!
//! ```toml
//! [accent]
//! type = "color"
//! default = "#6B3FE7"
//! label = { tr = "Vurgu rengi", en = "Accent colour" }
//!
//! [sidebar]
//! type = "enum"
//! values = ["left", "right", "none"]
//! default = "left"
//! ```
//!
//! or, for a field with no rules, just its type: `title = "string"`.
//!
//! Values are checked as JSON ([`serde_json::Value`]): TOML values are
//! converted first ([`json_from_toml`]), dates becoming text. Checking fills
//! in defaults, so templates and pages always see every field (`null` if it
//! has neither a value nor a default). Every problem names the field's path
//! (`colors.accent`), so the caller can find its line.

use std::collections::BTreeMap;
use std::fmt;

use regex::Regex;
use serde_json::{Map, Value};

/// The keys of a field's table, besides those a caller allows.
const FIELD_KEYS: &[&str] = &[
    "type",
    "required",
    "default",
    "min",
    "max",
    "pattern",
    "values",
    "items",
    "fields",
    "to",
    "key",
    "deprecated",
    "renamed_from",
    "label",
    "description",
];

/// The type names, for messages.
const TYPES: &str = "`string`, `int`, `float`, `bool`, `color`, `url`, `date`, `datetime`, `enum`, `image`, `page`, `ref`, `markup`, `list` or `object`";

/// The fields of a table, sorted by name (TOML tables are read sorted).
#[derive(Debug, Clone, Default)]
pub struct Schema {
    pub fields: Vec<(String, Field)>,
}

/// One field of a [`Schema`].
#[derive(Debug, Clone)]
pub struct Field {
    pub kind: Kind,
    /// A value must be given (and there is no default).
    pub required: bool,
    pub default: Option<Value>,
    /// Using the field is a warning with this message.
    pub deprecated: Option<String>,
    /// The field's old name, still accepted with a warning.
    pub renamed_from: Option<String>,
    /// A name for people, e.g. in forms.
    pub label: Option<Text>,
    pub description: Option<Text>,
    /// Keys the caller allowed besides the standard ones (a theme's `css`).
    pub extra: toml::Table,
}

impl Field {
    /// The field in a schema that builds on another one, where it is
    /// `base`: what it does not say itself stays as in `base`.
    pub fn over(&self, base: &Self) -> Self {
        let fits = |default: &&Value| {
            let mut errors = Vec::new();
            let context = Context::default();
            check_value(
                &self.kind,
                default,
                &context,
                &[],
                &mut errors,
                &mut Vec::new(),
            );
            errors.is_empty()
        };
        let default = match &self.default {
            Some(default) => Some(default),
            None if self.required => None,
            // The type's rules may be stricter now.
            None => base.default.as_ref().filter(fits),
        };
        let mut extra = base.extra.clone();
        extra.extend(self.extra.clone());
        Self {
            kind: self.kind.clone(),
            required: self.required || (base.required && default.is_none()),
            default: default.cloned(),
            deprecated: self.deprecated.clone().or_else(|| base.deprecated.clone()),
            renamed_from: self
                .renamed_from
                .clone()
                .or_else(|| base.renamed_from.clone()),
            label: self.label.clone().or_else(|| base.label.clone()),
            description: self
                .description
                .clone()
                .or_else(|| base.description.clone()),
            extra,
        }
    }
}

/// A text in one language, or in several: `{ tr = "…", en = "…" }`.
#[derive(Debug, Clone, PartialEq)]
pub enum Text {
    One(String),
    PerLang(BTreeMap<String, String>),
}

/// A field's type and the rules that come with it.
#[derive(Debug, Clone)]
pub enum Kind {
    /// `min`/`max`: length in characters.
    String {
        pattern: Option<Regex>,
        min: Option<usize>,
        max: Option<usize>,
    },
    Int {
        min: Option<i64>,
        max: Option<i64>,
    },
    Float {
        min: Option<f64>,
        max: Option<f64>,
    },
    Bool,
    /// `#rgb`, `#rrggbb` or `#rrggbbaa`.
    Color,
    /// An absolute `http(s)` address.
    Url,
    /// `2026-12-01`.
    Date,
    /// `2026-12-01T09:30:00`, optionally with a time zone.
    Datetime,
    Enum(Vec<String>),
    /// A path to an image; checked to exist if the caller can.
    Image,
    /// Text with Typst markup (`*bold*`, `$x^2$`).
    Markup,
    /// The name of something else on the site; checked to exist if the
    /// caller can.
    Ref(Target),
    /// `min`/`max`: number of items.
    List {
        items: Box<Kind>,
        min: Option<usize>,
        max: Option<usize>,
    },
    Object(Schema),
}

/// What a [`Kind::Ref`] refers to.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Target {
    /// Any page, by its URL or file (`type = "page"`).
    Page,
    /// A page of the collection (`to = "collection:blog"`).
    Collection(String),
    /// An item of a list in a data file (`to = "data:team.members"`), by its
    /// field `key`.
    Data { path: String, key: String },
}

/// A problem with a schema or a value, at a field path.
#[derive(Debug, Clone, PartialEq)]
pub struct Issue {
    /// Field names (and list indexes) from the top, e.g. `["colors", "accent"]`.
    pub path: Vec<String>,
    pub message: String,
}

impl fmt::Display for Issue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.path.is_empty() {
            f.write_str(&self.message)
        } else {
            write!(f, "`{}`: {}", self.path.join("."), self.message)
        }
    }
}

/// How values are checked.
#[derive(Default)]
pub struct Context<'a> {
    /// Fields the schema does not have are kept, not errors.
    pub allow_unknown: bool,
    /// Whether an image path exists; without it, images are not checked.
    pub image_exists: Option<&'a dyn Fn(&str) -> bool>,
    /// Why there is no such target; without it, references are not checked.
    pub target: Option<&'a TargetCheck<'a>>,
    /// The fields are `field`s of content in messages, not `setting`s.
    pub content: bool,
}

/// Checks a name a [`Kind::Ref`] refers to.
pub type TargetCheck<'a> = dyn Fn(&Target, &str) -> Result<(), String> + 'a;

impl Context<'_> {
    fn noun(&self) -> &'static str {
        if self.content { "field" } else { "setting" }
    }
}

/// The result of checking values.
#[derive(Debug, Default)]
pub struct Checked {
    /// The values with defaults filled in and renamed fields under their
    /// new names.
    pub value: Map<String, Value>,
    pub errors: Vec<Issue>,
    pub warnings: Vec<Issue>,
}

impl Schema {
    /// Reads a schema: one entry per field. `extra` are the keys a field
    /// may have besides the standard ones; the caller checks them.
    pub fn parse(table: &toml::Table, extra: &[&str]) -> Result<Self, Vec<Issue>> {
        let mut errors = Vec::new();
        let schema = parse_fields(table, extra, &[], &mut errors);
        if errors.is_empty() {
            Ok(schema)
        } else {
            Err(errors)
        }
    }

    /// The field named `name`.
    pub fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|(n, _)| n == name).map(|(_, f)| f)
    }

    /// Whether a field has to be given, so that the defaults are not enough.
    fn needs_value(&self) -> bool {
        self.fields.iter().any(|(_, field)| {
            field.required || matches!(&field.kind, Kind::Object(inner) if inner.needs_value())
        })
    }

    /// Everything the references in this schema refer to.
    pub fn targets(&self) -> Vec<&Target> {
        fn inside<'a>(kind: &'a Kind, out: &mut Vec<&'a Target>) {
            match kind {
                Kind::Ref(target) => out.push(target),
                Kind::List { items, .. } => inside(items, out),
                Kind::Object(schema) => out.extend(schema.targets()),
                _ => {}
            }
        }
        let mut out = Vec::new();
        for (_, field) in &self.fields {
            inside(&field.kind, &mut out);
        }
        out
    }

    /// Where the schema has a type `wanted` accepts, first in field order.
    pub fn find(&self, wanted: &dyn Fn(&Kind) -> bool) -> Option<Vec<String>> {
        fn inside(kind: &Kind, wanted: &dyn Fn(&Kind) -> bool) -> Option<Vec<String>> {
            if wanted(kind) {
                return Some(Vec::new());
            }
            let (key, mut rest) = match kind {
                Kind::List { items, .. } => ("items", inside(items, wanted)?),
                Kind::Object(schema) => ("fields", schema.find(wanted)?),
                _ => return None,
            };
            rest.insert(0, key.to_owned());
            Some(rest)
        }
        self.fields.iter().find_map(|(name, field)| {
            let mut path = inside(&field.kind, wanted)?;
            path.insert(0, name.clone());
            Some(path)
        })
    }

    /// Checks `values` against the schema. A `null` is no value.
    pub fn check(&self, values: &Map<String, Value>, context: &Context<'_>) -> Checked {
        let mut checked = Checked::default();
        checked.value = check_object(
            self,
            values,
            context,
            &[],
            &mut checked.errors,
            &mut checked.warnings,
        );
        checked
    }
}

fn parse_fields(
    table: &toml::Table,
    extra: &[&str],
    path: &[String],
    errors: &mut Vec<Issue>,
) -> Schema {
    let mut fields = Vec::new();
    for (name, spec) in table {
        let path = joined(path, name);
        if let Some(field) = parse_field(spec, extra, &path, errors) {
            fields.push((name.clone(), field));
        }
    }
    // An old name must not be the name of another field.
    for (name, field) in &fields {
        if let Some(old) = &field.renamed_from
            && fields.iter().any(|(other, _)| other == old)
        {
            errors.push(Issue {
                path: joined(path, name),
                message: format!("`renamed_from = \"{old}\"`, but `{old}` is still a field"),
            });
        }
    }
    Schema { fields }
}

fn parse_field(
    spec: &toml::Value,
    extra: &[&str],
    path: &[String],
    errors: &mut Vec<Issue>,
) -> Option<Field> {
    let error = |errors: &mut Vec<Issue>, key: Option<&str>, message: String| {
        let path = match key {
            Some(key) => joined(path, key),
            None => path.to_vec(),
        };
        errors.push(Issue { path, message });
    };
    let table = match spec {
        // `title = "string"`
        toml::Value::String(kind) => {
            let mut table = toml::Table::new();
            table.insert("type".into(), toml::Value::String(kind.clone()));
            table
        }
        toml::Value::Table(table) => table.clone(),
        _ => {
            error(
                errors,
                None,
                "a field is a table like `{ type = \"string\" }`, or just its type".into(),
            );
            return None;
        }
    };
    let before = errors.len();
    let mut extras = toml::Table::new();
    for (key, value) in &table {
        if extra.contains(&key.as_str()) {
            extras.insert(key.clone(), value.clone());
        } else if !FIELD_KEYS.contains(&key.as_str()) {
            let known: Vec<&str> = FIELD_KEYS.iter().chain(extra).copied().collect();
            error(
                errors,
                Some(key),
                format!("unknown key{}", suggestion(key, &known)),
            );
        }
    }
    let Some(type_name) = table.get("type") else {
        error(errors, None, format!("`type` is missing: one of {TYPES}"));
        return None;
    };
    let Some(type_name) = type_name.as_str() else {
        error(errors, Some("type"), format!("must be one of {TYPES}"));
        return None;
    };
    let kind = parse_kind(type_name, &table, extra, path, errors)?;

    let text = |errors: &mut Vec<Issue>, key: &str| -> Option<Text> {
        match table.get(key)? {
            toml::Value::String(text) => Some(Text::One(text.clone())),
            toml::Value::Table(per_lang) => {
                let mut texts = BTreeMap::new();
                for (lang, text) in per_lang {
                    match text.as_str() {
                        Some(text) => {
                            texts.insert(lang.clone(), text.to_owned());
                        }
                        None => error(errors, Some(key), format!("`{lang}` must be text")),
                    }
                }
                Some(Text::PerLang(texts))
            }
            _ => {
                error(
                    errors,
                    Some(key),
                    "must be text, or a table of texts by language".into(),
                );
                None
            }
        }
    };
    let label = text(errors, "label");
    let description = text(errors, "description");
    let flag = |errors: &mut Vec<Issue>, key: &str| match table.get(key) {
        None => false,
        Some(toml::Value::Boolean(value)) => *value,
        Some(_) => {
            error(errors, Some(key), "must be `true` or `false`".into());
            false
        }
    };
    let required = flag(errors, "required");
    let name = |errors: &mut Vec<Issue>, key: &str| match table.get(key) {
        None => None,
        Some(toml::Value::String(value)) => Some(value.clone()),
        Some(_) => {
            error(errors, Some(key), "must be text".into());
            None
        }
    };
    let deprecated = name(errors, "deprecated");
    let renamed_from = name(errors, "renamed_from");

    let default = table.get("default").map(json_from_toml);
    if let Some(default) = &default {
        let mut issues = Vec::new();
        check_value(
            &kind,
            default,
            &Context::default(),
            &joined(path, "default"),
            &mut issues,
            &mut Vec::new(),
        );
        for issue in issues {
            errors.push(Issue {
                path: issue.path,
                message: format!("the default does not fit the field: {}", issue.message),
            });
        }
        if required {
            error(
                errors,
                Some("required"),
                "a field with a `default` cannot be `required`".into(),
            );
        }
    }
    (errors.len() == before).then_some(Field {
        kind,
        required,
        default,
        deprecated,
        renamed_from,
        label,
        description,
        extra: extras,
    })
}

fn parse_kind(
    type_name: &str,
    table: &toml::Table,
    extra: &[&str],
    path: &[String],
    errors: &mut Vec<Issue>,
) -> Option<Kind> {
    let error = |errors: &mut Vec<Issue>, key: &str, message: String| {
        errors.push(Issue {
            path: joined(path, key),
            message,
        });
    };
    // Keys that only some types take.
    let allowed: &[&str] = match type_name {
        "string" => &["min", "max", "pattern"],
        "int" | "float" | "list" => &["min", "max"],
        _ => &[],
    };
    for key in ["min", "max", "pattern"] {
        if table.contains_key(key) && !allowed.contains(&key) {
            error(errors, key, format!("a `{type_name}` field has no `{key}`"));
        }
    }
    if table.contains_key("values") && type_name != "enum" {
        error(errors, "values", "only an `enum` field has `values`".into());
    }
    if table.contains_key("items") && type_name != "list" {
        error(errors, "items", "only a `list` field has `items`".into());
    }
    if table.contains_key("fields") && type_name != "object" {
        error(
            errors,
            "fields",
            "only an `object` field has `fields`".into(),
        );
    }

    for key in ["to", "key"] {
        if table.contains_key(key) && type_name != "ref" {
            error(errors, key, format!("only a `ref` field has `{key}`"));
        }
    }

    let count = |errors: &mut Vec<Issue>, key: &str| -> Option<usize> {
        let value = table.get(key)?;
        match value.as_integer().and_then(|n| usize::try_from(n).ok()) {
            Some(n) => Some(n),
            None => {
                error(errors, key, "must be a whole number, 0 or more".into());
                None
            }
        }
    };
    Some(match type_name {
        "string" => {
            let pattern = match table.get("pattern") {
                None => None,
                Some(toml::Value::String(pattern)) => match Regex::new(&format!("^(?:{pattern})$"))
                {
                    Ok(regex) => Some(regex),
                    Err(err) => {
                        error(errors, "pattern", format!("not a valid pattern: {err}"));
                        None
                    }
                },
                Some(_) => {
                    error(errors, "pattern", "must be text".into());
                    None
                }
            };
            Kind::String {
                pattern,
                min: count(errors, "min"),
                max: count(errors, "max"),
            }
        }
        "int" => {
            let bound = |errors: &mut Vec<Issue>, key: &str| match table.get(key) {
                None => None,
                Some(toml::Value::Integer(n)) => Some(*n),
                Some(_) => {
                    error(errors, key, "must be a whole number".into());
                    None
                }
            };
            Kind::Int {
                min: bound(errors, "min"),
                max: bound(errors, "max"),
            }
        }
        "float" => {
            let bound = |errors: &mut Vec<Issue>, key: &str| match table.get(key) {
                None => None,
                Some(toml::Value::Integer(n)) => Some(*n as f64),
                Some(toml::Value::Float(n)) => Some(*n),
                Some(_) => {
                    error(errors, key, "must be a number".into());
                    None
                }
            };
            Kind::Float {
                min: bound(errors, "min"),
                max: bound(errors, "max"),
            }
        }
        "bool" => Kind::Bool,
        "color" => Kind::Color,
        "url" => Kind::Url,
        "date" => Kind::Date,
        "datetime" => Kind::Datetime,
        "image" => Kind::Image,
        "markup" => Kind::Markup,
        "page" => Kind::Ref(Target::Page),
        "ref" => Kind::Ref(parse_target(table, path, errors)?),
        "enum" => {
            let values: Option<Vec<String>> = table.get("values").and_then(|values| {
                values
                    .as_array()?
                    .iter()
                    .map(|v| v.as_str().map(str::to_owned))
                    .collect()
            });
            match values {
                Some(values) if !values.is_empty() => Kind::Enum(values),
                _ => {
                    error(
                        errors,
                        "values",
                        "an `enum` field needs `values`, a list of texts".into(),
                    );
                    return None;
                }
            }
        }
        "list" => {
            let items = match table.get("items") {
                None => {
                    error(
                        errors,
                        "items",
                        "a `list` field needs `items`: the type of its items".into(),
                    );
                    return None;
                }
                Some(items) => {
                    let items_path = joined(path, "items");
                    let field = parse_field(items, extra, &items_path, errors)?;
                    field.kind
                }
            };
            Kind::List {
                items: Box::new(items),
                min: count(errors, "min"),
                max: count(errors, "max"),
            }
        }
        "object" => match table.get("fields") {
            Some(toml::Value::Table(fields)) => {
                Kind::Object(parse_fields(fields, extra, &joined(path, "fields"), errors))
            }
            _ => {
                error(
                    errors,
                    "fields",
                    "an `object` field needs `fields`, a table of its fields".into(),
                );
                return None;
            }
        },
        other => {
            errors.push(Issue {
                path: joined(path, "type"),
                message: format!("`{other}` is not a type; use one of {TYPES}"),
            });
            return None;
        }
    })
}

/// The `to` and `key` of a `ref` field.
fn parse_target(table: &toml::Table, path: &[String], errors: &mut Vec<Issue>) -> Option<Target> {
    let mut error = |key: &str, message: &str| {
        errors.push(Issue {
            path: joined(path, key),
            message: message.into(),
        });
        None
    };
    let key = match table.get("key") {
        None => None,
        Some(toml::Value::String(key)) => Some(key.clone()),
        Some(_) => return error("key", "must be text"),
    };
    let to = table.get("to").and_then(toml::Value::as_str).unwrap_or("");
    match to.split_once(':') {
        Some(("collection", _)) if key.is_some() => {
            error("key", "only a `ref` to a data file has a `key`")
        }
        Some(("collection", name)) if !name.is_empty() => {
            Some(Target::Collection(name.trim_matches('/').to_owned()))
        }
        Some(("data", data)) if !data.is_empty() => Some(Target::Data {
            path: data.to_owned(),
            key: key.unwrap_or_else(|| "slug".into()),
        }),
        _ => error(
            "to",
            "a `ref` field needs `to`: `\"collection:blog\"` or `\"data:team.members\"`",
        ),
    }
}

fn check_object(
    schema: &Schema,
    values: &Map<String, Value>,
    context: &Context<'_>,
    path: &[String],
    errors: &mut Vec<Issue>,
    warnings: &mut Vec<Issue>,
) -> Map<String, Value> {
    let mut out = Map::new();
    let noun = context.noun();
    for (key, value) in values {
        let (name, field) = if let Some(field) = schema.field(key) {
            (key.as_str(), field)
        } else if let Some((name, field)) = schema
            .fields
            .iter()
            .find(|(_, f)| f.renamed_from.as_deref() == Some(key.as_str()))
        {
            if values.contains_key(name) {
                errors.push(Issue {
                    path: joined(path, key),
                    message: format!(
                        "is the old name of `{name}`, which is also given; keep only `{name}`"
                    ),
                });
                continue;
            }
            warnings.push(Issue {
                path: joined(path, key),
                message: format!("has been renamed to `{name}`"),
            });
            (name.as_str(), field)
        } else {
            if context.allow_unknown {
                out.insert(key.clone(), value.clone());
            } else {
                let mut known: Vec<&str> = schema.fields.iter().map(|(n, _)| n.as_str()).collect();
                if known.is_empty() {
                    errors.push(Issue {
                        path: joined(path, key),
                        message: format!("unknown {noun}: there are none here"),
                    });
                } else {
                    let message = format!("unknown {noun}{}", suggestion(key, &known));
                    known.sort_unstable();
                    errors.push(Issue {
                        path: joined(path, key),
                        message: format!("{message}; known: {}", known.join(", ")),
                    });
                }
            }
            continue;
        };
        // No value; only JSON, YAML and Typst have it.
        if value.is_null() {
            continue;
        }
        if let Some(message) = &field.deprecated {
            warnings.push(Issue {
                path: joined(path, name),
                message: format!("is deprecated: {message}"),
            });
        }
        let value = check_value(
            &field.kind,
            value,
            context,
            &joined(path, name),
            errors,
            warnings,
        );
        out.insert(name.to_owned(), value);
    }
    for (name, field) in &schema.fields {
        if out.contains_key(name) {
            continue;
        }
        let value = match &field.default {
            Some(default) => check_value(
                &field.kind,
                default,
                context,
                &joined(path, name),
                errors,
                warnings,
            ),
            None => {
                if field.required {
                    errors.push(Issue {
                        path: joined(path, name),
                        message: "is required".into(),
                    });
                }
                match &field.kind {
                    // An object without a value still gets its fields'
                    // defaults; one that cannot be without a value is missing.
                    Kind::Object(schema) if context.content && schema.needs_value() => Value::Null,
                    Kind::Object(schema) => Value::Object(check_object(
                        schema,
                        &Map::new(),
                        context,
                        &joined(path, name),
                        errors,
                        warnings,
                    )),
                    _ => Value::Null,
                }
            }
        };
        out.insert(name.clone(), value);
    }
    out
}

/// Checks one value; returns it as it is used (an object with its
/// defaults filled in).
fn check_value(
    kind: &Kind,
    value: &Value,
    context: &Context<'_>,
    path: &[String],
    errors: &mut Vec<Issue>,
    warnings: &mut Vec<Issue>,
) -> Value {
    let mut fail = |message: String| {
        errors.push(Issue {
            path: path.to_vec(),
            message,
        });
    };
    let found = describe(value);
    match kind {
        Kind::String { pattern, min, max } => match value.as_str() {
            None => fail(format!("expected text, found {found}")),
            Some(text) => {
                let length = text.chars().count();
                if let Some(min) = min
                    && length < *min
                {
                    fail(format!("must be at least {min} characters long"));
                } else if let Some(max) = max
                    && length > *max
                {
                    fail(format!("must be at most {max} characters long"));
                } else if let Some(pattern) = pattern
                    && !pattern.is_match(text)
                {
                    let shown = pattern
                        .as_str()
                        .trim_start_matches("^(?:")
                        .trim_end_matches(")$");
                    fail(format!("`{text}` does not match the pattern `{shown}`"));
                }
            }
        },
        Kind::Int { min, max } => match value.as_i64() {
            None => fail(format!("expected a whole number, found {found}")),
            Some(n) => check_range(
                n as f64,
                min.map(|m| m as f64),
                max.map(|m| m as f64),
                &mut fail,
            ),
        },
        Kind::Float { min, max } => match value.as_f64() {
            None => fail(format!("expected a number, found {found}")),
            Some(n) => check_range(n, *min, *max, &mut fail),
        },
        Kind::Bool => {
            if !value.is_boolean() {
                fail(format!("expected `true` or `false`, found {found}"));
            }
        }
        Kind::Color => {
            if !value.as_str().is_some_and(is_color) {
                fail(format!("expected a colour like `#6B3FE7`, found {found}"));
            }
        }
        Kind::Url => {
            let ok = value.as_str().is_some_and(|text| {
                url::Url::parse(text).is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
            });
            if !ok {
                fail(format!(
                    "expected an address like `https://example.com/`, found {found}"
                ));
            }
        }
        Kind::Date | Kind::Datetime => {
            let parsed = value
                .as_str()
                .and_then(|text| text.parse::<toml::value::Datetime>().ok());
            let ok = match (kind, parsed) {
                (Kind::Date, Some(dt)) => dt.date.is_some() && dt.time.is_none(),
                // The time may be left out.
                (_, Some(dt)) => dt.date.is_some(),
                _ => false,
            };
            if !ok {
                let example = if matches!(kind, Kind::Date) {
                    "`2026-12-01`"
                } else {
                    "`2026-12-01T09:30:00` or `2026-12-01`"
                };
                fail(format!("expected a date like {example}, found {found}"));
            }
        }
        Kind::Enum(values) => match value.as_str() {
            Some(text) if values.iter().any(|v| v == text) => {}
            _ => {
                let names: Vec<&str> = values.iter().map(String::as_str).collect();
                let hint = value
                    .as_str()
                    .map(|text| suggestion(text, &names))
                    .unwrap_or_default();
                fail(format!(
                    "expected one of {}, found {found}{hint}",
                    names
                        .iter()
                        .map(|v| format!("`{v}`"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
        },
        Kind::Image => match value.as_str() {
            None => fail(format!("expected the path of an image, found {found}")),
            Some(image) => {
                if let Some(exists) = context.image_exists
                    && !exists(image)
                {
                    fail(format!("the image `{image}` does not exist"));
                }
            }
        },
        Kind::Markup => match value.as_str() {
            None => fail(format!("expected text, found {found}")),
            Some(text) => {
                if let Some(message) = typeset_typst::markup_error(text) {
                    fail(format!("is not valid Typst markup: {message}"));
                }
            }
        },
        Kind::Ref(target) => match value.as_str() {
            None => fail(format!(
                "expected {}, found {found}",
                match target {
                    Target::Page => "the address of a page".to_owned(),
                    Target::Collection(name) => format!("the name of a page in `{name}`"),
                    Target::Data { path, key } => format!("a `{key}` of `{path}`"),
                }
            )),
            Some(name) => {
                if let Some(check) = context.target
                    && let Err(message) = check(target, name)
                {
                    fail(message);
                }
            }
        },
        // Content may have one value for a list of it, as in the fields typeset
        // reads: in Typst `("a")` is easily written for `("a",)`.
        Kind::List { items, min, max } => match value
            .as_array()
            .map(Vec::as_slice)
            .or(context.content.then_some(std::slice::from_ref(value)))
        {
            None => fail(format!("expected a list, found {found}")),
            Some(list) => {
                if let Some(min) = min
                    && list.len() < *min
                {
                    fail(format!("must have at least {min} items"));
                } else if let Some(max) = max
                    && list.len() > *max
                {
                    fail(format!("must have at most {max} items"));
                }
                let checked = list
                    .iter()
                    .enumerate()
                    .map(|(i, item)| {
                        check_value(
                            items,
                            item,
                            context,
                            &joined(path, &i.to_string()),
                            errors,
                            warnings,
                        )
                    })
                    .collect();
                return Value::Array(checked);
            }
        },
        Kind::Object(schema) => match value.as_object() {
            None => fail(format!("expected a table, found {found}")),
            Some(object) => {
                return Value::Object(check_object(
                    schema, object, context, path, errors, warnings,
                ));
            }
        },
    }
    value.clone()
}

fn check_range(n: f64, min: Option<f64>, max: Option<f64>, fail: &mut impl FnMut(String)) {
    if let Some(min) = min
        && n < min
    {
        fail(format!("must be at least {min}"));
    } else if let Some(max) = max
        && n > max
    {
        fail(format!("must be at most {max}"));
    }
}

fn is_color(text: &str) -> bool {
    text.strip_prefix('#').is_some_and(|hex| {
        matches!(hex.len(), 3 | 4 | 6 | 8) && hex.chars().all(|c| c.is_ascii_hexdigit())
    })
}

/// A value for messages: `"red"`, `3`, `a list`.
fn describe(value: &Value) -> String {
    match value {
        Value::Null => "nothing".into(),
        Value::Array(_) => "a list".into(),
        Value::Object(_) => "a table".into(),
        other => format!("`{other}`"),
    }
}

/// `; did you mean `x`?` for the closest known name, if one is close.
pub(crate) fn suggestion(name: &str, known: &[&str]) -> String {
    known
        .iter()
        .map(|candidate| (strsim::jaro_winkler(name, candidate), candidate))
        .filter(|(score, _)| *score >= 0.8)
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, candidate)| format!("; did you mean `{candidate}`?"))
        .unwrap_or_default()
}

fn joined(path: &[String], name: &str) -> Vec<String> {
    let mut path = path.to_vec();
    path.push(name.to_owned());
    path
}

/// The name of a type, as written in a schema: `color`, `list`, ….
pub fn kind_name(kind: &Kind) -> &'static str {
    match kind {
        Kind::String { .. } => "string",
        Kind::Int { .. } => "int",
        Kind::Float { .. } => "float",
        Kind::Bool => "bool",
        Kind::Color => "color",
        Kind::Url => "url",
        Kind::Date => "date",
        Kind::Datetime => "datetime",
        Kind::Enum(_) => "enum",
        Kind::Image => "image",
        Kind::Markup => "markup",
        Kind::Ref(Target::Page) => "page",
        Kind::Ref(_) => "ref",
        Kind::List { .. } => "list",
        Kind::Object(_) => "object",
    }
}

/// A schema's fields as a TypeScript object type; a field with neither a
/// default nor `required` may be `null`.
///
/// `content`: values are checked with [`Context::content`], where a whole
/// object may be missing.
pub(crate) fn typescript(schema: &Schema, depth: usize, content: bool) -> String {
    if schema.fields.is_empty() {
        return "{}".to_owned();
    }
    let indent = "  ".repeat(depth + 2);
    let mut text = String::from("{\n");
    for (name, field) in &schema.fields {
        let mut kind = typescript_kind(&field.kind, depth + 1, content);
        // An object has its fields even without a value, if it can.
        let always =
            matches!(&field.kind, Kind::Object(inner) if !(content && inner.needs_value()));
        if field.default.is_none() && !field.required && !always {
            kind.push_str(" | null");
        }
        text += &format!("{indent}readonly {}: {kind};\n", Value::from(name.as_str()));
    }
    text + &"  ".repeat(depth + 1) + "}"
}

fn typescript_kind(kind: &Kind, depth: usize, content: bool) -> String {
    match kind {
        Kind::Int { .. } | Kind::Float { .. } => "number".into(),
        Kind::Bool => "boolean".into(),
        Kind::Enum(values) => values
            .iter()
            .map(|value| Value::from(value.as_str()).to_string())
            .collect::<Vec<_>>()
            .join(" | "),
        Kind::List { items, .. } => {
            format!("readonly ({})[]", typescript_kind(items, depth, content))
        }
        Kind::Object(schema) => typescript(schema, depth, content),
        Kind::String { .. }
        | Kind::Color
        | Kind::Url
        | Kind::Date
        | Kind::Datetime
        | Kind::Image
        | Kind::Markup
        | Kind::Ref(_) => "string".into(),
    }
}

/// A TOML value as JSON: dates and times become their text.
pub fn json_from_toml(value: &toml::Value) -> Value {
    match value {
        toml::Value::String(text) => Value::String(text.clone()),
        toml::Value::Integer(n) => Value::from(*n),
        toml::Value::Float(n) => {
            serde_json::Number::from_f64(*n).map_or(Value::Null, Value::Number)
        }
        toml::Value::Boolean(b) => Value::Bool(*b),
        toml::Value::Datetime(dt) => Value::String(dt.to_string()),
        toml::Value::Array(items) => Value::Array(items.iter().map(json_from_toml).collect()),
        toml::Value::Table(table) => Value::Object(
            table
                .iter()
                .map(|(key, value)| (key.clone(), json_from_toml(value)))
                .collect(),
        ),
    }
}

/// Line and column (1-based) of a byte offset.
pub(crate) fn line_column(text: &str, offset: usize) -> (usize, usize) {
    let before = &text[..offset.min(text.len())];
    let line = before.matches('\n').count() + 1;
    let column = before
        .rsplit('\n')
        .next()
        .unwrap_or_default()
        .chars()
        .count()
        + 1;
    (line, column)
}

/// Where a key path is written in a TOML text: line and column (1-based)
/// of the key, or of the closest table on the path that is written.
pub fn locate(text: &str, path: &[String]) -> Option<(usize, usize)> {
    let document = toml::de::DeTable::parse(text).ok()?;
    let (first, rest) = path.split_first()?;
    type Entry<'a> = (usize, &'a toml::Spanned<toml::de::DeValue<'a>>);
    fn entry<'a>(table: &'a toml::de::DeTable<'a>, name: &str) -> Option<Entry<'a>> {
        table
            .iter()
            .find(|(key, _)| key.get_ref().as_ref() == name)
            .map(|(key, value)| (key.span().start, value))
    }
    let (mut offset, mut value) = entry(document.get_ref(), first)?;
    for name in rest {
        let inner = match value.get_ref() {
            toml::de::DeValue::Table(table) => entry(table, name),
            // A list index: the item's position.
            toml::de::DeValue::Array(items) => name
                .parse::<usize>()
                .ok()
                .and_then(|index| items.get(index))
                .map(|item| (item.span().start, item)),
            _ => None,
        };
        let Some(inner) = inner else { break };
        (offset, value) = inner;
    }
    Some(line_column(text, offset))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schema(text: &str) -> Schema {
        Schema::parse(&toml::from_str(text).unwrap(), &["css"]).unwrap()
    }

    fn schema_errors(text: &str) -> Vec<String> {
        Schema::parse(&toml::from_str(text).unwrap(), &[])
            .unwrap_err()
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    fn check(schema: &Schema, values: &str) -> Checked {
        let values: toml::Table = toml::from_str(values).unwrap();
        let Value::Object(values) = json_from_toml(&toml::Value::Table(values)) else {
            unreachable!()
        };
        schema.check(&values, &Context::default())
    }

    fn messages(issues: &[Issue]) -> Vec<String> {
        issues.iter().map(ToString::to_string).collect()
    }

    const THEME: &str = r##"
title = "string"

[accent]
type = "color"
default = "#6B3FE7"
css = "--accent"
label = { tr = "Vurgu", en = "Accent" }

[sidebar]
type = "enum"
values = ["left", "right", "none"]
default = "left"

[columns]
type = "int"
min = 1
max = 4
default = 2

[toc]
type = "bool"
renamed_from = "show_toc"
default = true

[colors]
type = "object"
fields = { link = { type = "color", default = "#0000FF" }, muted = "color" }

[socials]
type = "list"
items = "url"
max = 3
default = []

[repo]
type = "url"
deprecated = "use `edit_url`"
"##;

    #[test]
    fn fills_in_defaults() {
        let checked = check(&schema(THEME), "");
        assert!(checked.errors.is_empty(), "{:?}", checked.errors);
        let value = Value::Object(checked.value);
        assert_eq!(value["accent"], "#6B3FE7");
        assert_eq!(value["sidebar"], "left");
        assert_eq!(value["columns"], 2);
        assert_eq!(value["title"], Value::Null);
        assert_eq!(value["colors"]["link"], "#0000FF");
        assert_eq!(value["colors"]["muted"], Value::Null);
    }

    #[test]
    fn keeps_extra_keys_for_the_caller() {
        let schema = schema(THEME);
        let accent = schema.field("accent").unwrap();
        assert_eq!(accent.extra["css"].as_str(), Some("--accent"));
        assert!(matches!(&accent.label, Some(Text::PerLang(texts)) if texts["tr"] == "Vurgu"));
    }

    #[test]
    fn reports_every_bad_value_with_its_path() {
        let checked = check(
            &schema(THEME),
            r#"
accent = "red"
sidebar = "middle"
columns = 9
title = 3
colors = { link = "blue" }
socials = ["https://a.example", "ftp://b", "https://c", "https://d"]
"#,
        );
        assert_eq!(
            messages(&checked.errors),
            [
                "`accent`: expected a colour like `#6B3FE7`, found `\"red\"`",
                "`colors.link`: expected a colour like `#6B3FE7`, found `\"blue\"`",
                "`columns`: must be at most 4",
                "`sidebar`: expected one of `left`, `right`, `none`, found `\"middle\"`",
                "`socials`: must have at most 3 items",
                "`socials.1`: expected an address like `https://example.com/`, found `\"ftp://b\"`",
                "`title`: expected text, found `3`",
            ]
        );
    }

    #[test]
    fn unknown_settings_are_errors_with_a_suggestion() {
        let checked = check(&schema(THEME), "acent = \"#fff\"\n");
        assert_eq!(
            messages(&checked.errors),
            [
                "`acent`: unknown setting; did you mean `accent`?; known: accent, colors, columns, repo, sidebar, socials, title, toc"
            ]
        );
        let schema = schema(THEME);
        let values: Map<String, Value> =
            [("free".to_owned(), Value::from(1))].into_iter().collect();
        let checked = schema.check(
            &values,
            &Context {
                allow_unknown: true,
                ..Context::default()
            },
        );
        assert!(checked.errors.is_empty());
        assert_eq!(checked.value["free"], 1);
    }

    #[test]
    fn old_and_deprecated_names_warn() {
        let checked = check(
            &schema(THEME),
            "show_toc = false\nrepo = \"https://x.example/\"\n",
        );
        assert!(checked.errors.is_empty(), "{:?}", checked.errors);
        assert_eq!(checked.value["toc"], false);
        assert!(!checked.value.contains_key("show_toc"));
        assert_eq!(
            messages(&checked.warnings),
            [
                "`repo`: is deprecated: use `edit_url`",
                "`show_toc`: has been renamed to `toc`"
            ]
        );
        let checked = check(&schema(THEME), "show_toc = false\ntoc = true\n");
        assert_eq!(checked.errors.len(), 1, "{:?}", checked.errors);
    }

    #[test]
    fn required_fields_and_patterns() {
        let schema = schema(
            r#"
slug = { type = "string", required = true, pattern = "[a-z-]+" }
day = "date"
at = "datetime"
"#,
        );
        let checked = check(&schema, "");
        assert_eq!(messages(&checked.errors), ["`slug`: is required"]);
        let checked = check(
            &schema,
            "slug = \"Hello\"\nday = 2026-12-01\nat = 2026-12-01T09:30:00\n",
        );
        assert_eq!(
            messages(&checked.errors),
            ["`slug`: `Hello` does not match the pattern `[a-z-]+`"]
        );
        let checked = check(
            &schema,
            "slug = \"a\"\nday = 2026-12-01T09:30:00\nat = 2026-12-01\n",
        );
        // A `date` has no time; that of a `datetime` may be left out.
        assert_eq!(
            messages(&checked.errors),
            ["`day`: expected a date like `2026-12-01`, found `\"2026-12-01T09:30:00\"`"]
        );
    }

    #[test]
    fn bad_schemas_are_reported() {
        assert_eq!(
            schema_errors(
                r#"
a = "colour"
b = { type = "enum" }
c = { type = "string", default = 3 }
d = { type = "bool", min = 1 }
e = { type = "string", requird = true }
f = { type = "int", default = 1, required = true }
"#
            ),
            [
                "`a.type`: `colour` is not a type; use one of `string`, `int`, `float`, `bool`, `color`, `url`, `date`, `datetime`, `enum`, `image`, `page`, `ref`, `markup`, `list` or `object`",
                "`b.values`: an `enum` field needs `values`, a list of texts",
                "`c.default`: the default does not fit the field: expected text, found `3`",
                "`d.min`: a `bool` field has no `min`",
                "`e.requird`: unknown key; did you mean `required`?",
                "`f.required`: a field with a `default` cannot be `required`",
            ]
        );
    }

    #[test]
    fn bad_targets_are_reported() {
        assert_eq!(
            schema_errors(
                r#"
a = "ref"
b = { type = "ref", to = "blog" }
c = { type = "ref", to = "collection:blog", key = "x" }
d = { type = "ref", to = "data:team", key = 1 }
e = { type = "string", to = "data:team" }
"#
            ),
            [
                "`a.to`: a `ref` field needs `to`: `\"collection:blog\"` or `\"data:team.members\"`",
                "`b.to`: a `ref` field needs `to`: `\"collection:blog\"` or `\"data:team.members\"`",
                "`c.key`: only a `ref` to a data file has a `key`",
                "`d.key`: must be text",
                "`e.to`: only a `ref` field has `to`",
            ]
        );
    }

    #[test]
    fn null_is_no_value() {
        let schema = schema(
            "a = { type = \"int\", default = 2 }\nb = { type = \"int\", required = true }\n",
        );
        let values = [("a".to_owned(), Value::Null), ("b".to_owned(), Value::Null)];
        let checked = schema.check(&values.into_iter().collect(), &Context::default());
        assert_eq!(messages(&checked.errors), ["`b`: is required"]);
        assert_eq!(checked.value["a"], 2);
    }

    #[test]
    fn locates_keys_in_toml() {
        let text = "title = \"x\"\n\n[theme.options]\naccent = \"red\"\nlinks = [\"a\", \"b\"]\n";
        let path = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            locate(text, &path(&["theme", "options", "accent"])),
            Some((4, 1))
        );
        assert_eq!(
            locate(text, &path(&["theme", "options", "links", "1"])),
            Some((5, 15))
        );
        // A key that is not written: the closest table.
        assert_eq!(
            locate(text, &path(&["theme", "options", "nope"])),
            Some((3, 8))
        );
        assert_eq!(locate(text, &path(&["nothing"])), None);
    }
}
