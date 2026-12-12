//! The site's theme: `themes/<name>/`, described by its `theme.toml`.
//!
//! A theme is a folder of templates, assets, words and other files that a
//! site uses under its own (see [`crate::templates`], [`crate::i18n`] and
//! [`crate::site`]). Its `theme.toml` names it, gives its version, the
//! typeset versions it works with and the settings it takes. A theme folder
//! without `theme.toml` still works: its name is the folder's, and it has no
//! version or settings.
//!
//! Unknown keys are errors, and every error names the line of `theme.toml`
//! it is about.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use nodejs_semver::{Range, Version};
use serde::Deserialize;

use crate::config::{CONFIG_FILE, check_lang, is_name};
use crate::schema::{self, Context, Kind, Schema};
use crate::templates::THEMES_DIR;

/// The file that describes a theme, in its folder.
pub const THEME_FILE: &str = "theme.toml";

/// The only `schema_version` of `theme.toml` this version of typeset
/// understands.
pub const SCHEMA_VERSION: u32 = 1;

/// How many themes can be stacked: the site's and two it builds on.
pub const MAX_DEPTH: usize = 3;

/// The version of typeset a theme's `typeset` range is checked against.
const TYPESET_VERSION: &str = env!("CARGO_PKG_VERSION");

/// A theme a site uses.
#[derive(Debug, Clone)]
pub struct Theme {
    /// The theme's name: its folder under `themes/`.
    pub name: String,
    /// The theme's folder, relative to the site root.
    pub dir: PathBuf,
    /// Its `theme.toml`, if it has one.
    pub manifest: Option<Manifest>,
    /// The site's settings for the theme, checked, with defaults filled
    /// in ([`Theme::apply_options`]).
    pub options: serde_json::Map<String, serde_json::Value>,
    /// The themes this one is built on (`extends`), the closest first.
    pub parents: Vec<Theme>,
    /// The settings the theme takes: its own `[options]` over those of the
    /// themes it extends.
    pub schema: Schema,
}

/// A theme's `theme.toml`.
#[derive(Debug, Clone)]
pub struct Manifest {
    pub name: String,
    pub version: Version,
    /// The typeset versions the theme works with, e.g. `>=0.6, <0.8`.
    pub typeset: Option<Range>,
    pub description: Option<String>,
    pub license: Option<String>,
    pub authors: Vec<String>,
    pub homepage: Option<String>,
    /// The theme this one is built on.
    pub extends: Option<String>,
    /// The languages the theme has words for, in `i18n/`.
    pub languages: Vec<String>,
    /// npm packages the theme's scripts import: name → version range.
    pub npm: BTreeMap<String, Range>,
    /// The settings the theme takes, `[options.<name>]`.
    pub options: Schema,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    schema_version: u32,
    name: toml::Spanned<String>,
    version: toml::Spanned<String>,
    typeset: Option<toml::Spanned<String>>,
    description: Option<String>,
    license: Option<String>,
    #[serde(default)]
    authors: Vec<String>,
    homepage: Option<String>,
    extends: Option<toml::Spanned<String>>,
    #[serde(default)]
    languages: Vec<toml::Spanned<String>>,
    #[serde(default)]
    npm: BTreeMap<String, toml::Spanned<String>>,
    #[serde(default)]
    options: toml::Table,
}

/// Why a theme could not be loaded.
#[derive(Debug, thiserror::Error)]
pub enum ThemeError {
    #[error("the theme `{name}` does not exist; expected the folder `{}`", dir.display())]
    Missing { name: String, dir: PathBuf },
    #[error("cannot read `{}`: {source}", path.display())]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{}{}: {message}", path.display(), location.map(|(l, c)| format!(":{l}:{c}")).unwrap_or_default())]
    Invalid {
        /// `themes/<name>/theme.toml`.
        path: PathBuf,
        /// Line and column (1-based), if known.
        location: Option<(usize, usize)>,
        message: String,
    },
}

