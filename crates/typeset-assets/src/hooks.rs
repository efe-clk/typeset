//! TypeScript build hooks (KR-14): a `.ts` hook is bundled by `rolldown`
//! into one JavaScript module and its types are checked by `tsc`; a
//! JavaScript runtime installed on the system (Node.js, Bun or Deno) runs
//! the result, as a separate process.
//!
//! - The hook and the files it imports by a relative path are bundled into
//!   one file; npm packages and the runtime's own modules (`node:fs`) stay
//!   imports, found by the runtime from the site's `node_modules/`.
//! - `import { write } from "typeset/hooks"` gives the hook a small helper
//!   module ([`HOOKS_MODULE`]), the same on every runtime.
//! - Types are checked with options of typeset's own: a hook runs outside
//!   the browser, so the site's `tsconfig.json` is not for it. The types of
//!   Node.js (`@types/node`) and Bun (`@types/bun`) are used when the site
//!   installed them. A check that passed is remembered.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

use rolldown::plugin::{
    HookLoadArgs, HookLoadOutput, HookLoadReturn, HookResolveIdArgs, HookResolveIdOutput,
    HookResolveIdReturn, HookUsage, Plugin, PluginContext, Pluginable, SharedLoadPluginContext,
};
use rolldown::{Bundler, BundlerOptions, OutputFormat, Platform};
use rolldown_common::{Output, ResolvedExternal};

use crate::scripts::{LOCKFILES, diagnostics_by, normalize};
use crate::{AssetError, TypeCheck};

/// The name hooks import the helpers by.
pub const HOOKS_MODULE_NAME: &str = "typeset/hooks";

/// The file the types of [`HOOKS_MODULE_NAME`] are written to, in the
/// hooks' folder of `.typeset/`, for editors.
pub const HOOKS_TYPES_FILE: &str = "typeset-hooks.d.ts";

/// What hooks get from `typeset/hooks`. Only `node:` modules, which Node.js,
/// Bun and Deno all have.
const HOOKS_MODULE: &str = r#"import { mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, isAbsolute, join, normalize, sep } from "node:path";
import process from "node:process";

const variable = (name) => process.env[name] ?? "";

export const root = variable("TYPESET_ROOT");
export const outDir = variable("TYPESET_OUT");
export const distDir = process.env.TYPESET_DIST ?? null;
export const baseUrl = variable("TYPESET_BASE_URL");
export const env = variable("TYPESET_ENV");
export const dev = variable("TYPESET_DEV") === "1";

function inside(path) {
  const relative = normalize(path);
  if (isAbsolute(relative) || relative === ".." || relative.startsWith(".." + sep)) {
    throw new Error(`typeset/hooks: \`${path}\` is not a path inside the site`);
  }
  return relative;
}

export function changed() {
  const file = process.env.TYPESET_CHANGED;
  if (!file) return null;
  return readFileSync(file, "utf8").split("\n").filter((line) => line !== "");
}

export function write(path, data) {
  const target = join(outDir, inside(path));
  mkdirSync(dirname(target), { recursive: true });
  const bytes =
    typeof data === "string" || data instanceof Uint8Array
      ? data
      : JSON.stringify(data, null, 2) + "\n";
  writeFileSync(target, bytes);
}

function needDist(name) {
  if (distDir === null) {
    throw new Error(`typeset/hooks: \`${name}\` works only in post_build hooks`);
  }
  return distDir;
}

export function distFiles() {
  const dist = needDist("distFiles");
  return readdirSync(dist, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => join(entry.parentPath ?? entry.path, entry.name).slice(dist.length + 1).split(sep).join("/"))
    .sort();
}

export function readDist(path) {
  return readFileSync(join(needDist("readDist"), inside(path)), "utf8");
}
"#;

