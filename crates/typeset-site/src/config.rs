//! The site configuration: `site.toml`.
//!
//! Settings come from several layers; a later layer wins:
//!
//! 1. defaults,
//! 2. `site.toml`,
//! 3. the selected profile, `[env.<name>]` in `site.toml`,
//! 4. environment variables: `TYPESET_BASE_URL`, `TYPESET_BUILD__MINIFY`, ...
//!    (`__` separates table levels),
//! 5. command-line options.
//!
//! Every layer is checked on its own, so an error names the layer that
//! caused it. Unknown keys are errors: a typo is never silently ignored.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use toml::{Table, Value};
use url::Url;

/// The configuration file, at the root of a site.
pub const CONFIG_FILE: &str = "site.toml";

/// The only `schema_version` this version of typeset understands.
pub const SCHEMA_VERSION: u32 = 1;

/// Environment variables starting with this prefix set configuration keys.
pub const VAR_PREFIX: &str = "TYPESET_";

/// The variable that chooses the profile; it is not a configuration key.
const ENV_VAR: &str = "TYPESET_ENV";

/// The profiles of typeset's own commands (`typeset build`, `typeset dev`): they can be
/// chosen with `--env` or `TYPESET_ENV` even when `site.toml` does not define
/// them.
const BUILT_IN_PROFILES: &[&str] = &["production", "development"];

/// A validated site configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    /// The selected profile, e.g. `production`.
    pub profile: String,
    /// The site's name.
    pub title: String,
    /// Who writes the site, for feeds; if missing, feeds name the site.
    pub author: Option<String>,
    /// Where the site is published; an absolute `http(s)` URL whose path
    /// ends with `/`.
    pub base_url: Url,
    /// The language of pages that don't state one, e.g. `tr`.
    pub default_lang: String,
    /// All languages of the site, `default_lang` first.
    pub languages: Vec<String>,
    /// The theme folder under `themes/`, if any.
    pub theme: Option<String>,
    /// The theme's settings, `[theme.options]`, as written; checked
    /// against the theme's schema when the site is loaded.
    pub theme_options: Table,
    /// Named menus, e.g. `main`.
    pub menus: BTreeMap<String, Vec<MenuItem>>,
    /// Settings of single languages, `[lang.<code>]`; each code is one of
    /// `languages`.
    pub lang: BTreeMap<String, LangSettings>,
    /// Taxonomies, by name (`tags`, `categories`, ...).
    pub taxonomies: BTreeMap<String, Taxonomy>,
    /// Build switches.
    pub build: Build,
    pub images: Images,
    pub feeds: Feeds,
    pub seo: Seo,
    pub scripts: Scripts,
    pub hooks: Hooks,
    /// Free values for templates and pages (`[extra]`).
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// What one language has of its own, `[lang.<code>]`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LangSettings {
    /// The site's name in this language.
    pub title: Option<String>,
    /// Menus in this language; they replace the menus of the same name.
    #[serde(default)]
    pub menu: BTreeMap<String, Vec<MenuItem>>,
}

impl Config {
    /// The taxonomies that make pages related.
    pub fn related_by(&self) -> Vec<String> {
        self.build.related.by.clone().unwrap_or_else(|| {
            self.taxonomies
                .keys()
                .filter(|name| *name != crate::relations::SERIES)
                .cloned()
                .collect()
        })
    }

    /// The site's name in `lang`: its `[lang.<code>] title`, else `title`.
    pub fn title(&self, lang: &str) -> &str {
        self.lang
            .get(lang)
            .and_then(|settings| settings.title.as_deref())
            .unwrap_or(&self.title)
    }

    /// The menus in `lang`: the language's own, then the others of `[menu]`.
    pub fn menus(&self, lang: &str) -> BTreeMap<&str, &[MenuItem]> {
        let mut menus: BTreeMap<&str, &[MenuItem]> = self
            .menus
            .iter()
            .map(|(name, items)| (name.as_str(), items.as_slice()))
            .collect();
        if let Some(settings) = self.lang.get(lang) {
            for (name, items) in &settings.menu {
                menus.insert(name, items);
            }
        }
        menus
    }
}