impl Theme {
    /// Loads the theme `name` of the site in `root`, with the themes it
    /// extends.
    pub fn load(root: &Path, name: &str) -> Result<Self, ThemeError> {
        let mut chain = vec![Self::load_one(root, name)?];
        loop {
            let child = chain
                .last()
                .expect("the chain starts with the site's theme");
            let Some(parent) = child.manifest.as_ref().and_then(|m| m.extends.clone()) else {
                break;
            };
            let names = || {
                chain
                    .iter()
                    .map(|theme| format!("`{}`", theme.name))
                    .chain([format!("`{parent}`")])
                    .collect::<Vec<_>>()
                    .join(" → ")
            };
            let message = if chain.iter().any(|theme| theme.name == parent) {
                Some(format!(
                    "`extends`: the themes extend each other in a circle: {}",
                    names()
                ))
            } else if chain.len() == MAX_DEPTH {
                Some(format!(
                    "`extends`: at most {MAX_DEPTH} themes can be stacked: {}",
                    names()
                ))
            } else {
                None
            };
            let loaded = match message {
                Some(message) => Err(message),
                None => Self::load_one(root, &parent).map_err(|err| match err {
                    ThemeError::Missing { dir, .. } => format!(
                        "`extends`: the theme `{parent}` does not exist; expected the folder `{}`",
                        slash(&dir)
                    ),
                    other => other.to_string(),
                }),
            };
            match loaded {
                Ok(theme) => chain.push(theme),
                Err(message) => {
                    let path = child.dir.join(THEME_FILE);
                    let location = std::fs::read_to_string(root.join(&path))
                        .ok()
                        .and_then(|text| schema::locate(&text, &["extends".to_owned()]));
                    return Err(ThemeError::Invalid {
                        path,
                        location,
                        message,
                    });
                }
            }
        }
        // The settings: the farthest theme's first, each closer one's over them.
        let mut schema = Schema::default();
        for theme in chain.iter().rev() {
            let Some(manifest) = &theme.manifest else {
                continue;
            };
            for (name, field) in &manifest.options.fields {
                if let Some(base) = schema.fields.iter_mut().find(|(n, _)| n == name) {
                    let (old, new) = (
                        schema::kind_name(&base.1.kind),
                        schema::kind_name(&field.kind),
                    );
                    if old != new {
                        let path = theme.dir.join(THEME_FILE);
                        let key = ["options".to_owned(), name.clone(), "type".to_owned()];
                        let location = std::fs::read_to_string(root.join(&path))
                            .ok()
                            .and_then(|text| schema::locate(&text, &key));
                        return Err(ThemeError::Invalid {
                            path,
                            location,
                            message: format!(
                                "`options.{name}` is a `{new}`, but the theme it extends has it as a `{old}`; \
                                 a theme can change a setting's default, not its type"
                            ),
                        });
                    }
                    base.1 = field.over(&base.1);
                } else {
                    schema.fields.push((name.clone(), field.clone()));
                }
            }
        }
        schema.fields.sort_by(|a, b| a.0.cmp(&b.0));
        let mut theme = chain.remove(0);
        theme.parents = chain;
        theme.schema = schema;
        Ok(theme)
    }

    /// The theme and the themes it extends, the site's theme first.
    pub fn chain(&self) -> impl Iterator<Item = &Theme> {
        std::iter::once(self).chain(&self.parents)
    }

    /// The folders of [`Theme::chain`], relative to the site root, the
    /// site's theme first: a file in an earlier one wins.
    pub fn dirs(&self) -> Vec<&Path> {
        self.chain().map(|theme| theme.dir.as_path()).collect()
    }

    /// Loads one theme, without the themes it extends.
    fn load_one(root: &Path, name: &str) -> Result<Self, ThemeError> {
        let dir = Path::new(THEMES_DIR).join(name);
        if !root.join(&dir).is_dir() {
            return Err(ThemeError::Missing {
                name: name.to_owned(),
                dir,
            });
        }
        let path = dir.join(THEME_FILE);
        let manifest = match std::fs::read_to_string(root.join(&path)) {
            Ok(text) => Some(Manifest::parse(&text, name, &path)?),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
            Err(source) => return Err(ThemeError::Read { path, source }),
        };
        Ok(Self {
            name: name.to_owned(),
            dir,
            manifest,
            options: serde_json::Map::new(),
            parents: Vec::new(),
            schema: Schema::default(),
        })
    }

