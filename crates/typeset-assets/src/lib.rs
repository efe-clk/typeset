//! Asset pipeline: the files of a site's `assets/` folders.
//!
//! - Every file is published under `assets/` with a content hash in its
//!   name (`css/style.css` → `assets/css/style.3f9a1c2b7d.css`), so it can
//!   be cached forever.
//! - Stylesheets are processed: `@import`s of other files in the assets are
//!   bundled in, the CSS gets what the target browsers need (prefixes,
//!   newer syntax lowered) and is minified on request. Relative `url()`s
//!   must point to other assets and are rewritten to their published names,
//!   relative to the stylesheet, so the CSS does not depend on where the
//!   site is published.
//! - TypeScript is compiled (`scripts`, KR-13): `js/main.ts` is checked
//!   and compiled by TypeScript's own `tsc`, bundled with what it imports
//!   and published as `assets/js/main.<hash>.js`, still found by its
//!   logical path (`js/main.ts`). Code several scripts share, `import()`ed
//!   code, workers and WebAssembly are published as parts
//!   (`assets/chunks/`). Only TypeScript, on purpose: a `.js` file is
//!   published as it is.
//! - Files whose name starts with `_` are only for importing
//!   (`_variables.css`); they are not published. Hidden files are ignored.
//! - Several folders can be given (a theme's, then the site's); a file in a
//!   later one replaces the file at the same path in an earlier one. Imports
//!   are resolved by these logical paths, so a site can replace a single
//!   partial of its theme.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

mod components;
mod data;
mod frameworks;
pub mod hooks;
mod images;
pub mod npm;
mod props;
mod scripts;
pub mod typescript;

pub use props::{IslandProps, PropsError};

pub use images::{ImageOptions, ImageSet, Variant, VariantFormat, has_variants, variants};

use lightningcss::bundler::{Bundler, ResolveResult, SourceProvider};
use lightningcss::dependencies::{Dependency, DependencyOptions};
use lightningcss::printer::PrinterOptions;
use lightningcss::stylesheet::{MinifyOptions, ParserOptions, StyleSheet};
use lightningcss::targets::{Browsers, Targets};

/// The folder of assets in a site (and in a theme).
pub const ASSETS_DIR: &str = "assets";

/// The rolldown version scripts are bundled with (pinned in `Cargo.toml`).
pub const ROLLDOWN_VERSION: &str = "1.3.2";

/// How to process assets.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Minify stylesheets and scripts.
    pub minify: bool,
    /// The working folder for TypeScript, relative to the site root
    /// (`.typeset/scripts`); emptied on each run. If the site cannot be written
    /// to, a folder in the user's cache is used instead.
    pub scripts_dir: PathBuf,
    /// Whether TypeScript may be downloaded if it is not installed.
    pub online: bool,
    /// Minify scripts; unset, `minify` decides.
    pub scripts_minify: Option<bool>,
    /// `import.meta.env` of the scripts, by name.
    pub scripts_env: BTreeMap<String, serde_json::Value>,
    /// `theme` of the `typeset` module: the site's theme and its settings
    /// (`null` without one).
    pub scripts_theme: serde_json::Value,
    /// The TypeScript type of `scripts_theme`; `null` if empty.
    pub scripts_theme_types: String,
    /// The site's data files by name, for `typeset/data/<name>` in scripts.
    pub scripts_data: BTreeMap<String, Arc<serde_json::Value>>,
    /// The TypeScript types of the data files that say theirs; of the others,
    /// the types are read from the data.
    pub scripts_data_types: BTreeMap<String, String>,
    /// More TypeScript declarations for the scripts.
    pub scripts_types: String,
    /// Where downloaded npm packages are kept; `~/.cache/typeset/npm` if unset.
    pub npm_cache: Option<PathBuf>,
    /// What TypeScript's type errors are.
    pub type_check: TypeCheck,
    /// Put source maps into the scripts (for `typeset dev`): browsers show the
    /// TypeScript line.
    pub scripts_source_maps: bool,
    /// Compute [`Assets::integrity`] for the scripts (SRI).
    pub scripts_integrity: bool,
    /// Where compiled scripts are kept between runs, relative to the site
    /// root (`.typeset/cache/scripts`); none keeps them only in memory.
    pub scripts_cache: Option<PathBuf>,
    /// The system's JavaScript runtime (Node.js, Bun or Deno): the program,
    /// then the arguments before a module. The compilers of Vue, Svelte and
    /// Solid run in it; empty if there is none.
    pub scripts_runtime: Vec<std::ffi::OsString>,
}

