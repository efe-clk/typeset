//! Reading a page's frontmatter: `#metadata((..))<frontmatter>`.
//!
//! The dictionary becomes a JSON object, so nothing Typst-specific leaves the
//! crate. Fields the site engine knows (title, date, tags, ...) are checked
//! here, where errors can still point at the source; other fields are kept
//! as they are.

use serde_json::{Map, Number, Value as Json};
use typst_library::World;
use typst_library::diag::{SourceResult, bail};
use typst_library::foundations::{Datetime, Label, Selector, Value};
use typst_library::introspection::{Introspector, MetadataElem};
use typst_utils::PicoStr;

/// What a known field must contain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A string; content is accepted and turned into plain text.
    Text,
    /// A `datetime` with a date.
    Date,
    Bool,
    Int,
    /// An array of strings; a single string is accepted as a list of one.
    TextList,
    /// The menus a page is in: a name, a dictionary with `name`, `title`,
    /// `weight` and `parent`, or an array of these.
    Menu,
}

/// The fields the site engine uses, and what they must contain.
pub(crate) const FIELDS: &[(&str, Kind)] = &[
    ("title", Kind::Text),
    ("summary", Kind::Text),
    ("date", Kind::Date),
    ("updated", Kind::Date),
    ("draft", Kind::Bool),
    ("noindex", Kind::Bool),
    ("weight", Kind::Int),
    ("series_order", Kind::Int),
    ("menu", Kind::Menu),
    ("tags", Kind::TextList),
    ("categories", Kind::TextList),
    ("aliases", Kind::TextList),
    ("author", Kind::TextList),
    ("template", Kind::Text),
    ("slug", Kind::Text),
    ("lang", Kind::Text),
    ("translation_key", Kind::Text),
    ("image", Kind::Text),
    ("canonical", Kind::Text),
    ("pdf", Kind::Bool),
    ("scripts", Kind::TextList),
    ("islands_load", Kind::Text),
];

/// Reads the frontmatter of a compiled document. A page without one has an
/// empty frontmatter.
pub(crate) fn read(
    world: &dyn World,
    introspector: &dyn Introspector,
) -> SourceResult<Map<String, Json>> {
    let label = Label::new(PicoStr::intern("frontmatter")).expect("label is not empty");
    let Ok(content) = introspector.query_label(label) else {
        // Either missing or not unique; the latter is an error.
        if introspector.label_count(label) > 1 {
            let span = introspector
                .query(&Selector::Label(label))
                .get(1)
                .map(|content| content.span())
                .unwrap_or_else(typst_syntax::Span::detached);
            bail!(span, "a page can only have one frontmatter");
        }
        return Ok(Map::new());
    };
    let span = content.span();
    let Some(metadata) = content.to_packed::<MetadataElem>() else {
        bail!(
            span, "the frontmatter must be a metadata element";
            hint: "write it as `#metadata((title: \"...\"))<frontmatter>`"
        );
    };
    let Value::Dict(dict) = &metadata.value else {
        bail!(
            span, "the frontmatter must be a dictionary, not {}", metadata.value.ty().short_name();
            hint: "write it as `#metadata((title: \"...\"))<frontmatter>`"
        );
    };

    let mut map = Map::new();
    for (key, value) in dict.iter() {
        let key = key.as_str();
        let converted = match FIELDS.iter().find(|(name, _)| *name == key) {
            // `none` leaves a known field unset.
            Some(_) if matches!(value, Value::None) => continue,
            Some(&(_, kind)) => known(kind, value),
            None => free(value),
        };
        match converted {
            Ok(json) => {
                map.insert(key.to_owned(), json);
            }
            Err(Problem { path, message }) => {
                let field: Vec<String> = std::iter::once(key.to_owned())
                    .chain(path.split('.').skip(1).map(str::to_owned))
                    .collect();
                let span = crate::field::span(world, span, &field).unwrap_or(span);
                bail!(span, "frontmatter field `{key}{path}` {message}")
            }
        }
    }
    Ok(map)
}

/// Why a value was rejected, and where inside the field.
struct Problem {
    /// Position inside the field, like `.colors.0`; empty for the field itself.
    path: String,
    message: String,
}

impl Problem {
    fn new(message: impl Into<String>) -> Self {
        Self {
            path: String::new(),
            message: message.into(),
        }
    }

    fn inside(mut self, part: &str) -> Self {
        self.path.insert_str(0, &format!(".{part}"));
        self
    }
}

fn type_name(value: &Value) -> &'static str {
    value.ty().short_name()
}

