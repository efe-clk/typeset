//! TypeScript in the assets (KR-13): TypeScript's own `tsc` checks and
//! compiles, `rolldown` bundles and minifies.
//!
//! Every `.ts` file of the asset folders (after a site's files replaced its
//! theme's) is written to `<work>/src/` at its logical path, with a
//! `tsconfig.json` beside it, and so are the files scripts may import
//! (`.json`, `.wasm`). `tsc` writes JavaScript to `<work>/out/`; the entries
//! (`.ts` files whose name does not start with `_` and that are not `.d.ts`)
//! are then bundled together in one run:
//!
//! - each entry becomes one file, with everything it imports;
//! - code that several entries import goes into a shared part, and an
//!   `import()` into a part loaded only when it runs (`chunks/`);
//! - `new URL("./worker.ts", import.meta.url)` (for `new Worker(…)`) makes
//!   that file a script of its own and becomes its URL; `new URL` of any
//!   other file (`./lib.wasm`) publishes that file and becomes its URL;
//! - `import data from "./data.json"` puts the data into the script.
//!
//! File names carry a hash of their content, as all assets do, so they can
//! be cached forever. Only TypeScript is compiled, on purpose: a `.js` file
//! in the assets is published as it is, like any other file.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use rolldown::plugin::{
    HookLoadArgs, HookLoadOutput, HookLoadReturn, HookResolveIdArgs, HookResolveIdOutput,
    HookResolveIdReturn, HookTransformArgs, HookTransformOutput, HookTransformOutputMap,
    HookTransformReturn, HookUsage, Plugin, PluginContext, Pluginable, SharedLoadPluginContext,
    SharedTransformPluginContext,
};
use rolldown::{
    Bundler, BundlerOptions, ChunkFilenamesOutputOption, ExperimentalOptions, HashCharacters,
    OutputFormat, Platform, RawMinifyOptions, SourceMapPathTransform, SourceMapType,
};
use rolldown_common::{AssetFilenamesOutputOption, EmittedChunk, ModuleType, Output, TsConfig};

use crate::components::{self, Components, Problems};
use crate::data::{self, Data};
use crate::frameworks::{self, Framework};
use crate::{AssetError, TypeCheck, props};

/// One file for the scripts: TypeScript, or a file they import.
pub(crate) struct Script<'a> {
    /// The logical path: `js/main.ts`.
    pub logical: &'a str,
    /// Relative to the site root, for messages: `assets/js/main.ts`.
    pub shown: &'a str,
    pub data: &'a [u8],
}

/// What the scripts became. Paths are relative to the assets' output
/// folder: `js/main.3f9a1c2b7d.js`.
#[derive(Debug, Default, Clone)]
pub(crate) struct Compiled {
    pub entries: Vec<Entry>,
    /// Shared and lazily loaded parts, workers, files found by `new URL`.
    pub parts: Vec<(String, Vec<u8>)>,
    /// Type errors, in [`TypeCheck::Warnings`].
    pub warnings: Vec<AssetError>,
    /// What checking the props of islands needs; not for failed scripts.
    pub project: Option<Arc<props::Project>>,
}

/// One entry, published as its own script.
#[derive(Debug, Clone)]
pub(crate) struct Entry {
    /// `js/main.ts`.
    pub logical: String,
    pub path: String,
    pub code: Vec<u8>,
    /// The parts it imports before it runs, directly or not, to preload.
    pub imports: Vec<String>,
}

/// What the site sets for its scripts.
pub(crate) struct Settings<'a> {
    /// The site root (absolute or relative to the working directory).
    pub root: &'a Path,
    /// The asset folders, relative to `root`, theme's first.
    pub dirs: &'a [PathBuf],
    /// The working folder (`<root>/.typeset/scripts`); emptied on each run.
    pub work: PathBuf,
    pub minify: bool,
    /// `import.meta.env`, by name.
    pub env: &'a BTreeMap<String, serde_json::Value>,
    /// `theme` of the `typeset` module, and its TypeScript type.
    pub theme: &'a serde_json::Value,
    pub theme_types: &'a str,
    /// The site's data files, for `typeset/data/<name>`.
    pub data: &'a Data,
    /// The types of the data files that say theirs.
    pub data_types: &'a BTreeMap<String, String>,
    /// More declarations.
    pub types: &'a str,
    pub type_check: TypeCheck,
    /// Source maps in the scripts, inline: the browser shows the line of
    /// the `.ts` file (`typeset dev`).
    pub source_maps: bool,
    /// The folder results are kept in between runs (`.typeset/cache/scripts`,
    /// absolute); none keeps them only in memory.
    pub cache: Option<PathBuf>,
    /// The system's JavaScript runtime, for the components that need their
    /// framework's compiler ([`crate::Options::scripts_runtime`]).
    pub runtime: &'a [OsString],
    /// Whether TypeScript may be downloaded.
    pub online: bool,
    /// Where the other assets are published, by logical path.
    pub files: BTreeMap<String, String>,
}

/// The site's own TypeScript settings, at its root, as editors read them.
pub(crate) const SITE_TSCONFIG: &str = "tsconfig.json";