    /// Checks the site's settings for the theme (`[theme.options]` of
    /// `site.toml`, whose text is `site_toml`) and keeps them, defaults
    /// filled in. Returns the errors and the warnings, each with its line.
    pub fn apply_options(
        &mut self,
        options: &toml::Table,
        site_toml: &str,
    ) -> (Vec<String>, Vec<String>) {
        let at = |path: &[String]| {
            let mut full = vec!["theme".to_owned(), "options".to_owned()];
            full.extend(path.iter().cloned());
            let location = schema::locate(site_toml, &full)
                .map(|(line, column)| format!(":{line}:{column}"))
                .unwrap_or_default();
            format!("{CONFIG_FILE}{location}: `{}`", full.join("."))
        };
        if self.schema.fields.is_empty() {
            if options.is_empty() {
                return (Vec::new(), Vec::new());
            }
            let why = if self.manifest.is_none() && self.parents.is_empty() {
                format!(" (it has no `{THEME_FILE}`)")
            } else {
                String::new()
            };
            return (
                vec![format!(
                    "{}: the theme `{}` has no settings{why}",
                    at(&[]),
                    self.name
                )],
                Vec::new(),
            );
        }
        let serde_json::Value::Object(values) =
            schema::json_from_toml(&toml::Value::Table(options.clone()))
        else {
            unreachable!("a table becomes an object")
        };
        let checked = self.schema.check(&values, &Context::default());
        self.options = checked.value;
        let messages = |issues: Vec<schema::Issue>| {
            issues
                .into_iter()
                .map(|issue| format!("{}: {}", at(&issue.path), issue.message))
                .collect()
        };
        (messages(checked.errors), messages(checked.warnings))
    }

    /// The settings that become CSS custom properties (`css = "--name"`
    /// in `theme.toml`): property name and CSS value, sorted by name.
    /// Settings without a value are left out.
    pub fn css_properties(&self) -> Vec<(String, String)> {
        let mut properties: Vec<(String, String)> = self
            .schema
            .fields
            .iter()
            .filter_map(|(name, field)| {
                let property = field.extra.get("css")?.as_str()?;
                let value = css_value(&field.kind, self.options.get(name)?)?;
                Some((property.to_owned(), value))
            })
            .collect();
        properties.sort();
        properties
    }

    /// The TypeScript type of `theme` in the `typeset` module of scripts:
    /// its settings typed by the theme's schema.
    pub fn typescript_type(&self) -> String {
        let options = typescript_object(&self.schema, 1);
        format!(
            "{{\n    readonly name: string;\n    readonly version: string | null;\n    \
             readonly css: string | null;\n    readonly options: {options};\n  }}"
        )
    }

    /// The stylesheet of [`Theme::css_properties`] and its file name
    /// (`theme.<hash>.css`), if there are any. `html:root` wins over a
    /// theme's own `:root` defaults, whatever their order.
    pub fn css_file(&self) -> Option<(String, Vec<u8>)> {
        let properties = self.css_properties();
        if properties.is_empty() {
            return None;
        }
        let body: Vec<String> = properties
            .iter()
            .map(|(property, value)| format!("{property}:{value}"))
            .collect();
        let css = format!("html:root{{{}}}\n", body.join(";")).into_bytes();
        let name = format!("theme.{}.css", &typeset_typst::content_hash(&css)[..10]);
        Some((name, css))
    }

    /// A warning for each theme of [`Theme::chain`] that says it does not
    /// work with this version of typeset.
    pub fn compatibility_warnings(&self) -> Vec<String> {
        self.chain()
            .filter_map(Theme::compatibility_warning)
            .collect()
    }

    /// A warning if the theme says it does not work with this version of
    /// typeset.
    fn compatibility_warning(&self) -> Option<String> {
        let manifest = self.manifest.as_ref()?;
        let range = manifest.typeset.as_ref()?;
        (!manifest.compatible()).then(|| {
            format!(
                "{}: the theme `{}` works with typeset `{range}`, not with this version \
                 ({TYPESET_VERSION}); update the theme or typeset",
                slash(&self.dir.join(THEME_FILE)),
                self.name
            )
        })
    }
}

/// The folder of a theme's Typst helpers, with `lib.typ` in it.
pub const TYPST_DIR: &str = "typst";

/// The Typst packages of a site's themes (see
/// [`typeset_typst::EnvironmentOptions::theme_packages`]): `theme-<name>`
/// for every theme of the chain with `typst/lib.typ`, and `theme` for the
/// first of them.
pub fn typst_packages(root: &Path, theme: &Theme) -> Vec<(String, PathBuf)> {
    let mut packages = Vec::new();
    for theme in theme.chain() {
        let dir = theme.dir.join(TYPST_DIR);
        if root.join(&dir).join("lib.typ").is_file() {
            if packages.is_empty() {
                packages.push(("theme".to_owned(), dir.clone()));
            }
            packages.push((format!("theme-{}", theme.name), dir));
        }
    }
    packages
}

