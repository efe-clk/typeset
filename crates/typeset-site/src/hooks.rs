//! Build hooks, `[hooks]` in `site.toml` (KR-11).
//!
//! A hook is a program the site runs before (`pre_build`) or after
//! (`post_build`) a build, as a separate process: no shell reads it and it
//! sees nothing of typeset but files and `TYPESET_*` variables. Hooks run
//! one after another, in the order they are written, in the site folder.
//! What a hook writes into its `TYPESET_OUT` folder becomes part of the
//! output; a `post_build` hook also finds the built site, as a copy, in
//! `TYPESET_DIST`.
//!
//! A hook whose program is a TypeScript file (`hooks/stats.ts`) is compiled
//! first ([`typeset_assets::hooks`]); it and a JavaScript file
//! (`hooks/a.mjs`) are run by Node.js, Bun or Deno (`[hooks] runtime`, KR-14).

use std::collections::{BTreeMap, HashMap};
use std::ffi::OsString;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant, SystemTime};

use rayon::prelude::*;

use typeset_typst::Diagnostic;

use crate::config::{Config, HookCommand, Runtime, Typecheck};
use crate::output::{Output, OutputFile};

/// The working folder of the hooks, relative to the site root.
pub const HOOKS_DIR: &str = ".typeset/hooks";

/// How many of the last lines of a failed hook's stderr are shown.
const STDERR_LINES: usize = 20;

/// How much of the end of a hook's stderr is kept, in bytes.
const STDERR_KEPT: usize = 64 * 1024;

/// How long to wait, after a hook ended, for its pipes to close.
const PIPE_GRACE: Duration = Duration::from_secs(1);

/// When a hook runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    PreBuild,
    PostBuild,
}

impl Stage {
    /// The name in `site.toml`.
    pub fn name(self) -> &'static str {
        match self {
            Self::PreBuild => "pre_build",
            Self::PostBuild => "post_build",
        }
    }
}

/// What a build tells its hooks.
#[derive(Debug, Clone)]
pub struct Context<'a> {
    /// The site folder.
    pub root: &'a Path,
    pub config: &'a Config,
    /// Building for `typeset dev`.
    pub dev: bool,
    /// Never download (TypeScript, for TypeScript hooks).
    pub offline: bool,
    /// The files that changed since the last build of `typeset dev`,
    /// relative to the site; `None` outside `typeset dev` and for its
    /// first build.
    pub changed: Option<&'a [PathBuf]>,
}

/// A file a hook wrote into its `TYPESET_OUT` folder.
#[derive(Debug, Clone)]
pub struct HookFile {
    /// The path in the output, with `/`: `stats.json`, `data/a.html`.
    pub path: String,
    pub data: Arc<[u8]>,
    /// The hook that wrote it, for messages.
    pub hook: String,
}

/// How one hook went.
#[derive(Debug, Clone)]
pub struct Run {
    pub stage: Stage,
    /// The hook as it is written in `site.toml`.
    pub hook: String,
    pub elapsed: Duration,
    /// It ended without an error.
    pub succeeded: bool,
}

/// The result of running the hooks of a stage.
#[derive(Debug, Clone, Default)]
pub struct Ran {
    pub files: Vec<HookFile>,
    pub errors: Vec<Diagnostic>,
    /// Type errors in TypeScript hooks, in `typeset dev`.
    pub warnings: Vec<Diagnostic>,
    /// The hooks that ran, in order.
    pub runs: Vec<Run>,
    /// When the hooks started and ended, if any ran: `typeset dev` ignores
    /// the changes they make to the site meanwhile.
    pub window: Option<(Instant, Instant)>,
    /// Wall-clock end of the hooks, to check file modification times against.
    pub end_time: Option<SystemTime>,
}