/// typeset's compiler options where the site's `tsconfig.json` sets none.
const DEFAULTS: &[(&str, &str)] = &[
    ("target", r#""es2022""#),
    ("lib", r#"["es2023", "dom", "dom.iterable"]"#),
    ("strict", "true"),
    ("jsx", r#""react-jsx""#),
    ("skipLibCheck", "true"),
    ("forceConsistentCasingInFileNames", "true"),
    ("types", "[]"),
];

/// Options typeset decides whatever the site's `tsconfig.json` says: how files
/// are found and where `tsc` writes them.
const FORCED: &[(&str, &str)] = &[
    ("module", r#""esnext""#),
    ("moduleResolution", r#""bundler""#),
    ("resolveJsonModule", "true"),
    ("rewriteRelativeImportExtensions", "true"),
    ("noEmit", "false"),
    ("newLine", r#""lf""#),
    ("rootDir", r#""src""#),
    ("outDir", r#""out""#),
];

/// Options of the site's `tsconfig.json` left out: they are for editors
/// and other tools, or would change where and what `tsc` writes.
const DROPPED: &[&str] = &[
    "allowImportingTsExtensions",
    "baseUrl",
    "composite",
    "declaration",
    "declarationDir",
    "declarationMap",
    "emitDeclarationOnly",
    "incremental",
    "inlineSourceMap",
    "inlineSources",
    "mapRoot",
    "noEmitOnError",
    "outFile",
    "rootDirs",
    "sourceMap",
    "sourceRoot",
    "tsBuildInfoFile",
];

/// Where shared parts and other files go, under the assets.
const PARTS_DIR: &str = "chunks";

/// The licenses of the npm packages in the scripts, under the assets.
pub(crate) const LICENSES: &str = "scripts-licenses.txt";

/// Compiles the scripts in the folder `work` (absolute; emptied first).
/// Returns what they became and every problem found.
pub(crate) fn compile(
    settings: &Settings<'_>,
    scripts: &[Script<'_>],
    tsc: impl FnOnce() -> Result<PathBuf, String>,
) -> (Compiled, Vec<AssetError>) {
    let work = settings.work.as_path();
    // Problems of the whole run are shown at the first entry.
    let first = scripts
        .iter()
        .find(|script| is_entry(script.logical))
        .map_or("", |script| script.shown);
    let fail = |message: String| {
        (
            Compiled::default(),
            vec![AssetError {
                file: first.to_owned(),
                position: None,
                message,
            }],
        )
    };
    let tsc = match tsc() {
        Ok(tsc) => tsc,
        Err(message) => return fail(message),
    };
    let site = match site_options(&tsc, settings.root, scripts) {
        Ok(site) => site,
        Err(errors) => return (Compiled::default(), errors),
    };
    let (compiler, bundler) = match configs(site, settings) {
        Ok(configs) => configs,
        Err(message) => {
            return (
                Compiled::default(),
                vec![AssetError {
                    file: SITE_TSCONFIG.into(),
                    position: None,
                    message,
                }],
            );
        }
    };
    let files = [
        ("tsconfig.json", compiler),
        ("tsconfig.bundle.json", bundler),
        (
            "env.d.ts",
            frameworks::references(settings.root).to_owned()
                + &env_types(settings.env, settings.theme_types)
                + settings.types
                + &data::types(settings.data, settings.data_types)
                + &frameworks::types(settings.root),
        ),
    ];
    // The same inputs give the same scripts: `typeset dev` does not compile
    // them again when only pages changed, nor `typeset build` when only pages
    // changed since the last build.
    let key = cache_key(settings, scripts, &files);
    let with_project = |(mut compiled, errors): (Compiled, Vec<AssetError>)| {
        if errors.is_empty() {
            compiled.project = props::project(settings.type_check, || props::Project {
                work: work.to_owned(),
                cache: settings.cache.clone(),
                online: settings.online,
                key,
                scripts: scripts
                    .iter()
                    .map(|script| {
                        (
                            script.logical.to_owned(),
                            script.shown.to_owned(),
                            script.data.to_vec(),
                        )
                    })
                    .collect(),
                files: files.to_vec(),
            });
        }
        (compiled, errors)
    };
    let cache = || {
        CACHE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    };
    // The lock is let go before the disk is read.
    let in_memory = cache()
        .get(work)
        .filter(|(cached, _)| *cached == key)
        .map(|(_, result)| result.clone());
    let hit = in_memory.or_else(|| {
        let result = read_cached(settings.cache.as_deref()?, &key)?;
        cache().insert(work.to_owned(), (key, result.clone()));
        Some(result)
    });
    if let Some(result) = hit {
        // Editors read the types of `import.meta.env` there.
        let types = work.join("env.d.ts");
        if !types.is_file()
            && let Some((_, text)) = files.iter().find(|(name, _)| *name == "env.d.ts")
        {
            let _ = fs::create_dir_all(work).and_then(|()| fs::write(types, text));
        }
        return with_project(result);
    }
    // Running `tsc` failed, not the scripts: try again next time.
    let transient = std::cell::Cell::new(false);
    let result = (|| {
        if let Err(err) = stage(work, scripts, &files) {
            transient.set(true);
            return fail(format!(
                "cannot prepare `{}` for TypeScript: {err}",
                work.display()
            ));
        }

        let run = |extra: &[&str]| {
            Command::new(&tsc)
                .args(["-p", "tsconfig.json", "--pretty", "false"])
                .args(extra)
                .current_dir(work)
                .output()
                .map_err(|err| format!("cannot run `{}`: {err}", tsc.display()))
        };
        let mut first: Vec<&str> = Vec::new();
        if settings.type_check == TypeCheck::Off {
            first.push("--noCheck");
        }
        if settings.source_maps {
            // The maps carry the TypeScript itself: the browser needs no file.
            first.extend(["--sourceMap", "--inlineSources"]);
        }
        let output = match run(&first) {
            Ok(output) => output,
            Err(message) => {
                transient.set(true);
                return fail(message);
            }
        };
        let text = String::from_utf8_lossy(&output.stdout);
        let errors = diagnostics(&text, scripts);
        let mut warnings = Vec::new();
        if !errors.is_empty() {
            if settings.type_check != TypeCheck::Warnings {
                return (Compiled::default(), errors);
            }
            // `tsc` wrote the scripts all the same; without the types, only
            // the mistakes it cannot compile past are left.
            let output = match run(&["--noCheck", "--noEmit"]) {
                Ok(output) => output,
                Err(message) => {
                    transient.set(true);
                    return fail(message);
                }
            };
            let hard = diagnostics(&String::from_utf8_lossy(&output.stdout), scripts);
            if !hard.is_empty() {
                return (Compiled::default(), hard);
            }
            warnings = errors;
        } else if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return fail(format!(
                "TypeScript failed ({}): {}{}",
                output.status,
                text.trim(),
                stderr.trim()
            ));
        }

        let entries: Vec<&Script<'_>> = scripts.iter().filter(|s| is_entry(s.logical)).collect();
        let problems = Arc::default();
        let solid = solid_files(scripts, &files);
        let bundled = bundle(work, &entries, scripts, solid, settings, &problems);
        let mut problems = problems
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if problems.transient {
            transient.set(true);
        }
        warnings.append(&mut problems.warnings);
        match bundled {
            Ok(compiled) => (
                Compiled {
                    warnings,
                    ..compiled
                },
                Vec::new(),
            ),
            Err(_) if !problems.errors.is_empty() => {
                (Compiled::default(), std::mem::take(&mut problems.errors))
            }
            Err(message) => fail(message),
        }
    })();
    if !transient.get() {
        if let Some(dir) = &settings.cache {
            write_cached(dir, &key, &result);
        }
        cache().insert(work.to_owned(), (key, result.clone()));
    }
    with_project(result)
}

/// The result kept in the folder `dir` for `key`, if it is there and
/// readable. A damaged file is a miss.
fn read_cached(dir: &Path, key: &blake3::Hash) -> Option<(Compiled, Vec<AssetError>)> {
    use base64::Engine;
    use serde_json::Value;
    let text = fs::read_to_string(dir.join(format!("{}.json", key.to_hex()))).ok()?;
    let json: Value = serde_json::from_str(&text).ok()?;
    let bytes = |value: &Value| {
        base64::engine::general_purpose::STANDARD
            .decode(value.as_str()?)
            .ok()
    };
    let text = |value: &Value| value.as_str().map(str::to_owned);
    let problems = |value: &Value| -> Option<Vec<AssetError>> {
        value
            .as_array()?
            .iter()
            .map(|problem| {
                let position = match &problem["position"] {
                    Value::Null => None,
                    position => Some((
                        u32::try_from(position[0].as_u64()?).ok()?,
                        u32::try_from(position[1].as_u64()?).ok()?,
                    )),
                };
                Some(AssetError {
                    file: text(&problem["file"])?,
                    position,
                    message: text(&problem["message"])?,
                })
            })
            .collect()
    };
    let entries = json["entries"]
        .as_array()?
        .iter()
        .map(|entry| {
            Some(Entry {
                logical: text(&entry["logical"])?,
                path: text(&entry["path"])?,
                code: bytes(&entry["code"])?,
                imports: entry["imports"]
                    .as_array()?
                    .iter()
                    .map(text)
                    .collect::<Option<_>>()?,
            })
        })
        .collect::<Option<_>>()?;
    let parts = json["parts"]
        .as_array()?
        .iter()
        .map(|part| Some((text(&part["path"])?, bytes(&part["data"])?)))
        .collect::<Option<_>>()?;
    Some((
        Compiled {
            entries,
            parts,
            warnings: problems(&json["warnings"])?,
            project: None,
        },
        problems(&json["errors"])?,
    ))
}

/// Keeps `result` in the folder `dir` for `key`, in place of the results of
/// earlier inputs. Failing to write only means compiling next time.
fn write_cached(dir: &Path, key: &blake3::Hash, (compiled, errors): &(Compiled, Vec<AssetError>)) {
    use base64::Engine;
    use serde_json::json;
    let encode = |data: &[u8]| base64::engine::general_purpose::STANDARD.encode(data);
    let problems = |list: &[AssetError]| {
        list.iter()
            .map(|problem| {
                json!({
                    "file": problem.file,
                    "position": problem.position.map(|(line, column)| [line, column]),
                    "message": problem.message,
                })
            })
            .collect::<Vec<_>>()
    };
    let json = json!({
        "entries": compiled.entries.iter().map(|entry| json!({
            "logical": entry.logical,
            "path": entry.path,
            "code": encode(&entry.code),
            "imports": entry.imports,
        })).collect::<Vec<_>>(),
        "parts": compiled.parts.iter().map(|(path, data)| json!({
            "path": path,
            "data": encode(data),
        })).collect::<Vec<_>>(),
        "warnings": problems(&compiled.warnings),
        "errors": problems(errors),
    });
    let name = format!("{}.json", key.to_hex());
    if fs::create_dir_all(dir).is_err() {
        return;
    }
    // Written beside and renamed: a build that stops halfway leaves no
    // half-written file.
    let temporary = dir.join(format!(".{name}.{}", std::process::id()));
    if fs::write(&temporary, json.to_string()).is_err()
        || fs::rename(&temporary, dir.join(&name)).is_err()
    {
        let _ = fs::remove_file(&temporary);
        return;
    }
    if let Ok(old) = fs::read_dir(dir) {
        for file in old.flatten() {
            if file.file_name() != *name.as_str() && file.file_name() != "props.json" {
                let _ = fs::remove_file(file.path());
            }
        }
    }
}

/// The last result for each working folder, by the hash of its inputs.
type Cached = (blake3::Hash, (Compiled, Vec<AssetError>));
static CACHE: std::sync::LazyLock<std::sync::Mutex<BTreeMap<PathBuf, Cached>>> =
    std::sync::LazyLock::new(Default::default);

/// A hash of everything the scripts are made from: typeset's and TypeScript's
/// versions, the settings, the files, the resolved `tsconfig.json`s and
/// the npm lockfiles (for the packages in `node_modules/`).
fn cache_key(
    settings: &Settings<'_>,
    scripts: &[Script<'_>],
    files: &[(&str, String)],
) -> blake3::Hash {
    let mut hasher = blake3::Hasher::new();
    let mut add = |bytes: &[u8]| {
        hasher.update(&(bytes.len() as u64).to_le_bytes());
        hasher.update(bytes);
    };
    add(env!("CARGO_PKG_VERSION").as_bytes());
    add(crate::typescript::VERSION.as_bytes());
    add(settings.root.to_string_lossy().as_bytes());
    for dir in settings.dirs {
        add(dir.to_string_lossy().as_bytes());
    }
    add(&[
        u8::from(settings.minify),
        settings.type_check as u8,
        u8::from(settings.source_maps),
        u8::from(settings.runtime.is_empty()),
    ]);
    // `url()` in the styles of components.
    if scripts
        .iter()
        .any(|script| components::is_component(script.logical))
    {
        for (logical, path) in &settings.files {
            add(logical.as_bytes());
            add(path.as_bytes());
        }
    }
    add(serde_json::to_string(settings.env)
        .unwrap_or_default()
        .as_bytes());
    add(settings.theme.to_string().as_bytes());
    // Of the data files, those a script may import.
    for (name, value) in settings.data {
        let module = format!("{}{name}", data::PREFIX);
        let named = |script: &Script<'_>| {
            std::str::from_utf8(script.data).is_ok_and(|text| text.contains(&module))
        };
        if scripts.iter().any(named) {
            add(module.as_bytes());
            add(value.to_string().as_bytes());
        }
    }
    for script in scripts {
        add(script.logical.as_bytes());
        add(script.shown.as_bytes());
        add(script.data);
    }
    for (name, text) in files {
        add(name.as_bytes());
        add(text.as_bytes());
    }
    for lockfile in LOCKFILES {
        match fs::read(settings.root.join(lockfile)) {
            Ok(data) => add(&data),
            Err(_) => add(b"-"),
        }
    }
    hasher.finalize()
}

/// The files that change when the npm packages do: the lockfiles of each
/// package manager and what they record in `node_modules/`.
pub(crate) const LOCKFILES: &[&str] = &[
    "package.json",
    "package-lock.json",
    "node_modules/.package-lock.json",
    "pnpm-lock.yaml",
    "node_modules/.modules.yaml",
    "yarn.lock",
    "node_modules/.yarn-state.yml",
    "bun.lock",
    "bun.lockb",
];

/// The folder `tsc` and the bundler work in: `inside` the site
/// (`.typeset/scripts`), or, when the site cannot be written to (a read-only
/// mount), a folder of its own in the user's cache, else in the system's
/// temporary folder, named after the site's path. The site's
/// `node_modules/` is linked into that one: `tsc` and the bundler look for
/// packages upwards from where they work.
pub(crate) fn work_dir(root: &Path, inside: PathBuf) -> PathBuf {
    if fs::create_dir_all(&inside).is_ok() {
        return inside;
    }
    let root = std::path::absolute(root).unwrap_or_else(|_| root.to_owned());
    let name = blake3::hash(root.as_os_str().as_encoded_bytes()).to_hex();
    let candidates = dirs::cache_dir()
        .into_iter()
        .chain([std::env::temp_dir()])
        .map(|dir| dir.join("typeset/scripts").join(&name[..16]));
    for outside in candidates {
        if fs::create_dir_all(&outside).is_err() {
            continue;
        }
        let modules = root.join(crate::npm::MODULES);
        let link = outside.join(crate::npm::MODULES);
        if modules.is_dir() && fs::symlink_metadata(&link).is_err() {
            #[cfg(unix)]
            let _ = std::os::unix::fs::symlink(&modules, &link);
        }
        return outside;
    }
    // Nowhere to write: staging names the folder in its error.
    inside
}

/// Whether a file is published as its own script: a TypeScript file or a
/// component (`.vue`, `.svelte`). `x.svelte.ts` is a part of components.
pub(crate) fn is_entry(logical: &str) -> bool {
    let name = logical
        .rsplit('/')
        .next()
        .unwrap_or(logical)
        .to_ascii_lowercase();
    let script =
        is_typescript(&name) && !name.ends_with(".d.ts") && !components::is_component(stem(&name));
    (script || components::is_component(&name)) && !name.starts_with('_')
}

/// The `.tsx` files with Solid's JSX: those that say so
/// (`@jsxImportSource`), or all when the compiler's options do.
fn solid_files(scripts: &[Script<'_>], files: &[(&str, String)]) -> BTreeSet<String> {
    const PRAGMA: &str = "@jsxImportSource";
    let options: serde_json::Value = files
        .iter()
        .find(|(name, _)| *name == "tsconfig.json")
        .and_then(|(_, text)| serde_json::from_str(text).ok())
        .unwrap_or_default();
    let default = options["compilerOptions"]["jsxImportSource"]
        .as_str()
        .unwrap_or_default();
    scripts
        .iter()
        .filter(|script| script.logical.ends_with(".tsx"))
        .filter(|script| {
            let text = String::from_utf8_lossy(script.data);
            let source = text
                .split_once(PRAGMA)
                .and_then(|(_, rest)| rest.split_whitespace().next())
                .unwrap_or(default);
            frameworks::is_solid(source)
        })
        .map(|script| script.logical.to_owned())
        .collect()
}

/// Whether a file is TypeScript: `.ts` (`.d.ts` too) or `.tsx`.
pub(crate) fn is_typescript(logical: &str) -> bool {
    let logical = logical.to_ascii_lowercase();
    logical.ends_with(".ts") || logical.ends_with(".tsx")
}

/// Whether scripts may import a file that is not TypeScript.
pub(crate) fn is_script_data(logical: &str) -> bool {
    let logical = logical.to_ascii_lowercase();
    logical.ends_with(".json") || logical.ends_with(".wasm") || components::is_component(&logical)
}

/// Writes the scripts and the generated `files` into `work`. Files that
/// are not TypeScript go to `out/` too, where the bundler finds them
/// (`tsc` writes imported JSON there again).
pub(crate) fn stage(
    work: &Path,
    scripts: &[Script<'_>],
    files: &[(&str, String)],
) -> std::io::Result<()> {
    for dir in ["src", "out"] {
        match fs::remove_dir_all(work.join(dir)) {
            Err(err) if err.kind() != std::io::ErrorKind::NotFound => return Err(err),
            _ => {}
        }
    }
    for script in scripts {
        let mut dirs = vec!["src"];
        if !is_typescript(script.logical) {
            dirs.push("out");
        }
        for dir in dirs {
            let path = work.join(dir).join(script.logical);
            if let Some(dir) = path.parent() {
                fs::create_dir_all(dir)?;
            }
            fs::write(path, script.data)?;
        }
    }
    for (name, text) in files {
        fs::write(work.join(name), text)?;
    }
    Ok(())
}

/// The compiler options of the site's `tsconfig.json`, as `tsc` reads them
/// (comments, `extends` and all); none if there is no such file.
fn site_options(
    tsc: &Path,
    root: &Path,
    scripts: &[Script<'_>],
) -> Result<serde_json::Map<String, serde_json::Value>, Vec<AssetError>> {
    if !root.join(SITE_TSCONFIG).is_file() {
        return Ok(serde_json::Map::new());
    }
    let fail = |message: String| {
        vec![AssetError {
            file: SITE_TSCONFIG.into(),
            position: None,
            message,
        }]
    };
    // `--showConfig` leaves out what it does not understand; listing the
    // files (nothing is checked) reports mistakes, at their place.
    let output = Command::new(tsc)
        .args(["-p", SITE_TSCONFIG, "--listFilesOnly", "--pretty", "false"])
        .current_dir(root)
        .output()
        .map_err(|err| fail(format!("cannot run `{}`: {err}", tsc.display())))?;
    let errors: Vec<AssetError> = diagnostics(&String::from_utf8_lossy(&output.stdout), scripts)
        .into_iter()
        // "No inputs were found": the site's own `include` is not typeset's.
        .filter(|error| !error.message.ends_with("(TS18003)"))
        .collect();
    if !errors.is_empty() {
        return Err(errors);
    }
    let output = Command::new(tsc)
        .args(["--showConfig", "-p", SITE_TSCONFIG, "--pretty", "false"])
        .current_dir(root)
        .output()
        .map_err(|err| fail(format!("cannot run `{}`: {err}", tsc.display())))?;
    let text = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() {
        let errors = diagnostics(&text, scripts);
        return Err(if errors.is_empty() {
            fail(format!("TypeScript cannot read it: {}", text.trim()))
        } else {
            errors
        });
    }
    let config: serde_json::Value = serde_json::from_str(&text).map_err(|err| {
        fail(format!(
            "TypeScript showed it in a way typeset cannot read: {err}"
        ))
    })?;
    Ok(config
        .get("compilerOptions")
        .and_then(serde_json::Value::as_object)
        .cloned()
        .unwrap_or_default())
}

/// The `tsconfig.json` `tsc` compiles with and the one the bundler finds
/// `paths` shortcuts with: the site's options over typeset's defaults, with
/// the paths moved to the copies in `src/` (and `out/`).
fn configs(
    site: serde_json::Map<String, serde_json::Value>,
    settings: &Settings<'_>,
) -> Result<(String, String), String> {
    use serde_json::{Map, Value, json};
    let parse = |text: &str| serde_json::from_str::<Value>(text).expect("typeset's own JSON");
    let root = std::path::absolute(settings.root).map_err(|err| err.to_string())?;
    let dirs: Vec<PathBuf> = settings
        .dirs
        .iter()
        .map(|dir| normalize(&root.join(dir)))
        .collect();
    // A path of the site, as seen from `<work>/<into>/`.
    let moved = |target: &str, into: &str| {
        let path = normalize(&root.join(target));
        dirs.iter()
            .find_map(|dir| path.strip_prefix(dir).ok())
            .and_then(Path::to_str)
            .map_or_else(
                || path.to_string_lossy().into_owned(),
                |rest| format!("./{into}/{}", rest.replace('\\', "/")),
            )
    };

    let mut options: Map<String, Value> = DEFAULTS
        .iter()
        .map(|(name, value)| ((*name).to_owned(), parse(value)))
        .collect();
    if !site.contains_key("jsx")
        && let Some(source) = frameworks::jsx_import_source(settings.root)
    {
        options.insert("jsxImportSource".into(), source.into());
    }
    let mut compiled_paths = Map::new();
    let mut bundled_paths = Map::new();
    let solid = site
        .get("jsxImportSource")
        .and_then(Value::as_str)
        .is_some_and(frameworks::is_solid);
    for (name, value) in site {
        if DROPPED.contains(&name.as_str()) || FORCED.iter().any(|(forced, _)| *forced == name) {
            continue;
        }
        match (name.as_str(), &value) {
            // What Solid's guide says: its compiler gets the JSX anyway.
            ("jsx", Value::String(jsx)) if solid && jsx == "preserve" => {}
            ("jsx", Value::String(jsx)) if matches!(jsx.as_str(), "preserve" | "react-native") => {
                return Err(format!(
                    "`jsx`: \"{jsx}\" leaves JSX for another tool, but typeset publishes the \
                     scripts itself; use \"react-jsx\""
                ));
            }
            ("paths", Value::Object(paths)) => {
                for (pattern, targets) in paths {
                    let targets: Vec<&str> = targets
                        .as_array()
                        .map(|targets| targets.iter().filter_map(Value::as_str).collect())
                        .unwrap_or_default();
                    compiled_paths.insert(
                        pattern.clone(),
                        targets.iter().map(|t| moved(t, "src")).collect(),
                    );
                    bundled_paths.insert(
                        pattern.clone(),
                        targets
                            .iter()
                            .map(|t| compiled_name(&moved(t, "out")))
                            .collect(),
                    );
                }
            }
            ("typeRoots", Value::Array(roots)) => {
                let roots: Vec<Value> = roots
                    .iter()
                    .filter_map(Value::as_str)
                    .map(|root| moved(root, "src").into())
                    .collect();
                options.insert(name, roots.into());
            }
            _ => {
                options.insert(name, value);
            }
        }
    }
    for (name, value) in FORCED {
        options.insert((*name).to_owned(), parse(value));
    }
    if !compiled_paths.is_empty() {
        options.insert("paths".into(), compiled_paths.into());
    }
    let compiler = json!({ "compilerOptions": options, "include": ["src", "env.d.ts"] });
    let bundler = json!({ "compilerOptions": { "paths": bundled_paths } });
    let pretty = |value: &Value| serde_json::to_string_pretty(value).expect("JSON") + "\n";
    Ok((pretty(&compiler), pretty(&bundler)))
}

/// `x.ts` or `x.tsx` → `x.js`: the name `tsc` writes.
pub(crate) fn compiled_name(path: &str) -> String {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".d.ts") {
        return path.to_owned();
    }
    for extension in [".tsx", ".ts"] {
        if lower.ends_with(extension) {
            return format!("{}.js", &path[..path.len() - extension.len()]);
        }
    }
    path.to_owned()
}

/// The types of `import.meta.env` and of the `typeset` module, for `tsc`.
fn env_types(env: &BTreeMap<String, serde_json::Value>, theme_types: &str) -> String {
    let mut text = String::from(
        "// The values typeset gives scripts (`[scripts.env]` in site.toml and its own).\n\
         interface ImportMetaEnv {\n",
    );
    for (name, value) in env {
        let kind = match value {
            serde_json::Value::Bool(_) => "boolean",
            serde_json::Value::Number(_) => "number",
            _ => "string",
        };
        text += &format!("  readonly {name}: {kind};\n");
    }
    text + "}\ninterface ImportMeta {\n  readonly env: ImportMetaEnv;\n}\n"
        + &TYPESET_MODULE_TYPES.replace("THEME_TYPES", theme_types)
}

/// The types of the `typeset` module scripts can import ([`TypesetModule`]).
const TYPESET_MODULE_TYPES: &str = r#"
// What typeset gives scripts: `import { data } from "typeset"`.
declare module "typeset" {
  /**
   * The value `data("<name>", …)` of `@typeset/web` put into this page, as
   * JSON. Throws if the page has no data by that name.
   */
  export function data<T = unknown>(name: string): T;
  /**
   * The site's theme: its name, version and settings (`[theme.options]`
   * of site.toml, defaults filled in); `null` if the site has none.
   */
  export const theme: THEME_TYPES;
  /** What an island's script is given besides its element and props. */
  export interface IslandContext {
    /** Aborted when the island is taken down: give it to `addEventListener`, `fetch`, … */
    readonly signal: AbortSignal;
    /** The language of the page around the island: `tr`. */
    readonly lang: string;
    /** The path the site is published at: `/` or `/blog/`. */
    readonly baseUrl: string;
    /** The element's id, `""` if it has none. */
    readonly id: string;
    /** The HTML the page has in the island, before the script changes it. */
    readonly initialHtml: string;
  }
  /**
   * The default export of an island's script (`island()` of `@typeset/web`
   * and of the templates). It may return a function that takes the island
   * down again.
   */
  export type Island<Props = unknown, Root extends Element = HTMLElement> = (
    el: Root,
    props: Props,
    ctx: IslandContext,
  ) => void | (() => void) | Promise<void | (() => void)>;
  /** Loads an island that has `load: "manual"`. */
  export function hydrate(el: Element): void;
  /** What scripts and islands of a page tell each other ([`channel`]). */
  export interface Channel<T> {
    /** Gives `value` to every listener of the page, right away. */
    send(value: T): void;
    /**
     * Calls `fn` with each value sent from now on, until the function it
     * returns is called or `options.signal` (an island's `ctx.signal`) is
     * aborted.
     */
    listen(fn: (value: T) => void, options?: { signal?: AbortSignal; once?: boolean }): () => void;
    /** The value sent last, for an island loaded after it; `undefined` before the first. */
    readonly last: T | undefined;
  }
  /** The page's channel by this name; every script gets the same one. */
  export function channel<T = unknown>(name: string): Channel<T>;
}
"#;

/// The `typeset` module: what typeset gives scripts.
const TYPESET_MODULE: &str = r#"export function data(name) {
  const element = document.getElementById("typeset-data-" + name);
  if (element === null) {
    throw new Error(`typeset: this page has no data("${name}")`);
  }
  return JSON.parse(element.textContent);
}
export function hydrate(el) {
  // For a runtime that runs after this, then for one that did.
  el.setAttribute("data-load", "load");
  el.dispatchEvent(new Event("typeset:hydrate", { bubbles: true }));
}
export function channel(name) {
  // On the document: `typeset dev` may load this module again.
  const values = (document[Symbol.for("typeset.channels")] ??= new Map());
  const type = "typeset:channel:" + name;
  return {
    send(value) {
      values.set(name, value);
      document.dispatchEvent(new CustomEvent(type, { detail: [value] }));
    },
    listen(fn, options) {
      const on = (event) => fn(event.detail[0]);
      document.addEventListener(type, on, options);
      return () => document.removeEventListener(type, on);
    },
    get last() {
      return values.get(name);
    },
  };
}
"#;

/// The id of the `typeset` module in the bundle.
const TYPESET_MODULE_ID: &str = "\0typeset";

/// Gives scripts the `typeset` module ([`TYPESET_MODULE`], then `theme`), the
/// helpers of the frameworks ([`Framework`]) and the site's data files
/// ([`crate::data`]).
#[derive(Debug)]
struct TypesetModule {
    code: String,
    /// The site root, where the frameworks are.
    root: PathBuf,
    data: Data,
}

impl Plugin for TypesetModule {
    fn name(&self) -> Cow<'static, str> {
        Cow::Borrowed("typeset:module")
    }

    fn register_hook_usage(&self) -> HookUsage {
        HookUsage::ResolveId | HookUsage::Load
    }

    async fn resolve_id(
        &self,
        _ctx: &PluginContext,
        args: &HookResolveIdArgs<'_>,
    ) -> HookResolveIdReturn {
        if args.specifier == "typeset" {
            return Ok(Some(HookResolveIdOutput::from_id(TYPESET_MODULE_ID)));
        }
        if let Some(name) = args.specifier.strip_prefix(data::PREFIX) {
            if !self.data.contains_key(name) {
                anyhow::bail!(data::missing(args.specifier, &self.data));
            }
            return Ok(Some(HookResolveIdOutput::from_id(format!(
                "\0{}",
                args.specifier
            ))));
        }
        let Some(framework) = Framework::by_module(args.specifier, &self.root) else {
            return Ok(None);
        };
        if framework
            .package
            .is_some_and(|package| !frameworks::installed(&self.root, package))
        {
            anyhow::bail!(framework.missing());
        }
        Ok(Some(HookResolveIdOutput::from_id(format!(
            "\0{}",
            args.specifier
        ))))
    }

    async fn load(&self, _ctx: SharedLoadPluginContext, args: &HookLoadArgs<'_>) -> HookLoadReturn {
        let module = args.id.strip_prefix('\0');
        let file = module.and_then(|module| self.data.get(module.strip_prefix(data::PREFIX)?));
        if let Some(value) = file {
            return Ok(Some(HookLoadOutput {
                code: data::code(value).into(),
                ..HookLoadOutput::default()
            }));
        }
        let code = if args.id == TYPESET_MODULE_ID {
            Some(self.code.as_str())
        } else {
            module
                .and_then(|module| Framework::by_module(module, &self.root))
                .map(|framework| framework.code)
        };
        Ok(code.map(|code| HookLoadOutput {
            code: code.into(),
            ..HookLoadOutput::default()
        }))
    }
}

/// Reads `tsc`'s messages (`--pretty false`):
/// `src/js/main.ts(4,7): error TS2322: Type …`, continued on indented lines,
/// or `error TS5023: …` for the whole project.
fn diagnostics(text: &str, scripts: &[Script<'_>]) -> Vec<AssetError> {
    diagnostics_by(text, &|file| shown(file, scripts))
}

/// [`diagnostics`], with `shown` naming the files.
pub(crate) fn diagnostics_by(text: &str, shown: &dyn Fn(&str) -> String) -> Vec<AssetError> {
    let mut errors: Vec<AssetError> = Vec::new();
    for line in text.lines() {
        if line.starts_with([' ', '\t']) {
            if let Some(last) = errors.last_mut() {
                last.message.push('\n');
                last.message.push_str(line.trim());
            }
            continue;
        }
        let located = line.split_once("): error ").and_then(|(place, message)| {
            let (file, position) = place.rsplit_once('(')?;
            let (line, column) = position.split_once(',')?;
            Some((file, line.parse().ok()?, column.parse().ok()?, message))
        });
        if let Some((file, line, column, message)) = located {
            errors.push(AssetError {
                file: shown(file),
                position: Some((line, column)),
                message: message_text(message),
            });
        } else if let Some(message) = line.strip_prefix("error ") {
            errors.push(AssetError {
                file: "tsconfig.json".into(),
                position: None,
                message: message_text(message),
            });
        }
    }
    errors
}

/// `TS2322: Type …` → `Type … (TS2322)`.
fn message_text(message: &str) -> String {
    match message.split_once(": ") {
        Some((code, text)) if code.starts_with("TS") => format!("{text} ({code})"),
        _ => message.to_owned(),
    }
}

/// The site-relative path of a file `tsc` names (`src/js/main.ts`).
fn shown(file: &str, scripts: &[Script<'_>]) -> String {
    let file = file.replace('\\', "/");
    file.strip_prefix("src/")
        .and_then(|logical| scripts.iter().find(|s| s.logical == logical))
        .map_or(file.clone(), |script| script.shown.to_owned())
}

/// The logical path without `.ts` or `.tsx`: `js/main`.
fn stem(logical: &str) -> &str {
    let lower = logical.to_ascii_lowercase();
    [".tsx", ".ts"]
        .iter()
        .find(|extension| lower.ends_with(*extension))
        .map_or(logical, |extension| {
            &logical[..logical.len() - extension.len()]
        })
}

/// Bundles the entries from `tsc`'s output, all in one run so that what
/// they share is published once.
fn bundle(
    work: &Path,
    entries: &[&Script<'_>],
    scripts: &[Script<'_>],
    solid: BTreeSet<String>,
    settings: &Settings<'_>,
    problems: &Arc<std::sync::Mutex<Problems>>,
) -> Result<Compiled, String> {
    let names: BTreeMap<String, String> = entries
        .iter()
        .map(|script| (stem(script.logical).to_owned(), script.logical.to_owned()))
        .collect();
    let work = work.to_owned();
    let shown: BTreeMap<String, String> = scripts
        .iter()
        .map(|script| (script.logical.to_owned(), script.shown.to_owned()))
        .collect();
    let root = std::path::absolute(settings.root).unwrap_or_else(|_| settings.root.to_owned());
    let base = settings.env.get("BASE_URL").and_then(|url| url.as_str());
    let components = Components {
        work: work.clone(),
        root: root.clone(),
        shown: shown.clone(),
        solid,
        runtime: settings.runtime.to_vec(),
        development: settings.env.get("DEV") == Some(&serde_json::Value::Bool(true)),
        minify: settings.minify,
        urls: settings
            .files
            .iter()
            .map(|(logical, path)| (logical.clone(), format!("{}{path}", base.unwrap_or("/"))))
            .collect(),
        process: std::sync::Mutex::default(),
        problems: problems.clone(),
    };
    let minify = settings.minify;
    let module = TypesetModule {
        code: format!("{TYPESET_MODULE}export const theme = {};\n", settings.theme),
        root: settings.root.to_owned(),
        data: settings.data.clone(),
    };
    // In the maps, a file is named by its address in the site
    // (`/assets/js/main.ts`, `/node_modules/x/index.js`).
    let source_maps = settings.source_maps.then(|| SourceNames {
        root,
        src: work.join("src"),
        shown,
    });
    // `import.meta.env.NAME` and `import.meta.env` become their values.
    let mut define: Vec<(String, String)> = settings
        .env
        .iter()
        .map(|(name, value)| (format!("import.meta.env.{name}"), value.to_string()))
        .collect();
    define.push((
        "import.meta.env".into(),
        serde_json::Value::Object(settings.env.clone().into_iter().collect()).to_string(),
    ));
    // What npm packages (React, …) look at to drop their development code.
    let development = settings.env.get("DEV") == Some(&serde_json::Value::Bool(true));
    define.push((
        "process.env.NODE_ENV".into(),
        if development {
            "\"development\""
        } else {
            "\"production\""
        }
        .into(),
    ));
    // What Vue asks its bundler: the options API stays, its development
    // tools go.
    for (name, value) in [
        ("__VUE_OPTIONS_API__", "true"),
        ("__VUE_PROD_DEVTOOLS__", "false"),
        ("__VUE_PROD_HYDRATION_MISMATCH_DETAILS__", "false"),
    ] {
        define.push((name.into(), value.into()));
    }
    // rolldown is asynchronous: its own runtime, on its own thread, so this
    // also works when called from within one (`typeset dev`).
    // A crash there is caught there: the guard only sees its own thread.
    let run = std::thread::spawn(move || {
        typeset_html::guard::catch("while bundling the scripts", || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|err| format!("cannot start the bundler: {err}"))?;
            runtime.block_on(generate(
                (module, components),
                &work,
                &names,
                minify,
                define,
                source_maps,
            ))
        })
        .unwrap_or_else(|crash| Err(format!("{crash}; {}", typeset_html::guard::REPORT)))
    });
    run.join()
        .unwrap_or_else(|_| Err("the bundler stopped unexpectedly; please report this".into()))
}

async fn generate(
    (module, components): (TypesetModule, Components),
    work: &Path,
    names: &BTreeMap<String, String>,
    minify: bool,
    define: Vec<(String, String)>,
    source_maps: Option<SourceNames>,
) -> Result<Compiled, String> {
    let mut plugins = vec![
        Arc::new(Pluginable::new(Workers {
            out: work.join("out"),
        })),
        Arc::new(Pluginable::new(module)),
        Arc::new(Pluginable::new(components)),
    ];
    let mut sourcemap = None;
    let mut sourcemap_path_transform = None;
    if let Some(names) = source_maps {
        plugins.push(Arc::new(Pluginable::new(TscMaps)));
        sourcemap = Some(SourceMapType::Inline);
        let names = Arc::new(names);
        sourcemap_path_transform = Some(SourceMapPathTransform::new(Arc::new(
            move |sources: Vec<String>, map: &str| {
                let dir = Path::new(map).parent().unwrap_or(Path::new("")).to_owned();
                let names = names.clone();
                Box::pin(async move {
                    Ok(sources
                        .iter()
                        .map(|source| names.name(&normalize(&dir.join(source))))
                        .collect())
                })
            },
        )));
    }
    let pattern = |pattern: &str| Some(ChunkFilenamesOutputOption::String(pattern.into()));
    let mut bundler = Bundler::with_plugins(
        BundlerOptions {
            input: Some(
                names
                    .iter()
                    .map(|(stem, logical)| rolldown::InputItem {
                        name: Some(stem.clone()),
                        import: if components::is_component(logical) {
                            format!("{}{logical}", components::ENTRY)
                        } else {
                            format!("./out/{stem}.js")
                        },
                    })
                    .collect(),
            ),
            cwd: Some(work.to_owned()),
            platform: Some(Platform::Browser),
            // Svelte's packages publish their components under `svelte`.
            resolve: Some(rolldown::ResolveOptions {
                condition_names: Some(vec!["module".into(), "svelte".into()]),
                ..rolldown::ResolveOptions::default()
            }),
            format: Some(OutputFormat::Esm),
            minify: Some(RawMinifyOptions::Bool(minify)),
            define: Some(define.into_iter().collect()),
            // Only the `paths` shortcuts, pointing into `out/`.
            tsconfig: Some(TsConfig::Manual(work.join("tsconfig.bundle.json"))),
            // The same hashes as the other assets: ten hexadecimal digits.
            hash_characters: Some(HashCharacters::Hex),
            entry_filenames: pattern("[name].[hash:10].js"),
            chunk_filenames: pattern(&format!("{PARTS_DIR}/[name].[hash:10].js")),
            asset_filenames: Some(AssetFilenamesOutputOption::String(format!(
                "{PARTS_DIR}/[name].[hash:10][extname]"
            ))),
            experimental: Some(ExperimentalOptions {
                resolve_new_url_to_asset: Some(true),
                ..ExperimentalOptions::default()
            }),
            sourcemap,
            sourcemap_path_transform,
            ..BundlerOptions::default()
        },
        plugins,
    )
    .map_err(|err| format!("{err}"))?;
    let output = bundler.generate().await.map_err(|err| format!("{err}"))?;

    let mut compiled = Compiled::default();
    let mut imports: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut entries = Vec::new();
    let mut packages = BTreeSet::new();
    for asset in output.assets {
        match asset {
            Output::Chunk(chunk) => {
                packages.extend(chunk.module_ids.iter().filter_map(|id| package_dir(id)));
                let file = chunk.filename.to_string();
                imports.insert(
                    file.clone(),
                    chunk.imports.iter().map(ToString::to_string).collect(),
                );
                match names.get(chunk.name.as_str()).filter(|_| chunk.is_entry) {
                    Some(logical) => entries.push((logical.clone(), file, chunk.code.clone())),
                    None => compiled.parts.push((file, chunk.code.clone().into_bytes())),
                }
            }
            Output::Asset(asset) => compiled
                .parts
                .push((asset.filename.to_string(), asset.source.as_bytes().to_vec())),
        }
    }
    if !packages.is_empty() {
        compiled
            .parts
            .push((LICENSES.into(), licenses(&packages).into_bytes()));
    }
    for (logical, path, code) in entries {
        // Every part loaded before the entry runs, nearest first.
        let mut seen = BTreeSet::new();
        let mut order = Vec::new();
        let mut queue = imports.get(&path).cloned().unwrap_or_default();
        while !queue.is_empty() {
            let file = queue.remove(0);
            if seen.insert(file.clone()) {
                queue.extend(imports.get(&file).cloned().unwrap_or_default());
                order.push(file);
            }
        }
        compiled.entries.push(Entry {
            logical,
            path,
            code: code.into_bytes(),
            imports: order,
        });
    }
    Ok(compiled)
}

/// The folder of the npm package a module is in:
/// `/site/node_modules/@scope/name/dist/x.js` → `/site/node_modules/@scope/name`.
fn package_dir(id: &str) -> Option<PathBuf> {
    const MODULES: &str = "/node_modules/";
    let id = id.replace('\\', "/");
    let at = id.rfind(MODULES)? + MODULES.len();
    let mut parts = id[at..].split('/');
    let first = parts.next()?;
    let name = if first.starts_with('@') {
        format!("{first}/{}", parts.next()?)
    } else {
        first.to_owned()
    };
    Some(PathBuf::from(format!("{}{name}", &id[..at])))
}

/// The licenses of the packages, for `scripts-licenses.txt`: each one's
/// name, version and license, then its license file, as it came.
fn licenses(packages: &BTreeSet<PathBuf>) -> String {
    let mut text = String::from(
        "The scripts of this site contain code of these npm packages, under these licenses.\n",
    );
    let mut seen = BTreeSet::new();
    for dir in packages {
        let manifest: serde_json::Value = fs::read(dir.join("package.json"))
            .ok()
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default();
        let field = |key: &str| manifest.get(key).and_then(serde_json::Value::as_str);
        let name = field("name").map_or_else(|| dir.display().to_string(), str::to_owned);
        let version = field("version").unwrap_or("?");
        if !seen.insert(format!("{name}@{version}")) {
            continue;
        }
        text += &format!(
            "\n{}\n{name} {version}\nLicense: {}\n",
            "-".repeat(72),
            field("license").unwrap_or("not stated")
        );
        let mut files: Vec<PathBuf> = fs::read_dir(dir)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                let name = path
                    .file_name()
                    .map(|name| name.to_string_lossy().to_ascii_uppercase())
                    .unwrap_or_default();
                path.is_file()
                    && ["LICENSE", "LICENCE", "COPYING", "NOTICE"]
                        .iter()
                        .any(|prefix| name.starts_with(prefix))
            })
            .collect();
        files.sort();
        for file in files {
            if let Ok(license) = fs::read_to_string(&file) {
                text += "\n";
                text += license.trim_end();
                text += "\n";
            }
        }
    }
    text
}

/// Makes `new URL("./worker.ts", import.meta.url)` a script of its own.
///
/// `tsc` leaves the URL as written, while the file is `out/…/worker.js`:
/// that file becomes an entry of the bundle and the URL its published name.
/// The pattern is the one Vite and the browsers' own guides use for workers.
#[derive(Debug)]
struct Workers {
    /// `<work>/out`, which every worker must be in.
    out: PathBuf,
}

impl Plugin for Workers {
    fn name(&self) -> Cow<'static, str> {
        Cow::Borrowed("typeset:workers")
    }

    fn register_hook_usage(&self) -> HookUsage {
        HookUsage::Transform
    }

    async fn transform(
        &self,
        ctx: SharedTransformPluginContext,
        args: &HookTransformArgs<'_>,
    ) -> HookTransformReturn {
        if !matches!(args.module_type, ModuleType::Js | ModuleType::Ts)
            || !args.code.contains("import.meta.url")
        {
            return Ok(None);
        }
        let urls = script_urls(args.code);
        if urls.is_empty() {
            return Ok(None);
        }
        let dir = Path::new(args.id).parent().unwrap_or(Path::new(""));
        // The code keeps a map of the change, so source maps go on to `tsc`'s.
        let mut code = string_wizard::MagicString::new(args.code.as_str());
        for (span, specifier) in urls {
            let source = normalize(&dir.join(specifier));
            let compiled = source.with_extension("js");
            let logical = source
                .strip_prefix(&self.out)
                .ok()
                .filter(|_| compiled.is_file())
                .and_then(|path| path.to_str())
                .map(|path| path.replace('\\', "/"))
                .ok_or_else(|| {
                    anyhow::anyhow!(
                        "new URL(\"{specifier}\", import.meta.url): there is no such \
                         TypeScript file in the assets"
                    )
                })?;
            let reference = ctx.emit_chunk(EmittedChunk {
                name: Some(stem(&logical).into()),
                id: compiled.to_string_lossy().into_owned(),
                importer: Some(args.id.to_owned()),
                ..EmittedChunk::default()
            })?;
            let span = (u32::try_from(span.0)?, u32::try_from(span.1)?);
            code.update(
                span.0,
                span.1,
                format!("import.meta.ROLLUP_FILE_URL_{reference}"),
            )
            .map_err(|err| anyhow::anyhow!(err))?;
        }
        let map = code.source_map(string_wizard::SourceMapOptions {
            source: args.id.into(),
            hires: string_wizard::Hires::Boundary,
            include_content: false,
        });
        Ok(Some(HookTransformOutput {
            code: Some(code.to_string()),
            map: HookTransformOutputMap::Sourcemap(Box::new(map)),
            ..HookTransformOutput::default()
        }))
    }
}

/// Gives rolldown the source map `tsc` wrote beside each file of `out/`
/// (`--sourceMap`), so the bundle's map leads back to the TypeScript.
#[derive(Debug)]
struct TscMaps;

impl Plugin for TscMaps {
    fn name(&self) -> Cow<'static, str> {
        Cow::Borrowed("typeset:tsc-maps")
    }

    fn register_hook_usage(&self) -> HookUsage {
        HookUsage::Load
    }

    async fn load(&self, _ctx: SharedLoadPluginContext, args: &HookLoadArgs<'_>) -> HookLoadReturn {
        let path = Path::new(args.id);
        if path.extension().is_none_or(|extension| extension != "js") {
            return Ok(None);
        }
        let map_path = path.with_extension("js.map");
        let (Ok(code), Ok(map)) = (fs::read_to_string(path), fs::read_to_string(&map_path)) else {
            return Ok(None);
        };
        let mut map = oxc_sourcemap::SourceMap::from_json_string(&map)?.into_owned();
        // `tsc` names the sources relative to the map; rolldown wants them
        // absolute.
        let dir = map_path.parent().unwrap_or(Path::new(""));
        let sources: Vec<String> = map
            .get_sources()
            .map(|source| {
                normalize(&dir.join::<&str>(source.as_ref()))
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        map.set_sources(sources);
        Ok(Some(HookLoadOutput {
            code: code.into(),
            map: Some(map),
            ..HookLoadOutput::default()
        }))
    }
}

/// How the files in the source maps are named.
#[derive(Debug)]
struct SourceNames {
    /// The site root, absolute.
    root: PathBuf,
    /// `<work>/src`.
    src: PathBuf,
    /// The site-relative path of each logical path.
    shown: BTreeMap<String, String>,
}

impl SourceNames {
    /// `<work>/src/js/main.ts` → `/assets/js/main.ts`; a file of the site
    /// (an npm package) by its path in the site; anything else as it is.
    fn name(&self, path: &Path) -> String {
        let slashed = |path: &Path| path.to_string_lossy().replace('\\', "/");
        if let Ok(logical) = path.strip_prefix(&self.src) {
            let logical = slashed(logical);
            if let Some(shown) = self.shown.get(&logical) {
                return format!("/{shown}");
            }
        }
        match path.strip_prefix(&self.root) {
            Ok(inside) => format!("/{}", slashed(inside)),
            Err(_) => slashed(path),
        }
    }
}

/// `a/./b/../c` → `a/c`, without touching the file system.
pub(crate) fn normalize(path: &Path) -> PathBuf {
    let mut normal = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normal.pop();
            }
            other => normal.push(other),
        }
    }
    normal
}

/// The string literals in `new URL("<relative>.ts", import.meta.url)`
/// (or `.tsx`), with
/// their byte spans (quotes included). `tsc` writes this the same way
/// whatever the spacing in the source.
fn script_urls(code: &str) -> Vec<((usize, usize), &str)> {
    const START: &str = "new URL(";
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = code[from..].find(START) {
        let start = from + at + START.len();
        from = start;
        let rest = &code[start..];
        let Some(quote) = rest
            .chars()
            .next()
            .filter(|c| matches!(c, '"' | '\'' | '`'))
        else {
            continue;
        };
        let Some(length) = rest[1..].find(quote) else {
            continue;
        };
        let specifier = &rest[1..1 + length];
        let after = rest[2 + length..].trim_start();
        let Some(after) = after.strip_prefix(',') else {
            continue;
        };
        if !after.trim_start().starts_with("import.meta.url") {
            continue;
        }
        let relative = specifier.starts_with("./") || specifier.starts_with("../");
        let simple = !specifier.contains(['\\', '$', '\n']);
        if relative && simple && is_typescript(specifier) {
            found.push(((start, start + length + 2), specifier));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script<'a>(logical: &'a str, shown: &'a str) -> Script<'a> {
        Script {
            logical,
            shown,
            data: b"",
        }
    }

    #[test]
    fn entries() {
        assert!(is_entry("js/main.ts"));
        assert!(is_entry("main.ts"));
        assert!(!is_entry("js/_util.ts"));
        assert!(!is_entry("js/types.d.ts"));
        assert!(!is_entry("js/TYPES.D.TS"));
        assert!(!is_entry("js/data.json"));
        assert!(is_script_data("js/data.json"));
        assert!(is_script_data("wasm/lib.WASM"));
        assert!(!is_script_data("js/main.ts"));
    }

    #[test]
    fn finds_script_urls() {
        let code = "const a = new Worker(new URL(\"./w.ts\", import.meta.url), { type: \"module\" });\n\
                    new URL('../x/y.ts', import.meta.url);\n\
                    new URL(\"./lib.wasm\", import.meta.url);\n\
                    new URL(\"https://e.com/a.ts\", import.meta.url);\n\
                    new URL(\"./b.ts\", location.href);\n\
                    new URL(`./${n}.ts`, import.meta.url);\n";
        let urls: Vec<&str> = script_urls(code).into_iter().map(|(_, s)| s).collect();
        assert_eq!(urls, ["./w.ts", "../x/y.ts"]);
        let ((start, end), _) = script_urls(code)[0];
        assert_eq!(&code[start..end], "\"./w.ts\"");
    }

    #[test]
    fn finds_package_folders() {
        assert_eq!(
            package_dir("/s/node_modules/a/dist/x.js"),
            Some(PathBuf::from("/s/node_modules/a"))
        );
        assert_eq!(
            package_dir("/s/node_modules/a/node_modules/@b/c/x.js"),
            Some(PathBuf::from("/s/node_modules/a/node_modules/@b/c"))
        );
        assert_eq!(package_dir("/s/.typeset/scripts/out/js/main.js"), None);
    }

    #[test]
    fn normalizes_paths() {
        assert_eq!(
            normalize(Path::new("/w/out/js/../lib/./a.ts")),
            PathBuf::from("/w/out/lib/a.ts")
        );
    }

    #[test]
    fn reads_tsc_messages() {
        let scripts = [script("js/main.ts", "themes/t/assets/js/main.ts")];
        let errors = diagnostics(
            "src/js/main.ts(4,7): error TS2322: Type 'number' is not assignable to type 'string'.\n\
             src/js/other.ts(1,1): error TS2304: Cannot find name 'x'.\n  \
             More detail.\n\
             error TS5023: Unknown compiler option 'y'.\n",
            &scripts,
        );
        assert_eq!(errors.len(), 3);
        assert_eq!(errors[0].file, "themes/t/assets/js/main.ts");
        assert_eq!(errors[0].position, Some((4, 7)));
        assert_eq!(
            errors[0].message,
            "Type 'number' is not assignable to type 'string'. (TS2322)"
        );
        assert_eq!(errors[1].file, "src/js/other.ts");
        assert!(
            errors[1].message.ends_with("(TS2304)\nMore detail."),
            "{}",
            errors[1].message
        );
        assert_eq!(errors[2].file, "tsconfig.json");
        assert_eq!(errors[2].position, None);
    }
}
