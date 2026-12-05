//! TypeScript in the assets (KR-13): TypeScript's own `tsc` checks and
//! compiles, `rolldown` bundles and minifies.
//!
//! Every `.ts` file of the asset folders (after a site's files replaced its
//! theme's) is written to `<work>/src/` at its logical path, with a
//! `tsconfig.json` beside it. `tsc` writes JavaScript to `<work>/out/`;
//! each entry (a `.ts` file whose name does not start with `_` and that is
//! not a `.d.ts`) is then bundled with everything it imports into one file.
//! Only TypeScript is compiled, on purpose: a `.js` file in the assets is
//! published as it is, like any other file.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use rolldown::{
    Bundler, BundlerOptions, CodeSplittingMode, OutputFormat, Platform, RawMinifyOptions,
};
use rolldown_common::Output;

use crate::AssetError;

/// One TypeScript file of the assets.
pub(crate) struct Script<'a> {
    /// The logical path: `js/main.ts`.
    pub logical: &'a str,
    /// Relative to the site root, for messages: `assets/js/main.ts`.
    pub shown: &'a str,
    pub data: &'a [u8],
}

/// The compiler options. tfw's choices; reading the site's own
/// `tsconfig.json` comes later (PLAN 9.4).
const TSCONFIG: &str = r#"{
  "compilerOptions": {
    "target": "es2022",
    "lib": ["es2023", "dom", "dom.iterable"],
    "module": "esnext",
    "moduleResolution": "bundler",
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

/// Compiles the scripts in the folder `work` (absolute; emptied first).
/// Returns the bundled JavaScript of each entry, by logical path, and every
/// problem found.
pub(crate) fn compile(
    work: &Path,
    scripts: &[Script<'_>],
    minify: bool,
    tsc: impl FnOnce() -> Result<PathBuf, String>,
) -> (Vec<(String, String)>, Vec<AssetError>) {
    // Problems of the whole run are shown at the first entry.
    let first = scripts
        .iter()
        .find(|script| is_entry(script.logical))
        .map_or("", |script| script.shown);
    let fail = |message: String| AssetError {
        file: first.to_owned(),
        position: None,
        message,
    };
    let tsc = match tsc() {
        Ok(tsc) => tsc,
        Err(message) => return (Vec::new(), vec![fail(message)]),
    };
    if let Err(err) = stage(work, scripts) {
        return (
            Vec::new(),
            vec![fail(format!(
                "cannot prepare `{}` for TypeScript: {err}",
                work.display()
            ))],
        );
    }

    let output = match Command::new(&tsc)
        .args(["-p", "tsconfig.json", "--pretty", "false"])
        .current_dir(work)
        .output()
    {
        Ok(output) => output,
        Err(err) => {
            return (
                Vec::new(),
                vec![fail(format!("cannot run `{}`: {err}", tsc.display()))],
            );
        }
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let errors = diagnostics(&text, scripts);
    if !errors.is_empty() {
        return (Vec::new(), errors);
    }
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return (
            Vec::new(),
            vec![fail(format!(
                "TypeScript failed ({}): {}{}",
                output.status,
                text.trim(),
                stderr.trim()
            ))],
        );
    }

    let entries: Vec<&Script<'_>> = scripts.iter().filter(|s| is_entry(s.logical)).collect();
    bundle(work, &entries, minify)
}

/// Whether a TypeScript file is published as its own script.
pub(crate) fn is_entry(logical: &str) -> bool {
    let name = logical.rsplit('/').next().unwrap_or(logical);
    !name.starts_with('_') && !name.to_ascii_lowercase().ends_with(".d.ts")
}

/// Writes the scripts and the `tsconfig.json` into `work`.
fn stage(work: &Path, scripts: &[Script<'_>]) -> std::io::Result<()> {
    for dir in ["src", "out"] {
        match fs::remove_dir_all(work.join(dir)) {
            Err(err) if err.kind() != std::io::ErrorKind::NotFound => return Err(err),
            _ => {}
        }
    }
    for script in scripts {
        let path = work.join("src").join(script.logical);
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(path, script.data)?;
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

/// Bundles each entry from `tsc`'s output.
fn bundle(
    work: &Path,
    entries: &[&Script<'_>],
    minify: bool,
) -> (Vec<(String, String)>, Vec<AssetError>) {
    let jobs: Vec<(String, String, String)> = entries
        .iter()
        .map(|script| {
            let stem = script.logical.strip_suffix(".ts").unwrap_or(script.logical);
            (
                script.logical.to_owned(),
                script.shown.to_owned(),
                format!("./out/{stem}.js"),
            )
        })
        .collect();
    let work = work.to_owned();
    // rolldown is asynchronous: its own runtime, on its own thread, so this
    // also works when called from within one (`tfw dev`).
    let run = std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|err| err.to_string())?;
        Ok::<_, String>(runtime.block_on(async {
            let mut results = Vec::new();
            for (logical, shown, input) in jobs {
                results.push((logical, shown, bundle_one(&work, input, minify).await));
            }
            results
        }))
    });
    let results = match run.join() {
        Ok(Ok(results)) => results,
        Ok(Err(message)) => {
            return (
                Vec::new(),
                vec![AssetError {
                    file: entries
                        .first()
                        .map_or_else(String::new, |s| s.shown.to_owned()),
                    position: None,
                    message: format!("cannot start the bundler: {message}"),
                }],
            );
        }
        Err(_) => {
            return (
                Vec::new(),
                vec![AssetError {
                    file: entries
                        .first()
                        .map_or_else(String::new, |s| s.shown.to_owned()),
                    position: None,
                    message: "the bundler stopped unexpectedly; please report this".into(),
                }],
            );
        }
    };

    let mut bundled = Vec::new();
    let mut errors = Vec::new();
    for (logical, shown, result) in results {
        match result {
            Ok(code) => bundled.push((logical, code)),
            Err(message) => errors.push(AssetError {
                file: shown,
                position: None,
                message,
            }),
        }
    }
    (bundled, errors)
}

/// Bundles one compiled entry into a single ES module.
async fn bundle_one(work: &Path, input: String, minify: bool) -> Result<String, String> {
    let mut bundler = Bundler::new(BundlerOptions {
        input: Some(vec![input.into()]),
        cwd: Some(work.to_owned()),
        platform: Some(Platform::Browser),
        format: Some(OutputFormat::Esm),
        minify: Some(RawMinifyOptions::Bool(minify)),
        // One file per entry for now; shared chunks come with PLAN 9.3.
        code_splitting: Some(CodeSplittingMode::Bool(false)),
        ..BundlerOptions::default()
    })
    .map_err(|err| format!("{err:?}"))?;
    let output = bundler.generate().await.map_err(|err| format!("{err:?}"))?;
    let mut chunks = output.assets.into_iter().filter_map(|asset| match asset {
        Output::Chunk(chunk) => Some(chunk),
        Output::Asset(_) => None,
    });
    match (chunks.next(), chunks.next()) {
        (Some(chunk), None) => Ok(chunk.code.clone()),
        _ => Err("the bundler wrote more than one file".into()),
    }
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