impl Manifest {
    /// Whether the theme says it works with this version of typeset (or
    /// says nothing).
    pub fn compatible(&self) -> bool {
        match (&self.typeset, Version::parse(TYPESET_VERSION)) {
            (Some(range), Ok(version)) => range.satisfies(&version),
            _ => true,
        }
    }

    /// Parses the text of the `theme.toml` of the theme in folder `folder`;
    /// `path` names the file in errors.
    pub fn parse(text: &str, folder: &str, path: &Path) -> Result<Self, ThemeError> {
        let invalid = |span: Option<std::ops::Range<usize>>, message: String| ThemeError::Invalid {
            path: path.to_owned(),
            location: span.map(|span| line_column(text, span.start)),
            message,
        };
        let raw: Raw =
            toml::from_str(text).map_err(|err| invalid(err.span(), err.message().to_owned()))?;

        if raw.schema_version != SCHEMA_VERSION {
            return Err(invalid(
                None,
                format!(
                    "`schema_version` {} is not supported; this version of typeset reads \
                     `schema_version = {SCHEMA_VERSION}`",
                    raw.schema_version
                ),
            ));
        }
        let name = raw.name.get_ref();
        if !is_name(name) {
            return Err(invalid(
                Some(raw.name.span()),
                format!("`name`: `{name}` must be letters, digits, `-` or `_`"),
            ));
        }
        if name != folder {
            return Err(invalid(
                Some(raw.name.span()),
                format!(
                    "`name` is `{name}`, but the theme's folder is `{folder}`; they must be the same"
                ),
            ));
        }
        let version = Version::parse(raw.version.get_ref()).map_err(|_| {
            invalid(
                Some(raw.version.span()),
                format!(
                    "`version`: `{}` is not a version like `1.2.0`",
                    raw.version.get_ref()
                ),
            )
        })?;
        let typeset = raw
            .typeset
            .map(|range| {
                Range::parse(range.get_ref()).map_err(|_| {
                    invalid(
                        Some(range.span()),
                        format!(
                            "`typeset`: `{}` is not a version range like `>=0.6, <0.8`",
                            range.get_ref()
                        ),
                    )
                })
            })
            .transpose()?;
        if let Some(extends) = &raw.extends {
            let parent = extends.get_ref();
            if !is_name(parent) {
                return Err(invalid(
                    Some(extends.span()),
                    format!("`extends`: `{parent}` must be the name of a theme in `themes/`"),
                ));
            }
            if parent == name {
                return Err(invalid(
                    Some(extends.span()),
                    "`extends`: a theme cannot extend itself".to_owned(),
                ));
            }
        }
        let mut languages = Vec::new();
        for lang in &raw.languages {
            check_lang(lang.get_ref(), "languages")
                .map_err(|message| invalid(Some(lang.span()), message))?;
            if !languages.contains(lang.get_ref()) {
                languages.push(lang.get_ref().clone());
            }
        }
        let mut npm = BTreeMap::new();
        for (package, range) in raw.npm {
            let parsed = Range::parse(range.get_ref()).map_err(|_| {
                invalid(
                    Some(range.span()),
                    format!(
                        "`npm.{package}`: `{}` is not a version range like `^10.2`",
                        range.get_ref()
                    ),
                )
            })?;
            npm.insert(package, parsed);
        }
        let options = Schema::parse(&raw.options, &["css"]).map_err(|issues| {
            let issue = &issues[0];
            let mut key_path = vec!["options".to_owned()];
            key_path.extend(issue.path.iter().cloned());
            ThemeError::Invalid {
                path: path.to_owned(),
                location: schema::locate(text, &key_path),
                message: format!("`{}`: {}", key_path.join("."), issue.message),
            }
        })?;
        for (option, field) in &options.fields {
            let Some(css) = field.extra.get("css") else {
                continue;
            };
            let at = vec!["options".to_owned(), option.clone(), "css".to_owned()];
            let fail = |message: String| ThemeError::Invalid {
                path: path.to_owned(),
                location: schema::locate(text, &at),
                message: format!("`{}`: {message}", at.join(".")),
            };
            let Some(property) = css.as_str() else {
                return Err(fail("must be a CSS custom property like `--accent`".into()));
            };
            let valid = property.strip_prefix("--").is_some_and(|rest| {
                !rest.is_empty()
                    && rest
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            });
            if !valid {
                return Err(fail(format!(
                    "`{property}` is not a CSS custom property like `--accent`"
                )));
            }
            if matches!(field.kind, Kind::List { .. } | Kind::Object(_)) {
                return Err(fail(
                    "only a setting with a single value can become a CSS property".into(),
                ));
            }
        }
        Ok(Self {
            name: name.clone(),
            version,
            typeset,
            description: raw.description,
            license: raw.license,
            authors: raw.authors,
            homepage: raw.homepage,
            extends: raw.extends.map(toml::Spanned::into_inner),
            languages,
            npm,
            options,
        })
    }
}