/// Runs the hooks of `stage`, in order; the first that fails stops the
/// others. `dist` is the built output, for `post_build`.
pub fn run(stage: Stage, context: &Context<'_>, dist: Option<&Output>) -> Ran {
    let hooks = &context.config.hooks;
    let commands = match stage {
        Stage::PreBuild => &hooks.pre_build,
        Stage::PostBuild => &hooks.post_build,
    };
    let mut ran = Ran::default();
    if commands.is_empty() {
        return ran;
    }
    let started = Instant::now();
    let fail = |message: String| Diagnostic::error(format!("{}: {message}", stage.name()));
    // Hooks run in the site folder: every path they get is absolute.
    let root = std::path::absolute(context.root).unwrap_or_else(|_| context.root.to_owned());
    let root = root.as_path();
    let dir = root.join(HOOKS_DIR).join(stage.name());
    if let Err(err) = fs::create_dir_all(&dir) {
        ran.errors
            .push(fail(format!("cannot prepare `{}`: {err}", dir.display())));
        return ran;
    }
    let changed = match context.changed {
        Some(changed) => {
            let path = dir.join("changed.txt");
            let mut text = String::new();
            for file in changed {
                text.push_str(&crate::site::slash_path(file));
                text.push('\n');
            }
            if let Err(err) = fs::write(&path, text) {
                ran.errors
                    .push(fail(format!("cannot write `{}`: {err}", path.display())));
                return ran;
            }
            path.into_os_string()
        }
        None => {
            let _ = fs::remove_file(dir.join("changed.txt"));
            Default::default()
        }
    };
    let dist_dir = dir.join("dist");
    if let Some(output) = dist
        && let Err(err) = sync_copy(output, &dist_dir, &dir.join("dist.manifest"))
    {
        ran.errors.push(fail(format!(
            "cannot copy the built site for the hooks: {err}"
        )));
        return ran;
    }

    let timeout = Duration::from_secs(hooks.timeout);
    for (index, command) in commands.iter().enumerate() {
        let out = dir.join(format!("out-{}", index + 1));
        if let Err(err) = fresh_dir(&out) {
            ran.errors
                .push(fail(format!("cannot prepare `{}`: {err}", out.display())));
            break;
        }
        let mut env: Vec<(&str, OsString)> = vec![
            ("TYPESET_ROOT", root.as_os_str().to_owned()),
            ("TYPESET_OUT", out.clone().into_os_string()),
            ("TYPESET_BASE_URL", context.config.base_url.as_str().into()),
            ("TYPESET_ENV", context.config.profile.as_str().into()),
            ("TYPESET_DEV", if context.dev { "1" } else { "0" }.into()),
            ("TYPESET_CHANGED", changed.clone()),
        ];
        if dist.is_some() {
            env.push(("TYPESET_DIST", dist_dir.clone().into_os_string()));
        }
        let what = format!("while running {} hook `{command}`", stage.name());
        let began = Instant::now();
        let outcome = typeset_html::guard::catch(&what, || {
            let invocation = match invocation(root, command, context, &mut ran.warnings) {
                Ok(invocation) => invocation,
                Err(errors) => {
                    return Err(errors
                        .into_iter()
                        .map(|mut error| {
                            error.message = format!("{}: {}", stage.name(), error.message);
                            error
                        })
                        .collect::<Vec<_>>());
                }
            };
            if let Err(message) = run_one(root, &invocation, &env, timeout) {
                let mut diagnostic = fail(format!("hook `{command}` {}", message.0));
                if !message.1.is_empty() {
                    diagnostic
                        .hints
                        .push(format!("the last lines it wrote to stderr:\n{}", message.1));
                }
                return Err(vec![diagnostic]);
            }
            collect(&out).map_err(|err| {
                vec![fail(format!(
                    "cannot read what hook `{command}` wrote into `{}`: {err}",
                    out.display()
                ))]
            })
        });
        ran.runs.push(Run {
            stage,
            hook: command.to_string(),
            elapsed: began.elapsed(),
            succeeded: matches!(outcome, Ok(Ok(_))),
        });
        match outcome {
            Ok(Ok(files)) => ran
                .files
                .extend(files.into_iter().map(|(path, data)| HookFile {
                    path,
                    data,
                    hook: command.to_string(),
                })),
            Ok(Err(errors)) => {
                ran.errors.extend(errors);
                break;
            }
            Err(crash) => {
                let mut diagnostic = fail(crash.to_string());
                diagnostic.hints.push(typeset_html::guard::REPORT.into());
                ran.errors.push(diagnostic);
                break;
            }
        }
    }
    ran.window = Some((started, Instant::now()));
    ran.end_time = Some(SystemTime::now());
    ran
}

