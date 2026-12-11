//! `typeset theme info`: a theme's settings, as a Markdown table for its
//! README or as JSON.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::schema::{Field, Kind, Schema, Text, kind_name};
use crate::theme::Theme;
use crate::theme_check::{Staged, stage};

/// The theme in `dir`, with the settings of the themes it extends.
pub fn load(dir: &Path) -> Result<Theme, String> {
    let Staged { theme, .. } = stage(dir)?;
    Ok(theme)
}

/// Every setting with its dotted name, those inside an `object` after it.
fn settings<'a>(schema: &'a Schema, prefix: &str, out: &mut Vec<(String, &'a Field)>) {
    for (name, field) in &schema.fields {
        let name = format!("{prefix}{name}");
        out.push((name.clone(), field));
        if let Kind::Object(inner) = &field.kind {
            settings(inner, &format!("{name}."), out);
        }
    }
}

/// The settings as a Markdown table, with the descriptions in `lang`.
/// Turkish gets Turkish headings.
pub fn markdown(theme: &Theme, lang: &str) -> String {
    let turkish = lang == "tr";
    let mut rows = Vec::new();
    settings(&theme.schema, "", &mut rows);
    if rows.is_empty() {
        return if turkish {
            "Bu temanın ayarı yok.\n".into()
        } else {
            "This theme has no settings.\n".into()
        };
    }
    let mut out = String::from(if turkish {
        "| Ayar | Tür | Varsayılan | Açıklama |\n|---|---|---|---|\n"
    } else {
        "| Setting | Type | Default | Description |\n|---|---|---|---|\n"
    });
    for (name, field) in rows {
        let default = match &field.default {
            Some(value) => format!("`{value}`"),
            None if field.required && turkish => "zorunlu".into(),
            None if field.required => "required".into(),
            None => "–".into(),
        };
        let description = field
            .description
            .as_ref()
            .or(field.label.as_ref())
            .map(|text| in_language(text, lang))
            .unwrap_or_default();
        out += &format!(
            "| `{name}` | {} | {} | {} |\n",
            cell(&describe_kind(&field.kind)),
            cell(&default),
            cell(description)
        );
    }
    out
}

/// A text as a table cell: on one line, without ending the cell.
fn cell(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('|', "\\|")
}

/// `text` in `lang`, else in English, else in any language.
fn in_language<'a>(text: &'a Text, lang: &str) -> &'a str {
    match text {
        Text::One(text) => text,
        Text::PerLang(texts) => texts
            .get(lang)
            .or_else(|| texts.get("en"))
            .or_else(|| texts.values().next())
            .map_or("", String::as_str),
    }
}

/// A type with its limits: `int (1–4)`, `enum: `left`, `right``.
fn describe_kind(kind: &Kind) -> String {
    let name = kind_name(kind);
    let range = |min: Option<String>, max: Option<String>| match (min, max) {
        (Some(min), Some(max)) => format!("{name} ({min}–{max})"),
        (Some(min), None) => format!("{name} (≥ {min})"),
        (None, Some(max)) => format!("{name} (≤ {max})"),
        (None, None) => name.to_owned(),
    };
    match kind {
        Kind::Int { min, max } => range(min.map(|n| n.to_string()), max.map(|n| n.to_string())),
        Kind::Float { min, max } => range(min.map(|n| n.to_string()), max.map(|n| n.to_string())),
        Kind::Enum(values) => format!("enum: `{}`", values.join("`, `")),
        Kind::List { items, .. } => format!("list ({})", describe_kind(items)),
        _ => name.to_owned(),
    }
}

/// The theme and its settings as one JSON object.
pub fn json(theme: &Theme) -> Value {
    let mut rows = Vec::new();
    settings(&theme.schema, "", &mut rows);
    let settings: Vec<Value> = rows
        .into_iter()
        .map(|(name, field)| setting_json(&name, field))
        .collect();
    let manifest = theme.manifest.as_ref();
    json!({
        "name": theme.name,
        "version": manifest.map(|m| m.version.to_string()),
        "description": manifest.and_then(|m| m.description.clone()),
        "extends": manifest.and_then(|m| m.extends.clone()),
        "languages": manifest.map(|m| m.languages.clone()).unwrap_or_default(),
        "settings": settings,
    })
}

fn setting_json(name: &str, field: &Field) -> Value {
    let mut out = Map::new();
    out.insert("name".into(), name.into());
    kind_json(&field.kind, &mut out);
    out.insert("required".into(), field.required.into());
    out.insert("default".into(), field.default.clone().unwrap_or_default());
    for (key, text) in [("label", &field.label), ("description", &field.description)] {
        if let Some(text) = text {
            let text = match text {
                Text::One(text) => json!(text),
                Text::PerLang(texts) => json!(texts),
            };
            out.insert(key.into(), text);
        }
    }
    if let Some(message) = &field.deprecated {
        out.insert("deprecated".into(), message.as_str().into());
    }
    if let Some(old) = &field.renamed_from {
        out.insert("renamed_from".into(), old.as_str().into());
    }
    if let Some(css) = field.extra.get("css").and_then(toml::Value::as_str) {
        out.insert("css".into(), css.into());
    }
    Value::Object(out)
}

/// Adds a type and its limits, with the keys of `theme.toml`.
fn kind_json(kind: &Kind, out: &mut Map<String, Value>) {
    out.insert("type".into(), kind_name(kind).into());
    let mut add = |key: &str, value: Option<Value>| {
        if let Some(value) = value {
            out.insert(key.into(), value);
        }
    };
    match kind {
        Kind::String { pattern, min, max } => {
            add("pattern", pattern.as_ref().map(|p| p.as_str().into()));
            add("min", min.map(Value::from));
            add("max", max.map(Value::from));
        }
        Kind::Int { min, max } => {
            add("min", min.map(Value::from));
            add("max", max.map(Value::from));
        }
        Kind::Float { min, max } => {
            add("min", min.map(Value::from));
            add("max", max.map(Value::from));
        }
        Kind::Enum(values) => add("values", Some(json!(values))),
        Kind::List { items, min, max } => {
            let mut inner = Map::new();
            kind_json(items, &mut inner);
            add("items", Some(Value::Object(inner)));
            add("min", min.map(Value::from));
            add("max", max.map(Value::from));
        }
        _ => {}
    }
}