/// An entry of a menu.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MenuItem {
    /// The text of the link.
    pub title: String,
    /// A site path starting with `/`, or an absolute URL.
    pub url: String,
    /// Its place: lower ones come first ([`crate::menus`]).
    #[serde(default)]
    pub weight: i64,
    /// The items below it.
    #[serde(default)]
    pub children: Vec<MenuItem>,
}

impl MenuItem {
    /// The first URL of the item and those below it that cannot be one.
    fn wrong_url(&self) -> Option<&str> {
        let absolute = Url::parse(&self.url).is_ok_and(|url| url.has_host());
        if !self.url.starts_with('/') && !absolute {
            return Some(&self.url);
        }
        self.children.iter().find_map(Self::wrong_url)
    }
}

/// Settings of a taxonomy.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Taxonomy {
    /// Whether each term gets a feed.
    #[serde(default)]
    pub feed: bool,
    /// Pages per term page; no pagination if missing.
    pub paginate: Option<usize>,
    /// The name shown for it; its name (`tags`) if missing.
    pub title: Option<TaxonomyTitle>,
}

/// A taxonomy's `title`: one for every language, or one per language.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum TaxonomyTitle {
    All(String),
    ByLang(BTreeMap<String, String>),
}

impl Taxonomy {
    /// The title of taxonomy `name` in `lang`: its `title` for that
    /// language, else `name`.
    pub fn title<'a>(&'a self, name: &'a str, lang: &str) -> &'a str {
        match &self.title {
            Some(TaxonomyTitle::All(title)) => title,
            Some(TaxonomyTitle::ByLang(titles)) => titles.get(lang).map_or(name, String::as_str),
            None => name,
        }
    }
}

/// Build switches, `[build]`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Build {
    /// Minify HTML, CSS and JavaScript.
    pub minify: bool,
    /// Publish a PDF of every page.
    pub pdf: bool,
    /// Build the search index.
    pub search: bool,
    /// Generate social media preview images.
    pub og_images: bool,
    /// Include drafts (`draft: true`).
    pub drafts: bool,
    /// Include pages dated in the future.
    pub future: bool,
    /// Write `sitemap.xml`.
    pub sitemap: bool,
    /// Write `robots.txt`, unless `static/` has one.
    pub robots: bool,
    /// Write a built-in `404.html`, unless `content/404.typ` or
    /// `static/404.html` exists.
    pub not_found: bool,
    /// How equations are shown.
    pub math: Math,
    /// Which pages are related to a page.
    pub related: Related,
    /// How fast people read, for `reading_time`.
    pub reading_speed: ReadingSpeed,
}

/// Related pages: `[build] related`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Related {
    /// The taxonomies whose terms count; all but `series` if missing.
    pub by: Option<Vec<String>>,
    /// How many pages at most; 0 for none.
    pub limit: usize,
}

impl Default for Related {
    fn default() -> Self {
        Self { by: None, limit: 3 }
    }
}

/// Words per minute, `[build] reading_speed`: one number for every
/// language, or one per language.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum ReadingSpeed {
    All(u32),
    ByLang(BTreeMap<String, u32>),
}

impl Default for ReadingSpeed {
    fn default() -> Self {
        Self::All(Self::DEFAULT)
    }
}

impl ReadingSpeed {
    const DEFAULT: u32 = 200;

    /// Words per minute in `lang`.
    pub fn of(&self, lang: &str) -> u32 {
        match self {
            Self::All(speed) => *speed,
            Self::ByLang(speeds) => speeds.get(lang).copied().unwrap_or(Self::DEFAULT),
        }
    }

    /// The minutes `words` take to read in `lang`, rounded up.
    pub fn minutes(&self, words: usize, lang: &str) -> usize {
        words.div_ceil(self.of(lang) as usize)
    }
}

/// How equations are shown: `[build] math`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Math {
    /// MathML, with SVG for what MathML cannot show.
    #[default]
    Mathml,
    /// Always SVG.
    Svg,
}

impl Default for Build {
    fn default() -> Self {
        Self {
            minify: true,
            pdf: false,
            search: true,
            og_images: false,
            drafts: false,
            future: false,
            sitemap: true,
            robots: true,
            not_found: true,
            math: Math::default(),
            related: Related::default(),
            reading_speed: ReadingSpeed::default(),
        }
    }
}

