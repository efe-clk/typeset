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
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use rolldown::plugin::{
    HookTransformArgs, HookTransformOutput, HookTransformReturn, HookUsage, Plugin, Pluginable,
    SharedTransformPluginContext,
};
use rolldown::{
    Bundler, BundlerOptions, ChunkFilenamesOutputOption, ExperimentalOptions, HashCharacters,
    OutputFormat, Platform, RawMinifyOptions,
};
use rolldown_common::{AssetFilenamesOutputOption, EmittedChunk, ModuleType, Output};

use crate::AssetError;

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
#[derive(Debug, Default)]
pub(crate) struct Compiled {
    pub entries: Vec<Entry>,
    /// Shared and lazily loaded parts, workers, files found by `new URL`.
    pub parts: Vec<(String, Vec<u8>)>,
}

/// One entry, published as its own script.
#[derive(Debug)]
pub(crate) struct Entry {
    /// `js/main.ts`.
    pub logical: String,
    pub path: String,
    pub code: Vec<u8>,
    /// The parts it imports before it runs, directly or not, to preload.
    pub imports: Vec<String>,
}

/// The compiler options. tfw's choices; reading the site's own
/// `tsconfig.json` comes later (PLAN 9.4).
const TSCONFIG: &str = r#"{
  "compilerOptions": {
    "target": "es2022",
    "lib": ["es2023", "dom", "dom.iterable"],
    "module": "esnext",
    "moduleResolution": "bundler",
    "resolveJsonModule": true,
    "rewriteRelativeImportExtensions": true,
    "strict": true,
    "skipLibCheck": true,
    "forceConsistentCasingInFileNames": true,
    "types": [],
    "newLine": "lf",
    "rootDir": "src",
    "outDir": "out"
  },
  "include": ["src"]
}
"#;

/// Where shared parts and other files go, under the assets.
const PARTS_DIR: &str = "chunks";