/// What TypeScript's type errors are. Mistakes it cannot compile past
/// (syntax, a missing file) are always errors.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TypeCheck {
    /// Errors: nothing is published.
    #[default]
    Errors,
    /// Warnings: the scripts are still published (for `typeset dev`).
    Warnings,
    /// Types are not checked.
    Off,
}

/// A published asset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Published {
    /// The path in the output folder: `assets/css/style.3f9a1c2b7d.css`.
    pub path: String,
    pub data: Arc<[u8]>,
}

/// The processed assets, by logical path (`css/style.css`).
#[derive(Debug, Clone, Default)]
pub struct Assets {
    pub files: BTreeMap<String, Published>,
    /// Files the published scripts load themselves (shared and lazily
    /// loaded parts, workers, WebAssembly): published, but not found by a
    /// logical path.
    pub parts: Vec<Published>,
    /// For each script (by logical path), the parts it imports before it
    /// runs, to preload (`<link rel="modulepreload">`).
    pub preload: BTreeMap<String, Vec<String>>,
    /// Problems that did not stop anything: type errors in
    /// [`TypeCheck::Warnings`].
    pub warnings: Vec<AssetError>,
    /// With [`Options::scripts_integrity`], the `integrity` attribute
    /// (`sha384-…`) of each published script and part, by its path in the
    /// output (`assets/js/main.3f9a1c2b7d.js`).
    pub integrity: BTreeMap<String, String>,
    /// For [`Assets::check_props`].
    project: Option<Arc<props::Project>>,
}

impl Assets {
    /// Where the asset at a logical path is published, relative to the
    /// output folder.
    pub fn path(&self, logical: &str) -> Option<&str> {
        self.files
            .get(logical.trim_start_matches('/'))
            .map(|file| file.path.as_str())
    }
}

/// A problem with an asset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetError {
    /// The file, relative to the site root (`assets/css/style.css`).
    pub file: String,
    /// Line and column, both from 1, if known.
    pub position: Option<(u32, u32)>,
    pub message: String,
}

impl fmt::Display for AssetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.position {
            Some((line, column)) => write!(f, "{}:{line}:{column}: {}", self.file, self.message),
            None => write!(f, "{}: {}", self.file, self.message),
        }
    }
}

/// One file found in the asset folders.
struct Source {
    /// Relative to the site root, `/`-separated, for messages.
    shown: String,
    data: Vec<u8>,
}