/// Image variants, `[images]`: smaller copies and AVIF versions of JPEG
/// and PNG images in pages.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Images {
    /// Widths of the smaller copies, in pixels.
    pub widths: Vec<u32>,
    /// Also make AVIF versions.
    pub avif: bool,
    /// AVIF quality, 1–100.
    pub quality: u8,
}

impl Default for Images {
    fn default() -> Self {
        let defaults = typeset_assets::ImageOptions::default();
        Self {
            widths: defaults.widths,
            avif: defaults.avif,
            quality: defaults.quality,
        }
    }
}

/// Feeds, `[feeds]`: what collections with `feed = true` and the terms of
/// taxonomies with `feed = true` get.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Feeds {
    /// The formats, each its own file.
    pub formats: Vec<FeedFormat>,
    /// The newest pages a feed shows.
    pub limit: usize,
}

impl Default for Feeds {
    fn default() -> Self {
        Self {
            formats: vec![FeedFormat::Atom, FeedFormat::Rss, FeedFormat::Json],
            limit: 20,
        }
    }
}

/// Search engines and link previews, `[seo]`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Seo {
    /// The preview image of pages without their own `image`: a site path
    /// (`/images/card.png`) or an absolute http(s) URL.
    pub image: Option<String>,
    /// The site's X (Twitter) account, `@name`.
    pub twitter: Option<String>,
}

/// TypeScript in the assets, `[scripts]`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scripts {
    /// Minify scripts; unset, `build.minify` decides.
    pub minify: Option<bool>,
    /// Values for scripts, `import.meta.env.<NAME>`: strings, numbers and
    /// booleans.
    #[serde(default)]
    pub env: BTreeMap<String, serde_json::Value>,
    /// When TypeScript's type errors stop the build.
    #[serde(default)]
    pub typecheck: Typecheck,
    /// `integrity` attributes on the scripts (Subresource Integrity).
    #[serde(default)]
    pub integrity: bool,
    /// Warn about pages whose scripts are larger than this, gzipped, in KB;
    /// unset, there is no limit.
    pub budget_kb: Option<u32>,
}

/// `[scripts] typecheck`: when TypeScript's type errors stop the build.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Typecheck {
    /// `typeset check` and `typeset build` stop; `typeset dev` warns and still serves
    /// the scripts.
    #[default]
    Auto,
    /// Every command stops, `typeset dev` too.
    Always,
    /// Types are not checked.
    Off,
}

/// Build hooks, `[hooks]`: programs the site runs before and after a
/// build, each as a separate process (KR-11, [`crate::hooks`]).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Hooks {
    /// Run before the site is read.
    pub pre_build: Vec<HookCommand>,
    /// Run after a build without errors, before the output is checked.
    pub post_build: Vec<HookCommand>,
    /// Seconds each hook may run.
    pub timeout: u64,
    /// What runs TypeScript and JavaScript hooks (KR-14).
    pub runtime: Runtime,
}

impl Default for Hooks {
    fn default() -> Self {
        Self {
            pre_build: Vec::new(),
            post_build: Vec::new(),
            timeout: 60,
            runtime: Runtime::Auto,
        }
    }
}

/// The JavaScript runtime of the hooks, `[hooks] runtime`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Runtime {
    /// The first of Node.js, Bun and Deno found in `PATH`.
    #[default]
    Auto,
    Node,
    Bun,
    Deno,
}

impl Runtime {
    /// The program, for a runtime that is not `Auto`.
    pub fn program(self) -> &'static str {
        match self {
            Self::Auto | Self::Node => "node",
            Self::Bun => "bun",
            Self::Deno => "deno",
        }
    }
}

/// A hook: a program (`"scripts/a.sh"`), or a program with its arguments
/// (`["scripts/a.sh", "--json"]`). No shell reads it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum HookCommand {
    Program(String),
    WithArgs(Vec<String>),
}

impl HookCommand {
    /// The program and its arguments; the program is empty only in a
    /// configuration that failed validation.
    pub fn parts(&self) -> (&str, &[String]) {
        match self {
            Self::Program(program) => (program, &[]),
            Self::WithArgs(parts) => match parts.split_first() {
                Some((program, args)) => (program, args),
                None => ("", &[]),
            },
        }
    }
}

impl fmt::Display for HookCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (program, args) = self.parts();
        f.write_str(program)?;
        for arg in args {
            write!(f, " {arg}")?;
        }
        Ok(())
    }
}