/// Adds the files of `ran` to `output`. A file typeset already writes is
/// an error: a hook adds to the site, it does not replace its files. So is
/// a file where the site has a folder, or a folder where it has a file.
pub fn add_files(output: &mut Output, ran: &Ran, stage: Stage) -> Vec<Diagnostic> {
    let mut errors = Vec::new();
    for file in &ran.files {
        let problem = if output.files.contains_key(&file.path) {
            Some(format!(
                "`{}`, which is already part of the site; \
                 a hook can add files, not replace them",
                file.path
            ))
        } else if let Some(inside) = file_inside(output, &file.path) {
            Some(format!(
                "`{}`, but the site has `{inside}` in a folder of that name",
                file.path
            ))
        } else {
            parent_file(output, &file.path).map(|parent| {
                format!(
                    "`{}`, but `{parent}` is a file of the site, not a folder",
                    file.path
                )
            })
        };
        if let Some(problem) = problem {
            errors.push(Diagnostic::error(format!(
                "{}: hook `{}` wrote {problem}",
                stage.name(),
                file.hook,
            )));
            continue;
        }
        let entry = match html_url(&file.path).zip(std::str::from_utf8(&file.data).ok()) {
            // Pages are checked like typeset's own: links, accessibility.
            Some((url, html)) => OutputFile::Page {
                url,
                html: html.into(),
            },
            None => OutputFile::Data(file.data.clone()),
        };
        output.files.insert(file.path.clone(), entry);
    }
    errors
}

/// A file of `output` inside the folder `path`, if there is one.
fn file_inside(output: &Output, path: &str) -> Option<String> {
    let folder = format!("{path}/");
    output
        .files
        .range(folder.clone()..)
        .next()
        .map(|(other, _)| other)
        .filter(|other| other.starts_with(&folder))
        .cloned()
}

/// A file of `output` where `path` needs a folder: `a` for `a/b.json`.
fn parent_file(output: &Output, path: &str) -> Option<String> {
    path.match_indices('/')
        .map(|(end, _)| &path[..end])
        .find(|parent| output.files.contains_key(*parent))
        .map(str::to_owned)
}

/// The URL an HTML file is served at: `a/index.html` → `/a/`,
/// `a/b.html` → `/a/b.html`; `None` for other files.
fn html_url(path: &str) -> Option<String> {
    if !path.ends_with(".html") {
        return None;
    }
    Some(match path.strip_suffix("index.html") {
        Some(dir) if dir.is_empty() || dir.ends_with('/') => format!("/{dir}"),
        _ => format!("/{path}"),
    })
}

/// Empties `dir`, or creates it.
fn fresh_dir(dir: &Path) -> io::Result<()> {
    if dir.exists() {
        fs::remove_dir_all(dir)?;
    }
    fs::create_dir_all(dir)
}