/// The types of [`HOOKS_MODULE`].
pub const HOOKS_TYPES: &str = r#"// What typeset gives build hooks: `import { write } from "typeset/hooks"`.
// typeset writes this file; do not change it.
declare module "typeset/hooks" {
  /** The site folder (`TYPESET_ROOT`). */
  export const root: string;
  /** The folder whose files are added to the site (`TYPESET_OUT`). */
  export const outDir: string;
  /** The built site, in `post_build` hooks; `null` in `pre_build` (`TYPESET_DIST`). */
  export const distDir: string | null;
  /** The address the site is published at (`TYPESET_BASE_URL`). */
  export const baseUrl: string;
  /** The profile: `production`, `development`… (`TYPESET_ENV`). */
  export const env: string;
  /** Whether `typeset dev` runs the hook (`TYPESET_DEV`). */
  export const dev: boolean;
  /**
   * The files changed since the last build of `typeset dev`, relative to
   * the site (`content/index.typ`); `null` for a full build.
   */
  export function changed(): string[] | null;
  /**
   * Adds a file to the site: `write("stats.json", { pages: 3 })` →
   * `dist/stats.json`. A string or bytes are written as they are, any other
   * value as JSON.
   */
  export function write(path: string, data: string | Uint8Array | unknown): void;
  /** Every file of the built site, with `/`: `["index.html", "blog/index.html"]`. Only in `post_build`. */
  export function distFiles(): string[];
  /** A file of the built site, as text. Only in `post_build`. */
  export function readDist(path: string): string;
}
"#;

/// The id of the helper module in the bundle.
const HOOKS_MODULE_ID: &str = "\0typeset-hooks";

/// A TypeScript hook to compile.
pub struct Hook<'a> {
    /// The site root, absolute.
    pub root: &'a Path,
    /// The hook, relative to the root: `hooks/stats.ts`.
    pub file: &'a str,
    /// Where compiled hooks are kept, absolute (`.typeset/cache/hooks`).
    pub cache: &'a Path,
    pub type_check: TypeCheck,
    /// Whether TypeScript may be downloaded.
    pub online: bool,
}

/// A compiled hook.
#[derive(Debug)]
pub struct Compiled {
    /// The JavaScript module to run.
    pub module: PathBuf,
    /// Type errors, in [`TypeCheck::Warnings`].
    pub warnings: Vec<AssetError>,
}

/// Bundles `hook` and checks its types.
pub fn compile(hook: &Hook<'_>) -> Result<Compiled, Vec<AssetError>> {
    let fail = |message: String| {
        vec![AssetError {
            file: hook.file.to_owned(),
            position: None,
            message,
        }]
    };
    let entry = hook.root.join(hook.file);
    if !entry.is_file() {
        return Err(fail("the hook does not exist".into()));
    }
    let (code, modules) = bundle(hook.root, &entry).map_err(fail)?;
    let module = hook.cache.join(compiled_name(hook.file));
    let written = module
        .parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::write(&module, code));
    if let Err(err) = written {
        return Err(fail(format!("cannot write `{}`: {err}", module.display())));
    }
    let _ = fs::write(hook.cache.join(HOOKS_TYPES_FILE), HOOKS_TYPES);
    let warnings = match hook.type_check {
        TypeCheck::Off => Vec::new(),
        mode => match check(hook, &modules) {
            Ok(()) => Vec::new(),
            Err(errors) if mode == TypeCheck::Warnings && !errors.is_empty() => errors,
            Err(errors) => return Err(errors),
        },
    };
    Ok(Compiled { module, warnings })
}

/// `hooks/stats.ts` → `hooks/stats.mjs`.
fn compiled_name(file: &str) -> String {
    let stem = [".mts", ".ts"]
        .iter()
        .find_map(|extension| file.strip_suffix(extension))
        .unwrap_or(file);
    format!("{stem}.mjs")
}

/// The hook and its local modules as one JavaScript module, and the files
/// it was made from.
fn bundle(root: &Path, entry: &Path) -> Result<(String, Vec<PathBuf>), String> {
    let root = root.to_owned();
    let entry = entry.to_owned();
    // rolldown is asynchronous: its own runtime, on its own thread.
    let run = std::thread::spawn(move || {
        typeset_html::guard::catch("while bundling a hook", || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|err| format!("cannot start the bundler: {err}"))?;
            runtime.block_on(generate(&root, &entry))
        })
        .unwrap_or_else(|crash| Err(format!("{crash}; {}", typeset_html::guard::REPORT)))
    });
    run.join()
        .unwrap_or_else(|_| Err("the bundler stopped unexpectedly; please report this".into()))
}