/// Names `import.meta.env` always has; `[scripts.env]` cannot set them.
pub const SCRIPT_ENV_NAMES: &[&str] = &["TYPESET_ENV", "DEV", "BASE_URL"];

/// A feed format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FeedFormat {
    /// Atom 1.0, `atom.xml`.
    Atom,
    /// RSS 2.0, `rss.xml`.
    Rss,
    /// JSON Feed 1.1, `feed.json`.
    Json,
}

/// `site.toml` as written, before validation.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    schema_version: Option<u32>,
    title: String,
    author: Option<String>,
    base_url: String,
    #[serde(default = "default_lang")]
    default_lang: String,
    #[serde(default)]
    languages: Vec<String>,
    /// A name, or a table with `name` and `options`.
    theme: Option<Value>,
    #[serde(default)]
    menu: BTreeMap<String, Vec<MenuItem>>,
    #[serde(default)]
    lang: BTreeMap<String, LangSettings>,
    taxonomies: Option<BTreeMap<String, Taxonomy>>,
    #[serde(default)]
    build: Build,
    #[serde(default)]
    images: Images,
    #[serde(default)]
    feeds: Feeds,
    #[serde(default)]
    seo: Seo,
    #[serde(default)]
    scripts: Scripts,
    #[serde(default)]
    hooks: Hooks,
    #[serde(default)]
    extra: Table,
    // Checked separately; present here so that it is not an unknown key.
    #[serde(default, rename = "env")]
    _env: Table,
}

fn default_lang() -> String {
    "en".into()
}

/// A command-line option that sets a configuration key.
#[derive(Debug, Clone, PartialEq)]
pub struct Override {
    /// The option, for error messages, e.g. `--base-url`.
    pub option: String,
    /// The key, with `.` between table levels, e.g. `build.drafts`.
    pub key: String,
    pub value: Value,
}

impl Override {
    /// An option that sets `key` (dotted, like `build.drafts`) to `value`.
    pub fn new(option: impl Into<String>, key: impl Into<String>, value: impl Into<Value>) -> Self {
        Self {
            option: option.into(),
            key: key.into(),
            value: value.into(),
        }
    }
}

/// What, besides `site.toml`, decides the configuration.
#[derive(Debug, Clone, Default)]
pub struct LoadOptions {
    /// The profile chosen on the command line, if any. Otherwise
    /// `TYPESET_ENV` decides, then `default_profile`.
    pub profile: Option<String>,
    /// The profile of the command when nothing else chooses one, e.g.
    /// `production` for `typeset build`. It need not exist in `site.toml`.
    pub default_profile: String,
    /// The process environment (`std::env::vars()`); only `TYPESET_*`
    /// variables are used.
    pub vars: Vec<(String, String)>,
    /// Command-line options, in order.
    pub overrides: Vec<Override>,
}

/// Why the configuration could not be loaded.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("cannot read `{}`: {source}", path.display())]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{origin}{}: {message}", location.map(|(l, c)| format!(":{l}:{c}")).unwrap_or_default())]
    Invalid {
        /// Where the bad setting comes from: `site.toml`, `[env.production]
        /// in site.toml`, `environment variable TYPESET_X` or `option --x`.
        origin: String,
        /// Line and column (1-based) in `site.toml`, if known.
        location: Option<(usize, usize)>,
        message: String,
    },
}

impl ConfigError {
    fn invalid(origin: impl fmt::Display, message: impl Into<String>) -> Self {
        Self::Invalid {
            origin: origin.to_string(),
            location: None,
            message: message.into(),
        }
    }
}

impl Config {
    /// Loads `site.toml` from the site's root folder.
    pub fn load(root: &Path, options: &LoadOptions) -> Result<Self, ConfigError> {
        let path = root.join(CONFIG_FILE);
        let text =
            std::fs::read_to_string(&path).map_err(|source| ConfigError::Read { path, source })?;
        Self::parse(&text, options)
    }