impl fmt::Display for Theme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.manifest {
            Some(manifest) => write!(f, "{} {}", self.name, manifest.version),
            None => f.write_str(&self.name),
        }
    }
}

/// A schema's fields as a TypeScript object type; a field with neither a
/// default nor `required` may be `null`.
fn typescript_object(schema: &Schema, depth: usize) -> String {
    if schema.fields.is_empty() {
        return "{}".to_owned();
    }
    let indent = "  ".repeat(depth + 2);
    let mut text = String::from("{\n");
    for (name, field) in &schema.fields {
        let mut kind = typescript_kind(&field.kind, depth + 1);
        // An object always has its fields, even without a value.
        if field.default.is_none() && !field.required && !matches!(field.kind, Kind::Object(_)) {
            kind.push_str(" | null");
        }
        text += &format!(
            "{indent}readonly {}: {kind};\n",
            serde_json::Value::from(name.as_str())
        );
    }
    text + &"  ".repeat(depth + 1) + "}"
}

fn typescript_kind(kind: &Kind, depth: usize) -> String {
    match kind {
        Kind::Int { .. } | Kind::Float { .. } => "number".into(),
        Kind::Bool => "boolean".into(),
        Kind::Enum(values) => values
            .iter()
            .map(|value| serde_json::Value::from(value.as_str()).to_string())
            .collect::<Vec<_>>()
            .join(" | "),
        Kind::List { items, .. } => format!("readonly ({})[]", typescript_kind(items, depth)),
        Kind::Object(schema) => typescript_object(schema, depth),
        Kind::String { .. }
        | Kind::Color
        | Kind::Url
        | Kind::Date
        | Kind::Datetime
        | Kind::Image => "string".into(),
    }
}

/// A setting's value in CSS: colours and numbers as they are, `true` as
/// `1`, simple words as they are, other text quoted.
fn css_value(kind: &Kind, value: &serde_json::Value) -> Option<String> {
    Some(match (kind, value) {
        (_, serde_json::Value::Null) => return None,
        (_, serde_json::Value::Bool(b)) => if *b { "1" } else { "0" }.to_owned(),
        (_, serde_json::Value::Number(n)) => n.to_string(),
        (Kind::Color, serde_json::Value::String(color)) => color.clone(),
        (Kind::Enum(_), serde_json::Value::String(word))
            if word
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') =>
        {
            word.clone()
        }
        (_, serde_json::Value::String(text)) => {
            let mut quoted = String::from("\"");
            for c in text.chars() {
                match c {
                    '"' | '\\' => {
                        quoted.push('\\');
                        quoted.push(c);
                    }
                    '\n' => quoted.push_str("\\a "),
                    '<' => quoted.push_str("\\3c "),
                    c if c.is_control() => {}
                    c => quoted.push(c),
                }
            }
            quoted.push('"');
            quoted
        }
        _ => return None,
    })
}