async fn generate(root: &Path, entry: &Path) -> Result<(String, Vec<PathBuf>), String> {
    let mut bundler = Bundler::with_plugins(
        BundlerOptions {
            input: Some(vec![rolldown::InputItem {
                name: Some("hook".into()),
                import: entry.to_string_lossy().into_owned(),
            }]),
            cwd: Some(root.to_owned()),
            platform: Some(Platform::Node),
            format: Some(OutputFormat::Esm),
            // One file: `import()` of a local module is put into it.
            code_splitting: Some(rolldown_common::CodeSplittingMode::Bool(false)),
            ..BundlerOptions::default()
        },
        vec![Arc::new(Pluginable::new(HooksModule))],
    )
    .map_err(|err| format!("{err}"))?;
    let output = bundler.generate().await.map_err(|err| {
        format!("{err}")
            .replace(&format!("{}/", root.display()), "")
            .trim()
            .to_owned()
    })?;
    let mut code = None;
    let mut modules = Vec::new();
    for asset in output.assets {
        if let Output::Chunk(chunk) = asset {
            modules.extend(
                chunk
                    .module_ids
                    .iter()
                    .map(|id| PathBuf::from(id.to_string()))
                    .filter(|path| path.is_absolute()),
            );
            if chunk.is_entry {
                code = Some(chunk.code.clone());
            }
        }
    }
    let code = code.ok_or("the bundler wrote nothing")?;
    modules.sort();
    Ok((code, modules))
}

/// Gives hooks `typeset/hooks` and leaves npm packages and the runtime's
/// modules to the runtime.
#[derive(Debug)]
struct HooksModule;

impl Plugin for HooksModule {
    fn name(&self) -> Cow<'static, str> {
        Cow::Borrowed("typeset:hooks")
    }

    fn register_hook_usage(&self) -> HookUsage {
        HookUsage::ResolveId | HookUsage::Load
    }

    async fn resolve_id(
        &self,
        _ctx: &PluginContext,
        args: &HookResolveIdArgs<'_>,
    ) -> HookResolveIdReturn {
        if args.specifier == HOOKS_MODULE_NAME {
            return Ok(Some(HookResolveIdOutput::from_id(HOOKS_MODULE_ID)));
        }
        let bare = !args.specifier.starts_with(['.', '/', '\0']);
        Ok(
            (bare && args.importer.is_some()).then(|| HookResolveIdOutput {
                external: Some(ResolvedExternal::Bool(true)),
                ..HookResolveIdOutput::from_id(args.specifier)
            }),
        )
    }

    async fn load(&self, _ctx: SharedLoadPluginContext, args: &HookLoadArgs<'_>) -> HookLoadReturn {
        Ok((args.id == HOOKS_MODULE_ID).then(|| HookLoadOutput {
            code: HOOKS_MODULE.into(),
            ..HookLoadOutput::default()
        }))
    }
}

/// The checks that passed, by hook: the hash of what was checked.
static CHECKED: Mutex<BTreeMap<PathBuf, blake3::Hash>> = Mutex::new(BTreeMap::new());