/// Syncs `output` into `dir`, only writing files whose content changed since
/// the last hook run (tracked in `manifest_path`) and removing stale files.
fn sync_copy(output: &Output, dir: &Path, manifest_path: &Path) -> io::Result<()> {
    let entries: Vec<(&String, &OutputFile)> = output.files.iter().collect();
    let hashes: Vec<io::Result<(&str, String)>> = entries
        .par_iter()
        .map(|&(path, file)| {
            let hash = match file {
                OutputFile::Page { html, .. } => blake3::hash(html.as_bytes()).to_hex().to_string(),
                OutputFile::Data(data) => blake3::hash(data).to_hex().to_string(),
                OutputFile::Copy(source) => {
                    let bytes = fs::read(source)?;
                    blake3::hash(&bytes).to_hex().to_string()
                }
            };
            Ok((path.as_str(), hash))
        })
        .collect();
    let mut current: BTreeMap<&str, String> = BTreeMap::new();
    for item in hashes {
        let (path, hash) = item?;
        current.insert(path, hash);
    }

    let previous: HashMap<String, String> = if dir.is_dir() {
        fs::read_to_string(manifest_path)
            .ok()
            .map(|text| {
                text.lines()
                    .filter_map(|line| {
                        let (hash, path) = line.split_once('\t')?;
                        Some((path.to_owned(), hash.to_owned()))
                    })
                    .collect()
            })
            .unwrap_or_default()
    } else {
        fs::create_dir_all(dir)?;
        HashMap::new()
    };

    if previous.is_empty() && dir.exists() {
        fresh_dir(dir)?;
    }

    for old_path in previous.keys() {
        if !current.contains_key(old_path.as_str()) {
            let target = dir.join(old_path);
            let _ = fs::remove_file(&target);
            let mut parent = target.parent();
            while let Some(p) = parent {
                if p == dir || fs::remove_dir(p).is_err() {
                    break;
                }
                parent = p.parent();
            }
        }
    }

    let to_write: Vec<(&str, &OutputFile)> = entries
        .into_iter()
        .filter(|&(path, _)| {
            previous.get(path.as_str()).map(String::as_str)
                != current.get(path.as_str()).map(String::as_str)
                || !dir.join(path).is_file()
        })
        .map(|(path, file)| (path.as_str(), file))
        .collect();

    for &(path, _) in &to_write {
        if let Some(parent) = dir.join(path).parent() {
            fs::create_dir_all(parent)?;
        }
    }
    to_write.par_iter().try_for_each(|&(path, file)| {
        let target = dir.join(path);
        match file {
            OutputFile::Page { html, .. } => fs::write(&target, html.as_bytes()),
            OutputFile::Data(data) => fs::write(&target, data),
            OutputFile::Copy(source) => fs::copy(source, &target).map(|_| ()),
        }
    })?;

    let mut manifest = String::with_capacity(current.len() * 80);
    for (path, hash) in &current {
        manifest.push_str(hash);
        manifest.push('\t');
        manifest.push_str(path);
        manifest.push('\n');
    }
    fs::write(manifest_path, manifest)
}