    /// Parses the text of `site.toml`.
    pub fn parse(text: &str, options: &LoadOptions) -> Result<Self, ConfigError> {
        // The file on its own, with positions for errors.
        let base: Table = toml::from_str(text).map_err(|err| syntax_error(text, &err))?;
        let raw: Raw = toml::from_str(text).map_err(|err| syntax_error(text, &err))?;
        validate(raw, String::new())
            .map_err(|message| ConfigError::invalid(CONFIG_FILE, message))?;

        let mut profiles = match base.get("env") {
            None => Table::new(),
            Some(Value::Table(table)) => table.clone(),
            Some(_) => {
                return Err(ConfigError::invalid(
                    CONFIG_FILE,
                    "`env` must be a table of profiles, like `[env.production]`",
                ));
            }
        };
        let mut layered = base;
        layered.remove("env");

        // Every profile is checked, not only the selected one, so a mistake
        // shows up before the day the profile is used.
        for (name, profile) in &profiles {
            let origin = format!("[env.{name}] in {CONFIG_FILE}");
            let Value::Table(profile) = profile else {
                return Err(ConfigError::invalid(origin, "a profile must be a table"));
            };
            if profile.contains_key("schema_version") || profile.contains_key("env") {
                return Err(ConfigError::invalid(
                    origin,
                    "a profile cannot set `schema_version` or `env`",
                ));
            }
            check(&merged(&layered, profile), name)
                .map_err(|m| ConfigError::invalid(&origin, m))?;
        }

        let var = |name: &str| {
            options
                .vars
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
        };
        let env_var = var(ENV_VAR).map(|profile| (ENV_VAR, profile));
        let (profile, explicit) = match (&options.profile, env_var) {
            (Some(profile), _) => (profile.clone(), Some("option --env".to_owned())),
            (None, Some((name, profile))) => {
                (profile, Some(format!("environment variable {name}")))
            }
            (None, None) => (options.default_profile.clone(), None),
        };
        match profiles.remove(&profile) {
            Some(Value::Table(table)) => layered = merged(&layered, &table),
            _ => {
                if let Some(origin) = explicit
                    && !BUILT_IN_PROFILES.contains(&profile.as_str())
                {
                    let known: Vec<&String> = profiles.keys().collect();
                    return Err(ConfigError::invalid(
                        origin,
                        format!(
                            "there is no profile `[env.{profile}]` in {CONFIG_FILE} (defined: {known:?})"
                        ),
                    ));
                }
            }
        }

        // Environment variables, then command-line options, one at a time so
        // that an error names its source.
        let mut vars: Vec<(&str, &str, &str)> = options
            .vars
            .iter()
            .filter(|(name, _)| name != ENV_VAR)
            .filter_map(|(name, value)| {
                let rest = name.strip_prefix(VAR_PREFIX)?;
                Some((rest, name.as_str(), value.as_str()))
            })
            .collect();
        vars.sort();
        for (rest, name, value) in vars {
            let origin = format!("environment variable {name}");
            let key = rest.to_lowercase().replace("__", ".");
            let table =
                keyed(&key, parse_var(value)).map_err(|m| ConfigError::invalid(&origin, m))?;
            layered = merged(&layered, &table);
            check(&layered, &profile).map_err(|m| ConfigError::invalid(&origin, m))?;
        }
        for item in &options.overrides {
            let origin = format!("option {}", item.option);
            let table = keyed(&item.key, item.value.clone())
                .map_err(|m| ConfigError::invalid(&origin, m))?;
            layered = merged(&layered, &table);
            check(&layered, &profile).map_err(|m| ConfigError::invalid(&origin, m))?;
        }

        check(&layered, &profile).map_err(|message| ConfigError::invalid(CONFIG_FILE, message))
    }
}

/// Deserializes and validates a merged table.
fn check(table: &Table, profile: &str) -> Result<Config, String> {
    let raw: Raw = table
        .clone()
        .try_into()
        .map_err(|err: toml::de::Error| err.message().to_owned())?;
    validate(raw, profile.to_owned())
}