/// Processes the asset folders `dirs` (relative to `root`, earlier ones
/// replaced by later ones). Returns what could be published and every
/// problem found.
pub fn process(root: &Path, dirs: &[PathBuf], options: &Options) -> (Assets, Vec<AssetError>) {
    let mut errors = Vec::new();
    let mut sources: BTreeMap<String, Source> = BTreeMap::new();
    for dir in dirs {
        if root.join(dir).is_dir() {
            collect(root, dir, &root.join(dir), "", &mut sources, &mut errors);
        }
    }

    let mut assets = Assets::default();
    // Everything but stylesheets first: stylesheets refer to them.
    for (logical, source) in &sources {
        if !is_css(logical) && !is_script(logical) && is_published(logical) {
            let data: Arc<[u8]> = source.data.clone().into();
            assets.files.insert(
                logical.clone(),
                Published {
                    path: fingerprinted(logical, &data),
                    data,
                },
            );
        }
    }

    let css: HashMap<PathBuf, (String, &str)> = sources
        .iter()
        .filter(|(logical, _)| is_css(logical))
        .filter_map(
            |(logical, source)| match std::str::from_utf8(&source.data) {
                Ok(text) => Some((
                    PathBuf::from(logical),
                    (source.shown.clone(), text.trim_start_matches('\u{feff}')),
                )),
                Err(_) => {
                    errors.push(AssetError {
                        file: source.shown.clone(),
                        position: None,
                        message: "a stylesheet must be UTF-8 text".into(),
                    });
                    None
                }
            },
        )
        .collect();
    let provider = Provider { files: &css };
    for logical in sources.keys().filter(|l| is_css(l) && is_published(l)) {
        if !css.contains_key(Path::new(logical)) {
            continue;
        }
        let shown = &sources[logical].shown;
        let result = guarded(&format!("while processing `{shown}`"), || {
            stylesheet(logical, &provider, &assets, options)
        })
        .unwrap_or_else(|crash| Err(vec![crashed(shown, crash)]));
        match result {
            Ok(text) => {
                let data: Arc<[u8]> = text.into_bytes().into();
                assets.files.insert(
                    logical.clone(),
                    Published {
                        path: fingerprinted(logical, &data),
                        data,
                    },
                );
            }
            Err(mut problems) => errors.append(&mut problems),
        }
    }

    let typescript: Vec<scripts::Script<'_>> = sources
        .iter()
        .filter(|(logical, _)| is_script(logical) || scripts::is_script_data(logical))
        .map(|(logical, source)| scripts::Script {
            logical,
            shown: &source.shown,
            data: &source.data,
        })
        .collect();
    // Nothing to do (and nothing to download) without an entry.
    let entries = typescript
        .iter()
        .any(|script| scripts::is_entry(script.logical));
    // npm packages first: `node_modules/` as `package-lock.json` says.
    let packages = if entries {
        guarded("while installing npm packages", || {
            npm::Npm {
                root: root.to_owned(),
                online: options.online,
                cache: options.npm_cache.clone(),
            }
            .prepare()
        })
        .unwrap_or_else(|crash| Err(format!("{crash}; {}", typeset_html::guard::REPORT)))
    } else {
        Ok(None)
    };
    if let Err(message) = &packages {
        errors.push(AssetError {
            file: npm::LOCKFILE.into(),
            position: None,
            message: message.clone(),
        });
    }
    if entries && packages.is_ok() {
        let settings = scripts::Settings {
            root,
            dirs,
            // Absolute: `tsc` and the bundler run inside it.
            work: scripts::work_dir(
                root,
                std::path::absolute(root.join(&options.scripts_dir))
                    .unwrap_or_else(|_| root.join(&options.scripts_dir)),
            ),
            minify: options.scripts_minify.unwrap_or(options.minify),
            env: &options.scripts_env,
            theme: &options.scripts_theme,
            theme_types: if options.scripts_theme_types.is_empty() {
                "null"
            } else {
                &options.scripts_theme_types
            },
            data: &options.scripts_data,
            data_types: &options.scripts_data_types,
            types: &options.scripts_types,
            type_check: options.type_check,
            source_maps: options.scripts_source_maps,
            cache: options
                .scripts_cache
                .as_ref()
                .map(|dir| std::path::absolute(root.join(dir)).unwrap_or_else(|_| root.join(dir))),
            runtime: &options.scripts_runtime,
            online: options.online,
            files: assets
                .files
                .iter()
                .map(|(logical, file)| (logical.clone(), file.path.clone()))
                .collect(),
        };
        let (compiled, mut problems) = guarded("while compiling the scripts", || {
            scripts::compile(&settings, &typescript, || typescript::tsc(options.online))
        })
        .unwrap_or_else(|crash| {
            let first = typescript
                .iter()
                .find(|script| scripts::is_entry(script.logical));
            let shown = first.map_or("assets", |script| script.shown);
            (scripts::Compiled::default(), vec![crashed(shown, crash)])
        });
        errors.append(&mut problems);
        assets.warnings = compiled.warnings;
        assets.project = compiled.project;
        let published = |path: &str| format!("{ASSETS_DIR}/{path}");
        for entry in compiled.entries {
            if !entry.imports.is_empty() {
                assets.preload.insert(
                    entry.logical.clone(),
                    entry.imports.iter().map(|path| published(path)).collect(),
                );
            }
            assets.files.insert(
                entry.logical,
                Published {
                    path: published(&entry.path),
                    data: entry.code.into(),
                },
            );
        }
        for (path, data) in compiled.parts {
            assets.parts.push(Published {
                path: published(&path),
                data: data.into(),
            });
        }
        if options.scripts_integrity {
            let scripts = assets
                .files
                .iter()
                .filter(|(logical, _)| scripts::is_entry(logical))
                .map(|(_, file)| file)
                .chain(
                    assets
                        .parts
                        .iter()
                        .filter(|part| part.path.ends_with(".js")),
                );
            assets.integrity = scripts
                .map(|file| (file.path.clone(), integrity(&file.data)))
                .collect();
        }
    }
    (assets, errors)
}