/// Every file in `dir`, by its path relative to it, in path order.
fn collect(dir: &Path) -> io::Result<Vec<(String, Arc<[u8]>)>> {
    fn walk(dir: &Path, prefix: &str, files: &mut Vec<(String, Arc<[u8]>)>) -> io::Result<()> {
        let mut entries: Vec<fs::DirEntry> = fs::read_dir(dir)?.collect::<Result<_, _>>()?;
        entries.sort_by_key(fs::DirEntry::file_name);
        for entry in entries {
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                return Err(io::Error::other(format!(
                    "`{}` is not a UTF-8 file name",
                    entry.path().display()
                )));
            };
            let path = format!("{prefix}{name}");
            let kind = entry.file_type()?;
            if kind.is_dir() {
                walk(&entry.path(), &format!("{path}/"), files)?;
            } else if kind.is_file() {
                files.push((path, fs::read(entry.path())?.into()));
            } else {
                return Err(io::Error::other(format!(
                    "`{path}` is not a regular file (a link?)"
                )));
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    walk(dir, "", &mut files)?;
    Ok(files)
}

/// What runs for a hook: a program and its arguments.
#[derive(Debug)]
struct Invocation {
    program: PathBuf,
    args: Vec<OsString>,
    /// The program as `site.toml` names it, for messages.
    name: String,
}

/// Extensions of hooks a JavaScript runtime runs; TypeScript is compiled.
const TYPESCRIPT: &[&str] = &[".ts", ".mts"];
const JAVASCRIPT: &[&str] = &[".js", ".mjs", ".cjs"];

/// What runs for `command`: the program itself, or a JavaScript runtime
/// with the hook (compiled first if it is TypeScript).
fn invocation(
    root: &Path,
    command: &HookCommand,
    context: &Context<'_>,
    warnings: &mut Vec<Diagnostic>,
) -> Result<Invocation, Vec<Diagnostic>> {
    let (program, args) = command.parts();
    let lower = program.to_ascii_lowercase();
    let typescript = TYPESCRIPT.iter().any(|ext| lower.ends_with(ext));
    if !typescript && !JAVASCRIPT.iter().any(|ext| lower.ends_with(ext)) {
        // A path is the site's file; a bare name is looked up in `PATH`.
        return Ok(Invocation {
            program: if program.contains('/') {
                root.join(program)
            } else {
                PathBuf::from(program)
            },
            args: args.iter().map(OsString::from).collect(),
            name: program.to_owned(),
        });
    }
    let module = if typescript {
        let file = program.trim_start_matches("./");
        let compiled = typeset_assets::hooks::compile(&typeset_assets::hooks::Hook {
            root,
            file,
            cache: &root.join(crate::cache::CACHE_DIR).join("hooks"),
            type_check: match (context.config.scripts.typecheck, context.dev) {
                (Typecheck::Off, _) => typeset_assets::TypeCheck::Off,
                (Typecheck::Auto, true) => typeset_assets::TypeCheck::Warnings,
                _ => typeset_assets::TypeCheck::Errors,
            },
            online: !context.offline,
        })
        .map_err(|errors| errors.into_iter().map(asset_diagnostic).collect::<Vec<_>>())?;
        warnings.extend(compiled.warnings.into_iter().map(|warning| {
            let mut diagnostic = asset_diagnostic(warning);
            diagnostic.severity = typeset_typst::Severity::Warning;
            diagnostic
        }));
        compiled.module
    } else {
        root.join(program)
    };
    let runtime = context.config.hooks.runtime;
    let Some(mut all) = runtime_command(runtime) else {
        let message = match runtime {
            Runtime::Auto => format!(
                "hook `{program}` needs a JavaScript runtime, but none of Node.js, Bun and Deno \
                 is installed (looked for `node`, `bun` and `deno` in `PATH`)"
            ),
            other => format!(
                "hook `{program}` needs `{}` (`[hooks] runtime`), which is not in `PATH`",
                other.program()
            ),
        };
        return Err(vec![Diagnostic::error(message)]);
    };
    let executable = PathBuf::from(all.remove(0));
    all.push(module.into_os_string());
    all.extend(args.iter().map(OsString::from));
    Ok(Invocation {
        program: executable,
        args: all,
        name: program.to_owned(),
    })
}

/// A TypeScript problem as a diagnostic: `hooks/a.ts:3:7: …`.
fn asset_diagnostic(error: typeset_assets::AssetError) -> Diagnostic {
    let place = match error.position {
        Some((line, column)) => format!("{}:{line}:{column}", error.file),
        None => error.file,
    };
    Diagnostic::error(format!("{place}: {}", error.message))
}

/// The runtime's program and its arguments before a module to run.
pub(crate) fn runtime_command(runtime: Runtime) -> Option<Vec<OsString>> {
    let executable = find_runtime(runtime)?;
    let args: &[&str] = match executable.file_name().and_then(|name| name.to_str()) {
        Some("bun") => &["run"],
        // A hook is the site owner's own code: it may do what they can.
        Some("deno") => &["run", "--allow-all"],
        _ => &[],
    };
    let mut all = vec![executable.into_os_string()];
    all.extend(args.iter().map(OsString::from));
    Some(all)
}

/// The runtime's program in `PATH`; for `Auto` the first of Node.js, Bun
/// and Deno found.
fn find_runtime(runtime: Runtime) -> Option<PathBuf> {
    let names: &[&str] = match runtime {
        Runtime::Auto => &["node", "bun", "deno"],
        other => &[other.program()],
    };
    names.iter().find_map(|name| find_in_path(name))
}

/// An executable file `name` in a folder of `PATH`.
fn find_in_path(name: &str) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;

    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|file| {
            fs::metadata(file)
                .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        })
}