/// Compiles the scripts in the folder `work` (absolute; emptied first).
/// Returns what they became and every problem found.
pub(crate) fn compile(
    work: &Path,
    scripts: &[Script<'_>],
    minify: bool,
    tsc: impl FnOnce() -> Result<PathBuf, String>,
) -> (Compiled, Vec<AssetError>) {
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
    if let Err(err) = stage(work, scripts) {
        return fail(format!(
            "cannot prepare `{}` for TypeScript: {err}",
            work.display()
        ));
    }

    let output = match Command::new(&tsc)
        .args(["-p", "tsconfig.json", "--pretty", "false"])
        .current_dir(work)
        .output()
    {
        Ok(output) => output,
        Err(err) => return fail(format!("cannot run `{}`: {err}", tsc.display())),
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let errors = diagnostics(&text, scripts);
    if !errors.is_empty() {
        return (Compiled::default(), errors);
    }
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return fail(format!(
            "TypeScript failed ({}): {}{}",
            output.status,
            text.trim(),
            stderr.trim()
        ));
    }

    let entries: Vec<&Script<'_>> = scripts.iter().filter(|s| is_entry(s.logical)).collect();
    match bundle(work, &entries, minify) {
        Ok(compiled) => (compiled, Vec::new()),
        Err(message) => fail(message),
    }
}

/// Whether a file is a TypeScript file published as its own script.
pub(crate) fn is_entry(logical: &str) -> bool {
    let name = logical
        .rsplit('/')
        .next()
        .unwrap_or(logical)
        .to_ascii_lowercase();
    name.ends_with(".ts") && !name.starts_with('_') && !name.ends_with(".d.ts")
}

/// Whether scripts may import a file that is not TypeScript.
pub(crate) fn is_script_data(logical: &str) -> bool {
    let logical = logical.to_ascii_lowercase();
    logical.ends_with(".json") || logical.ends_with(".wasm")
}

/// Writes the scripts and the `tsconfig.json` into `work`. Files that are
/// not TypeScript go to `out/` too, where the bundler finds them (`tsc`
/// writes imported JSON there again).
fn stage(work: &Path, scripts: &[Script<'_>]) -> std::io::Result<()> {
    for dir in ["src", "out"] {
        match fs::remove_dir_all(work.join(dir)) {
            Err(err) if err.kind() != std::io::ErrorKind::NotFound => return Err(err),
            _ => {}
        }
    }
    for script in scripts {
        let mut dirs = vec!["src"];
        if !script.logical.to_ascii_lowercase().ends_with(".ts") {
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
    fs::write(work.join("tsconfig.json"), TSCONFIG)
}

/// Reads `tsc`'s messages (`--pretty false`):
/// `src/js/main.ts(4,7): error TS2322: Type …`, continued on indented lines,
/// or `error TS5023: …` for the whole project.
fn diagnostics(text: &str, scripts: &[Script<'_>]) -> Vec<AssetError> {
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
                file: shown(file, scripts),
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

/// The logical path without `.ts`: `js/main`.
fn stem(logical: &str) -> &str {
    logical.strip_suffix(".ts").unwrap_or(logical)
}

/// Bundles the entries from `tsc`'s output, all in one run so that what
/// they share is published once.
fn bundle(work: &Path, entries: &[&Script<'_>], minify: bool) -> Result<Compiled, String> {
    let names: BTreeMap<String, String> = entries
        .iter()
        .map(|script| (stem(script.logical).to_owned(), script.logical.to_owned()))
        .collect();
    let work = work.to_owned();
    // rolldown is asynchronous: its own runtime, on its own thread, so this
    // also works when called from within one (`tfw dev`).
    let run = std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|err| format!("cannot start the bundler: {err}"))?;
        runtime.block_on(generate(&work, &names, minify))
    });
    run.join()
        .unwrap_or_else(|_| Err("the bundler stopped unexpectedly; please report this".into()))
}

async fn generate(
    work: &Path,
    names: &BTreeMap<String, String>,
    minify: bool,
) -> Result<Compiled, String> {
    let pattern = |pattern: &str| Some(ChunkFilenamesOutputOption::String(pattern.into()));
    let mut bundler = Bundler::with_plugins(
        BundlerOptions {
            input: Some(
                names
                    .keys()
                    .map(|stem| rolldown::InputItem {
                        name: Some(stem.clone()),
                        import: format!("./out/{stem}.js"),
                    })
                    .collect(),
            ),
            cwd: Some(work.to_owned()),
            platform: Some(Platform::Browser),
            format: Some(OutputFormat::Esm),
            minify: Some(RawMinifyOptions::Bool(minify)),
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
            ..BundlerOptions::default()
        },
        vec![Arc::new(Pluginable::new(Workers {
            out: work.join("out"),
        }))],
    )
    .map_err(|err| format!("{err:?}"))?;
    let output = bundler.generate().await.map_err(|err| format!("{err:?}"))?;

    let mut compiled = Compiled::default();
    let mut imports: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut entries = Vec::new();
    for asset in output.assets {
        match asset {
            Output::Chunk(chunk) => {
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
        Cow::Borrowed("tfw:workers")
    }

    fn register_hook_usage(&self) -> HookUsage {
        HookUsage::Transform
    }

    async fn transform(
        &self,
        ctx: SharedTransformPluginContext,
        args: &HookTransformArgs<'_>,
    ) -> HookTransformReturn {
        if !matches!(args.module_type, ModuleType::Js) || !args.code.contains("import.meta.url") {
            return Ok(None);
        }
        let urls = script_urls(args.code);
        if urls.is_empty() {
            return Ok(None);
        }
        let dir = Path::new(args.id).parent().unwrap_or(Path::new(""));
        let mut code = String::with_capacity(args.code.len());
        let mut last = 0;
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
            code.push_str(&args.code[last..span.0]);
            code.push_str(&format!("import.meta.ROLLUP_FILE_URL_{reference}"));
            last = span.1;
        }
        code.push_str(&args.code[last..]);
        Ok(Some(HookTransformOutput {
            code: Some(code),
            ..HookTransformOutput::default()
        }))
    }
}

/// `a/./b/../c` → `a/c`, without touching the file system.
fn normalize(path: &Path) -> PathBuf {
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

/// The string literals in `new URL("<relative>.ts", import.meta.url)`, with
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
        if relative && simple && specifier.to_ascii_lowercase().ends_with(".ts") {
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
