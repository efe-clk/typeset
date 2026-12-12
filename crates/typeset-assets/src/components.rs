//! Components in a language of their framework: `.vue` and `.svelte` files,
//! Svelte's `.svelte.ts` modules and Solid's JSX.
//!
//! Only the framework's own compiler understands them. It comes from the
//! site's npm packages and runs in the JavaScript runtime of the system
//! (Node.js, Bun or Deno), as a separate process: never inside typeset
//! (`js/compile.mjs`). The process starts with the first such file the
//! bundler meets, and answers one file after the other.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};

use rolldown::plugin::{
    HookLoadArgs, HookLoadOutput, HookLoadReturn, HookResolveIdArgs, HookResolveIdOutput,
    HookResolveIdReturn, HookUsage, Plugin, PluginContext, SharedLoadPluginContext,
};
use rolldown_common::ModuleType;
use serde_json::{Value, json};

use crate::AssetError;
use crate::frameworks;
use crate::scripts::normalize;

/// The process's program.
const PROGRAM: &str = include_str!("js/compile.mjs");

/// The module that makes a script of a component: `\0typeset/component/`
/// and the component's logical path.
pub(crate) const ENTRY: &str = "\0typeset/component/";

/// The module that gives the page a component's styles. Not a `<style>`
/// element: strict content security policies do not allow one.
const STYLE: &str = "\0typeset/style";
const STYLE_CODE: &str = r#"// By component, on the document: `typeset dev` replaces them in place.
const sheets = (document[Symbol.for("typeset.styles")] ??= new Map());
export const style = (id, css) => {
  let sheet = sheets.get(id);
  if (!sheet) {
    sheet = new CSSStyleSheet();
    sheets.set(id, sheet);
    document.adoptedStyleSheets.push(sheet);
  }
  sheet.replaceSync(css);
};
"#;

/// Whether a file is a component with a file format of its own.
pub(crate) fn is_component(logical: &str) -> bool {
    framework(logical).is_some()
}

/// The framework of a component's file: `vue` or `svelte`.
pub(crate) fn framework(logical: &str) -> Option<&'static str> {
    let logical = logical.to_ascii_lowercase();
    ["vue", "svelte"].into_iter().find(|name| {
        logical
            .strip_suffix(name)
            .is_some_and(|stem| stem.ends_with('.'))
    })
}

/// The problems of the components: errors, then warnings.
#[derive(Debug, Default)]
pub(crate) struct Problems {
    pub errors: Vec<AssetError>,
    pub warnings: Vec<AssetError>,
    /// The process could not be started or stopped: not the files' fault.
    pub transient: bool,
}

/// Compiles components for the bundler.
#[derive(Debug)]
pub(crate) struct Components {
    /// `<work>`, absolute, with `src/` and `out/`.
    pub work: PathBuf,
    /// The site root, where the packages are.
    pub root: PathBuf,
    /// The site-relative path of each logical path.
    pub shown: BTreeMap<String, String>,
    /// The `.tsx` files with Solid's JSX, by logical path.
    pub solid: BTreeSet<String>,
    /// The JavaScript runtime's program, with the arguments before the
    /// module; empty if there is none.
    pub runtime: Vec<OsString>,
    pub development: bool,
    pub minify: bool,
    /// The URL of each other asset, by logical path, for `url()` in styles.
    pub urls: BTreeMap<String, String>,
    pub process: Mutex<Option<Process>>,
    pub problems: Arc<Mutex<Problems>>,
}

/// The running compilers.
#[derive(Debug)]
pub(crate) struct Process {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
}

impl Drop for Process {
    fn drop(&mut self) {
        // The program ends with its input.
        drop(self.input.take());
        let _ = self.child.wait();
    }
}

/// One file to compile.
struct Job {
    /// The compiler in `js/compile.mjs`.
    kind: &'static str,
    /// The file as its author knows it, for messages and source maps.
    source: PathBuf,
    /// The text to compile.
    text: PathBuf,
    /// The logical path, if it is the site's.
    logical: Option<String>,
}