/// Runs one hook and waits for it. The error is what went wrong ("failed
/// with exit code 3") and the last lines of its stderr.
fn run_one(
    root: &Path,
    invocation: &Invocation,
    env: &[(&str, OsString)],
    timeout: Duration,
) -> Result<(), (String, String)> {
    use std::os::unix::process::CommandExt;

    let program = invocation.name.as_str();
    let mut child = Command::new(&invocation.program)
        .args(&invocation.args)
        .current_dir(root)
        .envs(env.iter().map(|(name, value)| (name, value)))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // Its own process group, so that a timeout stops what it started.
        .process_group(0)
        .spawn()
        .map_err(|err| {
            let message = match err.kind() {
                io::ErrorKind::NotFound if program.contains('/') => {
                    format!("cannot run: `{program}` does not exist")
                }
                io::ErrorKind::NotFound => {
                    format!("cannot run: there is no program `{program}`")
                }
                io::ErrorKind::PermissionDenied => {
                    format!("cannot run: `{program}` is not executable (`chmod +x {program}`)")
                }
                _ => format!("cannot run: {err}"),
            };
            (message, String::new())
        })?;
    let stdout = drain(child.stdout.take(), 0);
    let stderr = drain(child.stderr.take(), STDERR_KEPT);
    let status = wait(&mut child, timeout);
    // What the hook started and left running would hold its pipes open,
    // and nothing it does after the hook ended may reach the site.
    stop_group(&child);
    let deadline = Instant::now() + PIPE_GRACE;
    let _ = stdout.recv_timeout(deadline.saturating_duration_since(Instant::now()));
    let stderr = stderr
        .recv_timeout(deadline.saturating_duration_since(Instant::now()))
        .unwrap_or_default();
    let tail = last_lines(&String::from_utf8_lossy(&stderr), STDERR_LINES);
    match status {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err((describe(status), tail)),
        Err(()) => Err((
            format!(
                "did not finish in {} s (`[hooks] timeout`) and was stopped",
                timeout.as_secs()
            ),
            tail,
        )),
    }
}

/// Reads a pipe to its end on a thread of its own, so that a hook that
/// writes a lot never blocks, and sends the last `keep` bytes when the pipe
/// closes. A pipe a stray process keeps open is given up on, not waited for.
fn drain(pipe: Option<impl Read + Send + 'static>, keep: usize) -> Receiver<Vec<u8>> {
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let mut kept = Vec::new();
        if let Some(mut pipe) = pipe {
            let mut buffer = [0; 8192];
            while let Ok(read) = pipe.read(&mut buffer) {
                if read == 0 {
                    break;
                }
                kept.extend_from_slice(&buffer[..read]);
                if kept.len() > keep {
                    kept.drain(..kept.len() - keep);
                }
            }
        }
        let _ = send.send(kept);
    });
    receive
}

/// Stops every process left in the hook's process group.
fn stop_group(child: &Child) {
    if let Some(group) = rustix::process::Pid::from_raw(child.id() as i32) {
        let _ = rustix::process::kill_process_group(group, rustix::process::Signal::KILL);
    }
}

/// Waits for `child`; after `timeout`, stops its whole process group.
fn wait(child: &mut Child, timeout: Duration) -> Result<ExitStatus, ()> {
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(10));
            }
            _ => {
                stop_group(child);
                let _ = child.kill();
                let _ = child.wait();
                return Err(());
            }
        }
    }
}

/// "failed with exit code 3", "was stopped by signal 9".
fn describe(status: ExitStatus) -> String {
    use std::os::unix::process::ExitStatusExt;

    match (status.code(), status.signal()) {
        (Some(code), _) => format!("failed with exit code {code}"),
        (None, Some(signal)) => format!("was stopped by signal {signal}"),
        (None, None) => "failed".to_owned(),
    }
}