/// Converts a known field, checking its type.
fn known(kind: Kind, value: &Value) -> Result<Json, Problem> {
    let expected = match kind {
        Kind::Text => match text(value) {
            Some(text) => return Ok(Json::String(text)),
            None => "a string",
        },
        Kind::Date => match value {
            Value::Datetime(datetime @ (Datetime::Date(_) | Datetime::Datetime(_))) => {
                return Ok(Json::String(iso8601(datetime)));
            }
            Value::Datetime(Datetime::Time(_)) => {
                return Err(Problem::new(
                    "has a time but no date; use `datetime(year: .., month: .., day: ..)`",
                ));
            }
            _ => "a datetime, like `datetime(year: 2026, month: 12, day: 1)`",
        },
        Kind::Bool => match value {
            Value::Bool(b) => return Ok(Json::Bool(*b)),
            _ => "`true` or `false`",
        },
        Kind::Int => match value {
            Value::Int(i) => return Ok(Json::Number((*i).into())),
            _ => "an integer",
        },
        Kind::TextList => match value {
            Value::Array(array) => {
                let mut items = Vec::new();
                for (i, item) in array.iter().enumerate() {
                    match text(item) {
                        Some(text) => items.push(Json::String(text)),
                        None => {
                            return Err(Problem::new(format!(
                                "must be a string, not {}",
                                type_name(item)
                            ))
                            .inside(&i.to_string()));
                        }
                    }
                }
                return Ok(Json::Array(items));
            }
            _ => match text(value) {
                Some(text) => return Ok(Json::Array(vec![Json::String(text)])),
                None => "an array of strings, like `(\"a\", \"b\")`",
            },
        },
        Kind::Menu => {
            let places = match value {
                Value::Array(array) => array
                    .iter()
                    .enumerate()
                    .map(|(i, item)| menu_place(item).map_err(|p| p.inside(&i.to_string())))
                    .collect::<Result<_, _>>()?,
                other => vec![menu_place(other)?],
            };
            return Ok(Json::Array(places));
        }
    };
    Err(Problem::new(format!(
        "must be {expected}, not {}",
        type_name(value)
    )))
}

/// One place in a menu: `"main"`, or a dictionary with its `name`.
fn menu_place(value: &Value) -> Result<Json, Problem> {
    let mut place = Map::new();
    match value {
        Value::Str(name) => {
            place.insert("name".into(), Json::String(name.as_str().to_owned()));
        }
        Value::Dict(dict) => {
            for (key, item) in dict.iter() {
                let kind = match key.as_str() {
                    "name" | "title" | "parent" => Kind::Text,
                    "weight" => Kind::Int,
                    _ => {
                        return Err(Problem::new(
                            "is not known; a menu has `name`, `title`, `weight` and `parent`",
                        )
                        .inside(key.as_str()));
                    }
                };
                let item = known(kind, item).map_err(|problem| problem.inside(key.as_str()))?;
                place.insert(key.as_str().to_owned(), item);
            }
            if !place.contains_key("name") {
                return Err(Problem::new(
                    "needs the `name` of the menu, like `(name: \"main\", weight: 10)`",
                ));
            }
        }
        other => {
            return Err(Problem::new(format!(
                "must be the name of a menu or a dictionary, like `\"main\"` or \
                 `(name: \"main\", weight: 10)`, not {}",
                type_name(other)
            )));
        }
    }
    Ok(Json::Object(place))
}

/// A string, or content as plain text.
fn text(value: &Value) -> Option<String> {
    match value {
        Value::Str(s) => Some(s.as_str().to_owned()),
        Value::Content(content) => Some(content.plain_text().to_string()),
        _ => None,
    }
}

/// Converts a value to JSON as a free field of the frontmatter is: on
/// failure, where inside the value (`.0.size`, or empty) and why.
pub(crate) fn json(value: &Value) -> Result<Json, (String, String)> {
    free(value).map_err(|problem| (problem.path, problem.message))
}

/// Converts a free field: any value that has a JSON equivalent.
fn free(value: &Value) -> Result<Json, Problem> {
    Ok(match value {
        Value::None => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(i) => Json::Number((*i).into()),
        Value::Float(f) => match Number::from_f64(*f) {
            Some(number) => Json::Number(number),
            None => return Err(Problem::new("is not a finite number")),
        },
        Value::Str(_) | Value::Content(_) => Json::String(text(value).expect("text value")),
        Value::Datetime(datetime) => Json::String(iso8601(datetime)),
        Value::Array(array) => {
            let mut items = Vec::new();
            for (i, item) in array.iter().enumerate() {
                items.push(free(item).map_err(|problem| problem.inside(&i.to_string()))?);
            }
            Json::Array(items)
        }
        Value::Dict(dict) => {
            let mut map = Map::new();
            for (key, item) in dict.iter() {
                let json = free(item).map_err(|problem| problem.inside(key.as_str()))?;
                map.insert(key.as_str().to_owned(), json);
            }
            Json::Object(map)
        }
        other => {
            return Err(Problem::new(format!(
                "is {}, which has no JSON form; use none, a boolean, number, string, \
                 content, datetime, array or dictionary",
                type_name(other)
            )));
        }
    })
}

/// ISO 8601: `2026-12-01`, `2026-12-01T09:30:00` or `09:30:00`. Typst
/// datetimes have no time zone, so none is written.
fn iso8601(datetime: &Datetime) -> String {
    let date = || {
        format!(
            "{:04}-{:02}-{:02}",
            datetime.year().unwrap_or_default(),
            datetime.month().unwrap_or_default(),
            datetime.day().unwrap_or_default()
        )
    };
    let time = || {
        format!(
            "{:02}:{:02}:{:02}",
            datetime.hour().unwrap_or_default(),
            datetime.minute().unwrap_or_default(),
            datetime.second().unwrap_or_default()
        )
    };
    match datetime {
        Datetime::Date(_) => date(),
        Datetime::Time(_) => time(),
        Datetime::Datetime(_) => format!("{}T{}", date(), time()),
    }
}