impl Components {
    /// What to compile for the module `id`, if anything.
    fn job(&self, id: &str) -> Option<Job> {
        let path = PathBuf::from(id);
        let logical = path
            .strip_prefix(self.work.join("out"))
            .ok()
            .map(|path| path.to_string_lossy().replace('\\', "/"));
        let component = match framework(id) {
            Some("vue") => Some("vue"),
            Some(_) => Some("svelte"),
            None if id.ends_with(".svelte.js") => Some("svelte-module"),
            None => None,
        };
        let src = self.work.join("src");
        if let Some(kind) = component {
            let source = match &logical {
                // `tsc` compiled it from this one.
                Some(logical) if kind == "svelte-module" => src.join(logical).with_extension("ts"),
                Some(logical) => src.join(logical),
                None => path.clone(),
            };
            return Some(Job {
                kind,
                source,
                text: path,
                logical,
            });
        }
        let logical = Path::new(&logical?).with_extension("tsx");
        let logical = logical.to_string_lossy().into_owned();
        self.solid.contains(&logical).then(|| Job {
            kind: if frameworks::solid_2(&self.root) {
                "solid"
            } else {
                "solid-babel"
            },
            source: src.join(&logical),
            text: src.join(&logical),
            logical: Some(logical),
        })
    }

    /// The path of a job's file for messages.
    fn shown(&self, job: &Job) -> String {
        let logical = job
            .source
            .strip_prefix(self.work.join("src"))
            .ok()
            .and_then(Path::to_str);
        match logical.and_then(|logical| self.shown.get(logical)) {
            Some(shown) => shown.clone(),
            None => job
                .source
                .strip_prefix(&self.root)
                .unwrap_or(&job.source)
                .display()
                .to_string(),
        }
    }

    /// Keeps an error for the report; the bundler only has to stop.
    fn fail(&self, job: &Job, position: Option<(u32, u32)>, message: String) -> anyhow::Error {
        let error = AssetError {
            file: self.shown(job),
            position,
            message,
        };
        let text = error.to_string();
        self.problems().errors.push(error);
        anyhow::anyhow!(text)
    }

    fn problems(&self) -> std::sync::MutexGuard<'_, Problems> {
        self.problems.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn compile(&self, job: &Job) -> anyhow::Result<HookLoadOutput> {
        if let Err(message) = frameworks::compiler_installed(&self.root, job.kind) {
            return Err(self.fail(job, None, message));
        }
        let text = fs::read_to_string(&job.text)
            .map_err(|err| self.fail(job, None, format!("cannot read the file: {err}")))?;
        // The same on every computer: class names are made of it.
        let name = job.logical.clone().unwrap_or_else(|| self.shown(job));
        let id = &blake3::hash(name.as_bytes()).to_hex()[..8];
        let answer = self
            .ask(&json!({
                "kind": job.kind,
                "source": text,
                "filename": job.source,
                "id": id,
                "dev": self.development,
            }))
            .map_err(|message| {
                self.problems().transient = true;
                self.fail(job, None, message)
            })?;
        let problem = |value: &Value| {
            let number = |key: &str| value[key].as_u64().and_then(|n| u32::try_from(n).ok());
            (
                number("line").map(|line| (line, number("column").unwrap_or(1))),
                value["message"].as_str().unwrap_or_default().to_owned(),
            )
        };
        if answer.get("error").is_some() {
            let (position, message) = problem(&answer["error"]);
            return Err(self.fail(job, position, message));
        }
        if job.logical.is_some() {
            let warnings = answer["warnings"].as_array().into_iter().flatten();
            let warnings: Vec<AssetError> = warnings
                .map(|warning| {
                    let (position, message) = problem(warning);
                    AssetError {
                        file: self.shown(job),
                        position,
                        message,
                    }
                })
                .collect();
            self.problems().warnings.extend(warnings);
        }
        let mut code = answer["code"].as_str().unwrap_or_default().to_owned();
        let css = answer["css"].as_str().unwrap_or_default();
        // In development also without styles: the component may have had some.
        let component = matches!(job.kind, "vue" | "svelte");
        if !css.trim().is_empty() || (component && self.development) {
            let css = crate::component_css(css, job.logical.as_deref(), &self.urls, self.minify)
                .map_err(|message| self.fail(job, None, message))?;
            // At the end, so the source map stays right; imports are hoisted.
            code += &format!(
                "\nimport {{ style as __typesetStyle }} from {};\n__typesetStyle({}, {});\n",
                Value::from(STYLE),
                Value::from(id),
                Value::from(css)
            );
        }
        let map = match &answer["map"] {
            // Its source is JavaScript `tsc` wrote, with a map of its own.
            _ if job.text != job.source && job.kind == "svelte-module" => None,
            Value::Null => None,
            map => {
                let map = map.to_string();
                let mut map = oxc_sourcemap::SourceMap::from_json_string(&map)?.into_owned();
                map.set_sources(vec![job.source.to_string_lossy().into_owned()]);
                Some(map)
            }
        };
        Ok(HookLoadOutput {
            code: code.into(),
            map,
            module_type: Some(if answer["typescript"] == true {
                ModuleType::Ts
            } else {
                ModuleType::Js
            }),
            ..HookLoadOutput::default()
        })
    }