/// The last `count` lines of `text`, without trailing empty lines.
fn last_lines(text: &str, count: usize) -> String {
    let lines: Vec<&str> = text.trim_end().lines().collect();
    lines[lines.len().saturating_sub(count)..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_files_are_pages() {
        assert_eq!(html_url("index.html").as_deref(), Some("/"));
        assert_eq!(html_url("a/index.html").as_deref(), Some("/a/"));
        assert_eq!(html_url("a/b.html").as_deref(), Some("/a/b.html"));
        assert_eq!(
            html_url("a/myindex.html").as_deref(),
            Some("/a/myindex.html")
        );
        assert_eq!(html_url("stats.json"), None);
    }

    fn output(paths: &[&str]) -> Output {
        let mut output = Output::default();
        for path in paths {
            output
                .files
                .insert((*path).to_owned(), OutputFile::Data(Arc::from(&b""[..])));
        }
        output
    }

    fn hook_files(paths: &[&str]) -> Ran {
        Ran {
            files: paths
                .iter()
                .map(|path| HookFile {
                    path: (*path).to_owned(),
                    data: Arc::from(&b"{}"[..]),
                    hook: "h".to_owned(),
                })
                .collect(),
            ..Ran::default()
        }
    }

    #[test]
    fn hook_files_cannot_clash_with_the_site() {
        let mut site = output(&["index.html", "api/a.json", "feed.xml", "apix"]);
        let errors = add_files(
            &mut site,
            &hook_files(&["index.html", "api", "feed.xml/x.json", "ap", "new.json"]),
            Stage::PostBuild,
        );
        let messages: Vec<String> = errors.iter().map(|e| e.message.clone()).collect();
        assert_eq!(messages.len(), 3, "{messages:#?}");
        assert!(messages[0].contains("already part of the site"));
        assert!(messages[1].contains("the site has `api/a.json`"));
        assert!(messages[2].contains("`feed.xml` is a file of the site"));
        assert!(site.files.contains_key("ap"));
        assert!(site.files.contains_key("new.json"));
    }

    fn sh(script: &str) -> Invocation {
        Invocation {
            program: "sh".into(),
            args: vec!["-c".into(), script.into()],
            name: "sh".into(),
        }
    }

    #[test]
    fn processes_a_hook_leaves_behind_are_stopped() {
        let dir = std::env::current_dir().unwrap();
        let started = Instant::now();
        // The background `sleep` holds stdout and stderr open.
        let result = run_one(
            &dir,
            &sh("sleep 30 & echo done >&2"),
            &[],
            Duration::from_secs(20),
        );
        assert!(result.is_ok(), "{result:?}");
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn only_the_end_of_a_long_stderr_is_kept() {
        let dir = std::env::current_dir().unwrap();
        let script = "i=0; while [ $i -lt 20000 ]; do echo line $i; i=$((i+1)); done >&2; exit 1";
        let (message, tail) = run_one(&dir, &sh(script), &[], Duration::from_secs(20)).unwrap_err();
        assert_eq!(message, "failed with exit code 1");
        assert!(tail.ends_with("line 19999"), "{tail}");
        assert_eq!(tail.lines().count(), STDERR_LINES);
    }

    #[test]
    fn a_crashing_hook_is_an_error() {
        let dir = std::env::current_dir().unwrap();
        let (message, _) =
            run_one(&dir, &sh("kill -SEGV $$"), &[], Duration::from_secs(20)).unwrap_err();
        assert_eq!(message, "was stopped by signal 11");
    }

    #[test]
    fn only_the_last_lines_are_kept() {
        let text: String = (1..=30).map(|n| format!("{n}\n")).collect();
        assert_eq!(last_lines(&text, 3), "28\n29\n30");
        assert_eq!(last_lines("one\n\n", 20), "one");
    }
}