/// Runs `f`, turning a crash into a [`typeset_html::guard::Crash`].
fn guarded<T>(what: &str, f: impl FnOnce() -> T) -> Result<T, typeset_html::guard::Crash> {
    typeset_html::guard::catch(what, f)
}

/// The error of the file `shown` after a crash.
fn crashed(shown: &str, crash: typeset_html::guard::Crash) -> AssetError {
    AssetError {
        file: shown.to_owned(),
        position: None,
        message: format!("{crash}; {}", typeset_html::guard::REPORT),
    }
}

/// The value of an `integrity` attribute for `data`: its SHA-384, as
/// browsers check it (Subresource Integrity).
pub fn integrity(data: &[u8]) -> String {
    use base64::Engine;
    use sha2::{Digest, Sha384};
    format!(
        "sha384-{}",
        base64::engine::general_purpose::STANDARD.encode(Sha384::digest(data))
    )
}

/// The browsers the CSS is made for: those of the last two years (V-3).
fn targets() -> Targets {
    let version = |major: u32, minor: u32| Some((major << 16) | (minor << 8));
    Targets::from(Browsers {
        chrome: version(120, 0),
        edge: version(120, 0),
        firefox: version(121, 0),
        safari: version(17, 2),
        ios_saf: version(17, 2),
        samsung: version(25, 0),
        android: version(120, 0),
        opera: version(106, 0),
        ie: None,
    })
}