    /// Sends a request to the process (started if need be) and reads its
    /// answer.
    fn ask(&self, request: &Value) -> Result<Value, String> {
        let mut process = self.process.lock().unwrap_or_else(PoisonError::into_inner);
        if process.is_none() {
            *process = Some(self.start()?);
        }
        let running = process.as_mut().expect("just started");
        let mut answer = String::new();
        let sent = running
            .input
            .as_mut()
            .map(|input| writeln!(input, "{request}").and_then(|()| input.flush()));
        let read = running.output.read_line(&mut answer);
        if !matches!(sent, Some(Ok(()))) || !matches!(read, Ok(1..)) {
            *process = None;
            let log = fs::read_to_string(self.log()).unwrap_or_default();
            return Err(format!("the compiler stopped unexpectedly: {}", log.trim()));
        }
        serde_json::from_str(&answer)
            .map_err(|err| format!("the compiler gave an answer typeset cannot read: {err}"))
    }

    fn log(&self) -> PathBuf {
        self.work.join("compile.log")
    }

    fn start(&self) -> Result<Process, String> {
        let Some((program, args)) = self.runtime.split_first() else {
            return Err(
                "compiling it needs a JavaScript runtime (Node.js, Bun or Deno, see `[hooks] \
                 runtime`), and there is none in `PATH`"
                    .into(),
            );
        };
        let shown = Path::new(program).display();
        let fail = |err: std::io::Error| format!("cannot run `{shown}`: {err}");
        // In the working folder: Node.js looks for packages upwards from it.
        let module = self.work.join("compile.mjs");
        fs::write(&module, PROGRAM).map_err(fail)?;
        let mut child = Command::new(program)
            .args(args)
            .arg(&module)
            .current_dir(&self.work)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(fs::File::create(self.log()).map_err(fail)?)
            .spawn()
            .map_err(fail)?;
        let input = child.stdin.take();
        let output = child.stdout.take().expect("piped");
        Ok(Process {
            child,
            input,
            output: BufReader::new(output),
        })
    }
}

impl Plugin for Components {
    fn name(&self) -> Cow<'static, str> {
        Cow::Borrowed("typeset:components")
    }

    fn register_hook_usage(&self) -> HookUsage {
        HookUsage::ResolveId | HookUsage::Load
    }

    async fn resolve_id(
        &self,
        _ctx: &PluginContext,
        args: &HookResolveIdArgs<'_>,
    ) -> HookResolveIdReturn {
        let specifier = args.specifier;
        if specifier == STYLE || specifier.starts_with(ENTRY) {
            return Ok(Some(HookResolveIdOutput::from_id(specifier)));
        }
        // These files did not go through `tsc`, which names the compiled file
        // in imports: `./data.ts` → `./data.js`.
        let Some(importer) = args.importer.filter(|_| specifier.starts_with('.')) else {
            return Ok(None);
        };
        if self.job(importer).is_none() {
            return Ok(None);
        }
        let compiled = crate::scripts::compiled_name(specifier);
        let dir = Path::new(importer).parent().unwrap_or(Path::new(""));
        let path = normalize(&dir.join(&compiled));
        Ok((compiled != specifier && path.is_file())
            .then(|| HookResolveIdOutput::from_id(path.to_string_lossy().into_owned())))
    }

    async fn load(&self, _ctx: SharedLoadPluginContext, args: &HookLoadArgs<'_>) -> HookLoadReturn {
        if args.id == STYLE {
            return Ok(Some(HookLoadOutput {
                code: STYLE_CODE.into(),
                ..HookLoadOutput::default()
            }));
        }
        if let Some(logical) = args.id.strip_prefix(ENTRY) {
            let file = self.work.join("out").join(logical);
            let code = format!(
                "import component from {};\nimport {{ mount }} from \"{}{}\";\n\
                 export default mount(component);\n",
                Value::from(file.to_string_lossy()),
                frameworks::PREFIX,
                framework(logical).unwrap_or_default(),
            );
            return Ok(Some(HookLoadOutput {
                code: code.into(),
                ..HookLoadOutput::default()
            }));
        }
        match self.job(args.id) {
            Some(job) => self.compile(&job).map(Some),
            None => Ok(None),
        }
    }
}