/// Checks what the types alone don't.
fn validate(raw: Raw, profile: String) -> Result<Config, String> {
    match raw.schema_version {
        None => {
            return Err(format!(
                "`schema_version` is missing; add `schema_version = {SCHEMA_VERSION}` at the top"
            ));
        }
        Some(SCHEMA_VERSION) => {}
        Some(version) if version > SCHEMA_VERSION => {
            return Err(format!(
                "`schema_version = {version}` is for a newer typeset; this one understands {SCHEMA_VERSION}"
            ));
        }
        Some(version) => {
            return Err(format!(
                "`schema_version = {version}` is not supported; this typeset understands {SCHEMA_VERSION}"
            ));
        }
    }

    if raw.title.trim().is_empty() {
        return Err("`title` must not be empty".into());
    }

    let mut base_url = Url::parse(&raw.base_url)
        .map_err(|err| format!("`base_url` is not a valid URL ({err}): `{}`", raw.base_url))?;
    if !matches!(base_url.scheme(), "http" | "https") || base_url.host().is_none() {
        return Err(format!(
            "`base_url` must be an absolute http(s) URL like `https://example.com`, not `{}`",
            raw.base_url
        ));
    }
    if base_url.query().is_some() || base_url.fragment().is_some() {
        return Err("`base_url` must not have a query (`?`) or fragment (`#`)".into());
    }
    if !base_url.path().ends_with('/') {
        let path = format!("{}/", base_url.path());
        base_url.set_path(&path);
    }

    check_lang(&raw.default_lang, "default_lang")?;
    let mut languages = vec![raw.default_lang.clone()];
    for lang in &raw.languages {
        check_lang(lang, "languages")?;
        if !languages.contains(lang) {
            languages.push(lang.clone());
        }
    }
    if !raw.languages.is_empty() && !raw.languages.contains(&raw.default_lang) {
        return Err(format!(
            "`languages` must include `default_lang` (`{}`)",
            raw.default_lang
        ));
    }

    let (theme, theme_options) = theme_setting(raw.theme.as_ref())?;

    for (code, settings) in &raw.lang {
        if !languages.contains(code) {
            return Err(format!(
                "`[lang.{code}]`: `{code}` is not one of `languages` ({})",
                languages.join(", ")
            ));
        }
        if settings
            .title
            .as_deref()
            .is_some_and(|title| title.trim().is_empty())
        {
            return Err(format!(
                "`[lang.{code}]`: `title` must not be empty; leave it out instead"
            ));
        }
    }
    let menus = raw
        .menu
        .iter()
        .map(|(name, items)| (format!("menu `{name}`"), items))
        .chain(raw.lang.iter().flat_map(|(code, settings)| {
            settings
                .menu
                .iter()
                .map(move |(name, items)| (format!("`[lang.{code}]` menu `{name}`"), items))
        }));
    for (origin, items) in menus {
        for item in items {
            if let Some(url) = item.wrong_url() {
                return Err(format!(
                    "{origin}: `{url}` must start with `/` or be an absolute URL"
                ));
            }
        }
    }

    let taxonomies = raw.taxonomies.unwrap_or_else(|| {
        ["tags", "categories"]
            .into_iter()
            .map(|name| (name.to_owned(), Taxonomy::default()))
            .collect()
    });
    for (name, taxonomy) in &taxonomies {
        if !is_name(name) {
            return Err(format!(
                "taxonomy `{name}`: names may only contain letters, digits, `-` and `_`"
            ));
        }
        if taxonomy.paginate == Some(0) {
            return Err(format!("taxonomy `{name}`: `paginate` must be at least 1"));
        }
        let titles: Vec<(Option<&String>, &String)> = match &taxonomy.title {
            Some(TaxonomyTitle::All(title)) => vec![(None, title)],
            Some(TaxonomyTitle::ByLang(titles)) => {
                titles.iter().map(|(l, t)| (Some(l), t)).collect()
            }
            None => Vec::new(),
        };
        for (lang, title) in titles {
            if let Some(lang) = lang
                && !languages.contains(lang)
            {
                return Err(format!(
                    "taxonomy `{name}`: `title` has `{lang}`, which is not in `languages`"
                ));
            }
            if title.trim().is_empty() {
                return Err(format!(
                    "taxonomy `{name}`: `title` must not be empty; leave it out instead"
                ));
            }
        }
    }

    for name in raw.build.related.by.iter().flatten() {
        if !taxonomies.contains_key(name) {
            let known: Vec<&str> = taxonomies.keys().map(String::as_str).collect();
            return Err(format!(
                "build: `related.by` has `{name}`, which is not a taxonomy; taxonomies: {}",
                known.join(", ")
            ));
        }
    }
    let speeds: Vec<(Option<&String>, u32)> = match &raw.build.reading_speed {
        ReadingSpeed::All(speed) => vec![(None, *speed)],
        ReadingSpeed::ByLang(speeds) => speeds.iter().map(|(l, s)| (Some(l), *s)).collect(),
    };
    for (lang, speed) in speeds {
        if let Some(lang) = lang
            && !languages.contains(lang)
        {
            return Err(format!(
                "build: `reading_speed` has `{lang}`, which is not in `languages`"
            ));
        }
        if speed == 0 {
            return Err("build: `reading_speed` must be at least 1 word per minute".into());
        }
    }

    let mut images = raw.images;
    if let Some(width) = images.widths.iter().find(|w| !(16..=8192).contains(*w)) {
        return Err(format!(
            "images: widths must be between 16 and 8192 pixels, not {width}"
        ));
    }
    if !(1..=100).contains(&images.quality) {
        return Err(format!(
            "images: `quality` must be between 1 and 100, not {}",
            images.quality
        ));
    }
    images.widths.sort_unstable();
    images.widths.dedup();

    let mut feeds = raw.feeds;
    if feeds.formats.is_empty() {
        return Err(
            "feeds: `formats` must name at least one of \"atom\", \"rss\", \"json\"; \
             to have no feeds, leave out `feed = true`"
                .into(),
        );
    }
    if feeds.limit == 0 {
        return Err("feeds: `limit` must be at least 1".into());
    }
    feeds.formats.sort_unstable();
    feeds.formats.dedup();

    if raw
        .author
        .as_deref()
        .is_some_and(|author| author.trim().is_empty())
    {
        return Err("`author` must not be empty; leave it out instead".into());
    }

    let mut seo = raw.seo;
    if let Some(image) = &seo.image {
        let site_path = image.starts_with('/') && !image.starts_with("//");
        let absolute = Url::parse(image)
            .is_ok_and(|url| matches!(url.scheme(), "http" | "https") && url.has_host());
        if !site_path && !absolute {
            return Err(format!(
                "seo: `image` must be a site path starting with `/` or an absolute http(s) \
                 URL, not `{image}`"
            ));
        }
    }
    if let Some(twitter) = &seo.twitter {
        let name = twitter.strip_prefix('@').unwrap_or(twitter);
        let valid = (1..=15).contains(&name.len())
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !valid {
            return Err(format!(
                "seo: `twitter` must be an account name like \"@name\" (up to 15 letters, \
                 digits or `_`), not `{twitter}`"
            ));
        }
        seo.twitter = Some(format!("@{name}"));
    }

    for (name, value) in &raw.scripts.env {
        let identifier = name
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !identifier {
            return Err(format!(
                "scripts.env: `{name}` must be a name like `API_URL` (letters, digits and `_`)"
            ));
        }
        if SCRIPT_ENV_NAMES.contains(&name.as_str()) {
            return Err(format!(
                "scripts.env: `{name}` is set by typeset (import.meta.env.{name}); choose another name"
            ));
        }
        if !matches!(
            value,
            serde_json::Value::String(_)
                | serde_json::Value::Number(_)
                | serde_json::Value::Bool(_)
        ) {
            return Err(format!(
                "scripts.env: `{name}` must be a string, a number or true/false"
            ));
        }
    }

    for command in raw.hooks.pre_build.iter().chain(&raw.hooks.post_build) {
        if command.parts().0.trim().is_empty() {
            return Err(
                "hooks: a hook must name a program, like \"scripts/a.sh\" or \
                 [\"scripts/a.sh\", \"--json\"]"
                    .into(),
            );
        }
    }
    if raw.hooks.timeout == 0 {
        return Err("hooks: `timeout` must be at least 1 (seconds)".into());
    }

    let extra = match serde_json::to_value(&raw.extra) {
        Ok(serde_json::Value::Object(map)) => map,
        _ => return Err("`extra` cannot be converted to JSON".into()),
    };

    Ok(Config {
        profile,
        title: raw.title,
        author: raw.author,
        base_url,
        default_lang: raw.default_lang,
        languages,
        theme,
        theme_options,
        menus: raw.menu,
        lang: raw.lang,
        taxonomies,
        build: raw.build,
        images,
        feeds,
        seo,
        scripts: raw.scripts,
        hooks: raw.hooks,
        extra,
    })
}