/// Bundles, transforms and prints one stylesheet.
fn stylesheet(
    logical: &str,
    provider: &Provider<'_>,
    assets: &Assets,
    options: &Options,
) -> Result<String, Vec<AssetError>> {
    let shown = |file: &str| {
        provider
            .files
            .get(Path::new(file))
            .map_or_else(|| file.to_owned(), |(shown, _)| shown.clone())
    };
    let bundle =
        || Bundler::new(provider, None, ParserOptions::default()).bundle(Path::new(logical));
    // The bundler reads imports in parallel and stops at the first error
    // it meets, which changes from run to run. After an error, one thread
    // finds the first in the order of the sources: always the same.
    let mut sheet = bundle()
        .or_else(|_| {
            rayon::ThreadPoolBuilder::new()
                .num_threads(1)
                .build()
                .map_or_else(|_| bundle(), |pool| pool.install(bundle))
        })
        .map_err(|err| {
            let (file, position) = match &err.loc {
                Some(loc) if !loc.filename.is_empty() => {
                    (shown(&loc.filename), Some((loc.line + 1, loc.column)))
                }
                Some(loc) => (shown(logical), Some((loc.line + 1, loc.column))),
                None => (shown(logical), None),
            };
            vec![AssetError {
                file,
                position,
                message: err.kind.to_string(),
            }]
        })?;
    let fail = |message: String| {
        vec![AssetError {
            file: shown(logical),
            position: None,
            message,
        }]
    };
    sheet
        .minify(MinifyOptions {
            targets: targets(),
            ..MinifyOptions::default()
        })
        .map_err(|err| fail(err.kind.to_string()))?;
    let printed = sheet
        .to_css(PrinterOptions {
            minify: options.minify,
            targets: targets(),
            analyze_dependencies: Some(DependencyOptions {
                remove_imports: false,
            }),
            ..PrinterOptions::default()
        })
        .map_err(|err| fail(err.kind.to_string()))?;

    let own_dir = parent(&fingerprinted(logical, b""));
    let mut code = printed.code;
    let mut errors = Vec::new();
    for dependency in printed.dependencies.unwrap_or_default() {
        let (placeholder, replacement) = match dependency {
            // Imports left are external ones; keep them as written.
            Dependency::Import(import) => (import.placeholder, import.url),
            Dependency::Url(url) => {
                let replacement = if is_external(&url.url) {
                    url.url
                } else {
                    let from = PathBuf::from(&url.loc.file_path);
                    match resolve(&url.url, &from).and_then(|target| {
                        assets
                            .path(&target)
                            .ok_or_else(|| format!("no such file in the assets: `{target}`"))
                    }) {
                        // Keep `?query` and `#fragment` (SVG sprites).
                        Ok(published) => {
                            let suffix = url.url.find(['?', '#']).map_or("", |at| &url.url[at..]);
                            relative(&own_dir, published) + suffix
                        }
                        Err(message) => {
                            errors.push(AssetError {
                                file: shown(&url.loc.file_path),
                                position: Some((url.loc.start.line, url.loc.start.column)),
                                message: format!("`url({})`: {message}", url.url),
                            });
                            continue;
                        }
                    }
                };
                (url.placeholder, replacement)
            }
        };
        code = code.replace(&placeholder, &escape_string(&replacement));
    }
    if errors.is_empty() {
        Ok(code)
    } else {
        Err(errors)
    }
}

/// The styles of a component, as its framework's compiler wrote them, made
/// ready for browsers like a stylesheet. `logical` is the component's path,
/// none if it is not the site's; `urls` the URL of each asset.
fn component_css(
    css: &str,
    logical: Option<&str>,
    urls: &BTreeMap<String, String>,
    minify: bool,
) -> Result<String, String> {
    let mut sheet = StyleSheet::parse(css, ParserOptions::default())
        .map_err(|err| format!("in its styles: {}", err.kind))?;
    sheet
        .minify(MinifyOptions {
            targets: targets(),
            ..MinifyOptions::default()
        })
        .map_err(|err| format!("in its styles: {}", err.kind))?;
    let printed = sheet
        .to_css(PrinterOptions {
            minify,
            targets: targets(),
            analyze_dependencies: Some(DependencyOptions {
                remove_imports: false,
            }),
            ..PrinterOptions::default()
        })
        .map_err(|err| format!("in its styles: {}", err.kind))?;
    let mut code = printed.code;
    for dependency in printed.dependencies.unwrap_or_default() {
        let url = match dependency {
            Dependency::Import(import) => {
                return Err(format!(
                    "in its styles: `@import \"{}\"` is not possible in a component; import it in a \
                     stylesheet of the site",
                    import.url
                ));
            }
            Dependency::Url(url) => url,
        };
        let replacement = if is_external(&url.url) {
            url.url
        } else {
            let target = logical
                .ok_or_else(|| "only absolute URLs work in a package's component".to_owned())
                .and_then(|logical| resolve(&url.url, Path::new(logical)))
                .and_then(|target| {
                    urls.get(&target)
                        .ok_or_else(|| format!("no such file in the assets: `{target}`"))
                })
                .map_err(|message| format!("in its styles: `url({})`: {message}", url.url))?;
            let suffix = url.url.find(['?', '#']).map_or("", |at| &url.url[at..]);
            format!("{target}{suffix}")
        };
        code = code.replace(&url.placeholder, &escape_string(&replacement));
    }
    Ok(code)
}