/// Checks the types of the hook with `tsc`.
fn check(hook: &Hook<'_>, modules: &[PathBuf]) -> Result<(), Vec<AssetError>> {
    let fail = |message: String| {
        vec![AssetError {
            file: hook.file.to_owned(),
            position: None,
            message,
        }]
    };
    let work = hook.cache.join("check").join(compiled_name(hook.file));
    let mut types = Vec::new();
    for (package, name) in [("@types/node", "node"), ("@types/bun", "bun")] {
        if hook.root.join("node_modules").join(package).is_dir() {
            types.push(format!("{name:?}"));
        }
    }
    let config = format!(
        r#"{{
  "compilerOptions": {{
    "target": "es2022",
    "lib": ["es2023"],
    "module": "esnext",
    "moduleResolution": "bundler",
    "resolveJsonModule": true,
    "allowImportingTsExtensions": true,
    "noEmit": true,
    "strict": true,
    "skipLibCheck": true,
    "forceConsistentCasingInFileNames": true,
    "types": [{}]
  }},
  "files": [{:?}, {:?}]
}}
"#,
        types.join(", "),
        hook.root.join(hook.file).to_string_lossy(),
        work.join(HOOKS_TYPES_FILE).to_string_lossy(),
    );

    let mut hasher = blake3::Hasher::new();
    let mut add = |bytes: &[u8]| {
        hasher.update(&(bytes.len() as u64).to_le_bytes());
        hasher.update(bytes);
    };
    add(env!("CARGO_PKG_VERSION").as_bytes());
    add(crate::typescript::VERSION.as_bytes());
    add(config.as_bytes());
    for module in modules {
        add(module.to_string_lossy().as_bytes());
        add(&fs::read(module).unwrap_or_default());
    }
    for lockfile in LOCKFILES {
        add(&fs::read(hook.root.join(lockfile)).unwrap_or_default());
    }
    let key = hasher.finalize();
    let passed = hook
        .cache
        .join("check")
        .join(format!("{}.ok", key.to_hex()));
    let checked = || {
        CHECKED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    };
    if checked().get(&work) == Some(&key) || passed.is_file() {
        return Ok(());
    }

    let tsc = crate::typescript::tsc(hook.online).map_err(fail)?;
    let staged = fs::create_dir_all(&work)
        .and_then(|()| fs::write(work.join("tsconfig.json"), &config))
        .and_then(|()| fs::write(work.join(HOOKS_TYPES_FILE), HOOKS_TYPES));
    if let Err(err) = staged {
        return Err(fail(format!("cannot prepare `{}`: {err}", work.display())));
    }
    let output = Command::new(&tsc)
        .args(["-p", "tsconfig.json", "--pretty", "false"])
        .current_dir(&work)
        .output()
        .map_err(|err| fail(format!("cannot run `{}`: {err}", tsc.display())))?;
    let shown = |file: &str| {
        let path = normalize(&work.join(file));
        path.strip_prefix(hook.root)
            .map_or(path.clone(), Path::to_owned)
            .to_string_lossy()
            .replace('\\', "/")
    };
    let errors = diagnostics_by(&String::from_utf8_lossy(&output.stdout), &shown);
    if !errors.is_empty() {
        return Err(errors);
    }
    if !output.status.success() {
        return Err(fail(format!(
            "TypeScript failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    checked().insert(work, key);
    let _ = fs::write(passed, "");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiled_names() {
        assert_eq!(compiled_name("hooks/stats.ts"), "hooks/stats.mjs");
        assert_eq!(compiled_name("hooks/a.b.mts"), "hooks/a.b.mjs");
    }

    #[test]
    fn local_modules_are_bundled_and_packages_left_to_the_runtime() {
        let temporary = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
        let dir = temporary.path();
        fs::create_dir_all(dir.join("hooks")).unwrap();
        fs::write(
            dir.join("hooks/stats.ts"),
            "import { readFileSync } from \"node:fs\";\n\
             import lodash from \"lodash\";\n\
             import { write } from \"typeset/hooks\";\n\
             import { twice } from \"./lib.ts\";\n\
             enum Kind { A = 1 }\n\
             write(\"x.json\", { n: twice(Kind.A), f: typeof readFileSync, l: typeof lodash });\n",
        )
        .unwrap();
        fs::write(
            dir.join("hooks/lib.ts"),
            "export const twice = (n: number): number => n * 2;\n",
        )
        .unwrap();
        let (code, modules) = bundle(dir, &dir.join("hooks/stats.ts")).unwrap();
        assert!(code.contains("from \"node:fs\""), "{code}");
        assert!(code.contains("from \"lodash\""), "{code}");
        assert!(code.contains("n * 2"), "{code}");
        assert!(code.contains("TYPESET_OUT"), "{code}");
        assert!(!code.contains(": number"), "{code}");
        assert_eq!(
            modules,
            vec![dir.join("hooks/lib.ts"), dir.join("hooks/stats.ts")]
        );
    }
}