/// Line and column (1-based) of a byte offset.
fn line_column(text: &str, offset: usize) -> (usize, usize) {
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

fn slash(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Manifest, ThemeError> {
        Manifest::parse(text, "docs", Path::new("themes/docs/theme.toml"))
    }

    const MINIMAL: &str = "schema_version = 1\nname = \"docs\"\nversion = \"1.2.0\"\n";

    #[test]
    fn reads_a_full_manifest() {
        let manifest = parse(
            r##"schema_version = 1
name = "docs"
version = "1.2.0"
typeset = ">=0.6, <0.8"
description = "A documentation theme"
license = "MIT"
authors = ["Ada"]
homepage = "https://example.com/"
extends = "default"
languages = ["tr", "en", "tr"]

[npm]
preact = "^10.24"

[options.accent]
type = "color"
default = "#6B3FE7"
"##,
        )
        .unwrap();
        assert_eq!(manifest.version.to_string(), "1.2.0");
        assert_eq!(manifest.extends.as_deref(), Some("default"));
        assert_eq!(manifest.languages, ["tr", "en"]);
        assert!(manifest.npm.contains_key("preact"));
        assert!(manifest.options.field("accent").is_some());
    }

    #[test]
    fn errors_name_the_line() {
        let err = parse(&format!("{MINIMAL}colour = \"red\"\n")).unwrap_err();
        let message = err.to_string();
        assert!(
            message.starts_with("themes/docs/theme.toml:4:1: "),
            "{message}"
        );
        assert!(message.contains("colour"), "{message}");

        let err = parse("schema_version = 1\nname = \"docs\"\nversion = \"one\"\n").unwrap_err();
        assert!(
            err.to_string().starts_with("themes/docs/theme.toml:3:11: "),
            "{err}"
        );
    }

    #[test]
    fn the_name_must_be_the_folder() {
        let err = parse("schema_version = 1\nname = \"blog\"\nversion = \"1.0.0\"\n").unwrap_err();
        assert!(err.to_string().contains("folder is `docs`"), "{err}");
    }

    #[test]
    fn rejects_bad_values() {
        for (extra, wanted) in [
            ("typeset = \"soon\"", "`typeset`"),
            ("extends = \"docs\"", "cannot extend itself"),
            ("extends = \"../x\"", "`extends`"),
            ("languages = [\"Turkish\"]", "language code"),
            ("[npm]\npreact = \"latest please\"", "`npm.preact`"),
        ] {
            let err = parse(&format!("{MINIMAL}{extra}\n")).unwrap_err();
            assert!(err.to_string().contains(wanted), "{extra}: {err}");
        }
        let err = parse("schema_version = 2\nname = \"docs\"\nversion = \"1.0.0\"\n").unwrap_err();
        assert!(err.to_string().contains("schema_version"), "{err}");
    }

    #[test]
    fn checks_the_typeset_version() {
        let theme = |range: &str| Theme {
            name: "docs".into(),
            dir: PathBuf::from("themes/docs"),
            options: serde_json::Map::new(),
            manifest: Some(parse(&format!("{MINIMAL}typeset = \"{range}\"\n")).unwrap()),
            parents: Vec::new(),
            schema: Schema::default(),
        };
        assert_eq!(
            theme(&format!("={TYPESET_VERSION}")).compatibility_warning(),
            None
        );
        let warning = theme("<0.1").compatibility_warning().unwrap();
        assert!(warning.starts_with("themes/docs/theme.toml: "), "{warning}");
        assert!(warning.contains("<0.1"), "{warning}");
    }

    #[test]
    fn css_values_are_safe() {
        let text = Kind::String {
            pattern: None,
            min: None,
            max: None,
        };
        let css = |kind: &Kind, value: serde_json::Value| css_value(kind, &value);
        assert_eq!(css(&Kind::Color, "#fff".into()).unwrap(), "#fff");
        assert_eq!(
            css(
                &Kind::Int {
                    min: None,
                    max: None
                },
                3.into()
            )
            .unwrap(),
            "3"
        );
        assert_eq!(css(&Kind::Bool, true.into()).unwrap(), "1");
        assert_eq!(
            css(&Kind::Enum(vec!["wide".into()]), "wide".into()).unwrap(),
            "wide"
        );
        assert_eq!(
            css(&text, "a \"b\" \\ </style>\n".into()).unwrap(),
            r#""a \"b\" \\ \3c /style>\a ""#
        );
        assert_eq!(css(&text, serde_json::Value::Null), None);
    }

    #[test]
    fn typescript_types_follow_the_schema() {
        let manifest = parse(&format!(
            "{MINIMAL}[options]\ntitle = \"string\"\nside = {{ type = \"enum\", values = [\"left\", \"right\"], default = \"left\" }}\n\
             links = {{ type = \"list\", items = \"url\", default = [] }}\n\
             box = {{ type = \"object\", fields = {{ n = {{ type = \"int\", default = 1 }} }} }}\n"
        ))
        .unwrap();
        let theme = Theme {
            name: "docs".into(),
            dir: PathBuf::from("themes/docs"),
            schema: manifest.options.clone(),
            manifest: Some(manifest),
            options: serde_json::Map::new(),
            parents: Vec::new(),
        };
        let types = theme.typescript_type();
        for line in [
            r#"readonly "title": string | null;"#,
            r#"readonly "side": "left" | "right";"#,
            r#"readonly "links": readonly (string)[];"#,
            r#"readonly "n": number;"#,
        ] {
            assert!(types.contains(line), "{line}\n{types}");
        }
        assert!(!types.contains(r#""box": {} | null"#), "{types}");
    }
}