/// Serves the stylesheets to the bundler, by logical path.
struct Provider<'a> {
    files: &'a HashMap<PathBuf, (String, &'a str)>,
}

#[derive(Debug)]
struct ResolveError(String);

impl fmt::Display for ResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ResolveError {}

impl SourceProvider for Provider<'_> {
    type Error = ResolveError;

    fn read<'a>(&'a self, file: &Path) -> Result<&'a str, Self::Error> {
        self.files
            .get(file)
            .map(|(_, text)| *text)
            .ok_or_else(|| ResolveError(format!("no such stylesheet: `{}`", file.display())))
    }

    fn resolve(&self, specifier: &str, from: &Path) -> Result<ResolveResult, Self::Error> {
        if is_external(specifier) {
            return Ok(ResolveResult::External(specifier.to_owned()));
        }
        let target = resolve(specifier, from).map_err(ResolveError)?;
        if !self.files.contains_key(Path::new(&target)) {
            return Err(ResolveError(format!(
                "`@import \"{specifier}\"`: no such stylesheet in the assets: `{target}`"
            )));
        }
        Ok(ResolveResult::File(PathBuf::from(target)))
    }
}

/// Whether a URL leaves the assets: it has a scheme, is protocol-relative,
/// root-relative or only a fragment.
fn is_external(url: &str) -> bool {
    url.starts_with('/')
        || url.starts_with('#')
        || url
            .split_once(':')
            .is_some_and(|(scheme, _)| !scheme.is_empty() && !scheme.contains('/'))
}

/// The logical path `specifier` refers to from the asset `from`.
fn resolve(specifier: &str, from: &Path) -> Result<String, String> {
    let specifier = specifier.split(['?', '#']).next().unwrap_or_default();
    let mut parts: Vec<String> = from
        .parent()
        .map(|dir| {
            dir.components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    for component in Path::new(specifier).components() {
        match component {
            Component::Normal(name) => parts.push(name.to_string_lossy().into_owned()),
            Component::ParentDir => {
                if parts.pop().is_none() {
                    return Err(format!("`{specifier}` leads out of the assets folder"));
                }
            }
            Component::CurDir => {}
            _ => return Err(format!("`{specifier}` is not a relative path")),
        }
    }
    Ok(parts.join("/"))
}

/// Reads the files under `dir` into `sources`, by logical path.
fn collect(
    root: &Path,
    layer: &Path,
    dir: &Path,
    prefix: &str,
    sources: &mut BTreeMap<String, Source>,
    errors: &mut Vec<AssetError>,
) {
    let shown_dir = layer.to_string_lossy().replace('\\', "/");
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(err) => {
            errors.push(AssetError {
                file: format!("{shown_dir}/{prefix}"),
                position: None,
                message: format!("cannot read the folder: {err}"),
            });
            return;
        }
    };
    let real_layer = fs::canonicalize(root.join(layer)).unwrap_or_else(|_| root.join(layer));
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        let logical = format!("{prefix}{name}");
        let shown = format!("{shown_dir}/{logical}");
        let fail = |message: String| AssetError {
            file: shown.clone(),
            position: None,
            message,
        };
        if !fs::canonicalize(&path).is_ok_and(|real| real.starts_with(&real_layer)) {
            errors.push(fail(format!(
                "a symbolic link that leads outside `{shown_dir}/`"
            )));
            continue;
        }
        if path.is_dir() {
            collect(root, layer, &path, &format!("{logical}/"), sources, errors);
        } else {
            match fs::read(&path) {
                Ok(data) => {
                    sources.insert(logical, Source { shown, data });
                }
                Err(err) => errors.push(fail(format!("cannot read the file: {err}"))),
            }
        }
    }
}