/// A BCP 47 language tag in its common form: `tr`, `en-US`, `zh-Hant`.
pub(crate) fn check_lang(lang: &str, key: &str) -> Result<(), String> {
    let mut parts = lang.split('-');
    let primary = parts.next().unwrap_or_default();
    let valid = (2..=3).contains(&primary.len())
        && primary.chars().all(|c| c.is_ascii_lowercase())
        && parts.all(|part| {
            (1..=8).contains(&part.len()) && part.chars().all(|c| c.is_ascii_alphanumeric())
        });
    if valid {
        Ok(())
    } else {
        Err(format!(
            "`{key}`: `{lang}` is not a language code like `tr`, `en` or `en-US`"
        ))
    }
}

/// `theme = "<name>"`, or `[theme]` with `name` and `[theme.options]`.
fn theme_setting(value: Option<&Value>) -> Result<(Option<String>, Table), String> {
    let (name, options) = match value {
        None => return Ok((None, Table::new())),
        Some(Value::String(name)) => (name.clone(), Table::new()),
        Some(Value::Table(table)) => {
            if let Some(key) = table
                .keys()
                .find(|key| !matches!(key.as_str(), "name" | "options"))
            {
                return Err(format!(
                    "`theme.{key}` is not a setting; `[theme]` has `name` and `[theme.options]`"
                ));
            }
            let name = match table.get("name") {
                Some(Value::String(name)) => name.clone(),
                Some(_) => return Err("`theme.name` must be text".into()),
                None => {
                    return Err("`[theme]` needs `name`, the theme's folder in `themes/`".into());
                }
            };
            let options = match table.get("options") {
                None => Table::new(),
                Some(Value::Table(options)) => options.clone(),
                Some(_) => return Err("`theme.options` must be a table".into()),
            };
            (name, options)
        }
        Some(_) => {
            return Err(
                "`theme` must be a theme's name, or a table with `name` and `options`".into(),
            );
        }
    };
    if !is_name(&name) {
        return Err(format!(
            "`theme` must be a folder name in `themes/` (letters, digits, `-`, `_`), not `{name}`"
        ));
    }
    Ok((Some(name), options))
}