fn is_css(logical: &str) -> bool {
    logical.to_ascii_lowercase().ends_with(".css")
}

/// TypeScript files (`.d.ts` and `.tsx` included) and components are
/// compiled, never published as they are.
fn is_script(logical: &str) -> bool {
    scripts::is_typescript(logical) || components::is_component(logical)
}

/// Files whose name starts with `_` are only imported.
fn is_published(logical: &str) -> bool {
    !logical
        .rsplit('/')
        .next()
        .unwrap_or(logical)
        .starts_with('_')
}

/// `css/style.css` → `assets/css/style.<hash>.css`.
fn fingerprinted(logical: &str, data: &[u8]) -> String {
    let hash = blake3::hash(data).to_hex();
    let hash = &hash[..10];
    let (dir, name) = match logical.rsplit_once('/') {
        Some((dir, name)) => (format!("{dir}/"), name),
        None => (String::new(), logical),
    };
    let name = match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => format!("{stem}.{hash}.{extension}"),
        _ => format!("{name}.{hash}"),
    };
    format!("{ASSETS_DIR}/{dir}{name}")
}

/// The folder of an output path, with a trailing `/` (or empty).
fn parent(path: &str) -> String {
    path.rsplit_once('/')
        .map(|(dir, _)| format!("{dir}/"))
        .unwrap_or_default()
}

/// The URL of `target` relative to the folder `dir` (both output paths).
fn relative(dir: &str, target: &str) -> String {
    let from: Vec<&str> = dir.split('/').filter(|part| !part.is_empty()).collect();
    let to: Vec<&str> = target.split('/').collect();
    let common = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let mut url = "../".repeat(from.len() - common);
    url += &to[common..].join("/");
    url
}

/// Escapes text for a CSS string in double quotes.
fn escape_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '\n' => out.push_str("\\a "),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rolldown_version_matches_the_pinned_crate() {
        let manifest = include_str!("../../../Cargo.toml");
        let pin = format!("rolldown = \"={}\"", ROLLDOWN_VERSION);
        assert!(manifest.contains(&pin), "update ROLLDOWN_VERSION");
    }

    #[test]
    fn fingerprints() {
        let name = fingerprinted("css/style.css", b"x");
        assert!(name.starts_with("assets/css/style."), "{name}");
        assert!(name.ends_with(".css"));
        assert_eq!(name.len(), "assets/css/style..css".len() + 10);
        assert!(fingerprinted("LICENSE", b"x").starts_with("assets/LICENSE."));
        assert!(fingerprinted(".x", b"x").starts_with("assets/.x."));
    }

    #[test]
    fn relative_urls() {
        assert_eq!(
            relative("assets/css/", "assets/fonts/a.woff2"),
            "../fonts/a.woff2"
        );
        assert_eq!(relative("assets/css/", "assets/css/a.png"), "a.png");
        assert_eq!(relative("assets/", "assets/img/a.png"), "img/a.png");
    }

    #[test]
    fn resolves_logical_paths() {
        let from = Path::new("css/main.css");
        assert_eq!(resolve("_vars.css", from).unwrap(), "css/_vars.css");
        assert_eq!(resolve("../img/a.png?v=2#x", from).unwrap(), "img/a.png");
        assert_eq!(resolve("./b/c.css", from).unwrap(), "css/b/c.css");
        assert!(resolve("../../x.css", from).is_err());
    }

    #[test]
    fn external_urls() {
        for url in [
            "https://x.org/a.css",
            "data:image/png;base64,xx",
            "/static.png",
            "#id",
            "//cdn.x/a",
        ] {
            assert!(is_external(url), "{url}");
        }
        for url in ["a.png", "../a.png", "img/a:b.png"] {
            assert!(!is_external(url), "{url}");
        }
    }
}