/// A safe name for folders and URLs.
pub fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// `over` merged into `base`: tables merge key by key, other values replace.
fn merged(base: &Table, over: &Table) -> Table {
    let mut out = base.clone();
    for (key, value) in over {
        let value = match (out.get(key), value) {
            (Some(Value::Table(old)), Value::Table(new)) => Value::Table(merged(old, new)),
            _ => value.clone(),
        };
        out.insert(key.clone(), value);
    }
    out
}

/// A table that sets the dotted `key` to `value`.
fn keyed(key: &str, value: Value) -> Result<Table, String> {
    let parts: Vec<&str> = key.split('.').collect();
    if parts.iter().any(|part| part.is_empty()) {
        return Err(format!("`{key}` is not a valid key"));
    }
    if matches!(parts[0], "schema_version" | "env") {
        return Err(format!("`{}` can only be set in {CONFIG_FILE}", parts[0]));
    }
    let mut value = value;
    for part in parts.iter().rev() {
        let mut table = Table::new();
        table.insert((*part).to_owned(), value);
        value = Value::Table(table);
    }
    match value {
        Value::Table(table) => Ok(table),
        _ => unreachable!("built from at least one part"),
    }
}

/// An environment variable's value: a TOML value if it is one (`true`, `3`,
/// `["a"]`), otherwise the text itself.
fn parse_var(text: &str) -> Value {
    toml::from_str::<Table>(&format!("v = {text}"))
        .ok()
        .and_then(|mut table| table.remove("v"))
        .unwrap_or_else(|| Value::String(text.to_owned()))
}

fn syntax_error(text: &str, err: &toml::de::Error) -> ConfigError {
    let location = err.span().map(|span| {
        let before = &text[..span.start.min(text.len())];
        let line = before.matches('\n').count() + 1;
        let column = before
            .rsplit('\n')
            .next()
            .unwrap_or_default()
            .chars()
            .count()
            + 1;
        (line, column)
    });
    ConfigError::Invalid {
        origin: CONFIG_FILE.into(),
        location,
        message: err.message().to_owned(),
    }
}
