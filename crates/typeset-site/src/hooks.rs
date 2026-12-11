//! Build hooks, `[hooks]` in `site.toml` (KR-11).
//!
//! A hook is a program the site runs before (`pre_build`) or after
//! (`post_build`) a build, as a separate process: no shell reads it and it
//! sees nothing of typeset but files and `TYPESET_*` variables. Hooks run
//! one after another, in the order they are written, in the site folder.
//! What a hook writes into its `TYPESET_OUT` folder becomes part of the
//! output; a `post_build` hook also finds the built site, as a copy, in
//! `TYPESET_DIST`.

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use typeset_typst::Diagnostic;

use crate::config::{Config, HookCommand};
use crate::output::{Output, OutputFile};

/// The working folder of the hooks, relative to the site root.
pub const HOOKS_DIR: &str = ".typeset/hooks";

/// How many of the last lines of a failed hook's stderr are shown.
const STDERR_LINES: usize = 20;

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

/// The result of running the hooks of a stage.
#[derive(Debug, Clone, Default)]
pub struct Ran {
    pub files: Vec<HookFile>,
    pub errors: Vec<Diagnostic>,
    /// When the hooks started and ended, if any ran: `typeset dev` ignores
    /// the changes they make to the site meanwhile.
    pub window: Option<(Instant, Instant)>,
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
    if let Err(err) = fresh_dir(&dir) {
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
        None => Default::default(),
    };
    let dist_dir = dir.join("dist");
    if let Some(output) = dist
        && let Err(err) = write_copy(output, &dist_dir)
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
        let mut env: Vec<(&str, std::ffi::OsString)> = vec![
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
        if let Err(message) = run_one(root, command, &env, timeout) {
            let mut diagnostic = fail(format!("hook `{command}` {}", message.0));
            if !message.1.is_empty() {
                diagnostic
                    .hints
                    .push(format!("the last lines it wrote to stderr:\n{}", message.1));
            }
            ran.errors.push(diagnostic);
            break;
        }
        match collect(&out) {
            Ok(files) => ran
                .files
                .extend(files.into_iter().map(|(path, data)| HookFile {
                    path,
                    data,
                    hook: command.to_string(),
                })),
            Err(err) => {
                ran.errors.push(fail(format!(
                    "cannot read what hook `{command}` wrote into `{}`: {err}",
                    out.display()
                )));
                break;
            }
        }
    }
    ran.window = Some((started, Instant::now()));
    ran
}

/// Adds the files of `ran` to `output`. A file typeset already writes is
/// an error: a hook adds to the site, it does not replace its files.
pub fn add_files(output: &mut Output, ran: &Ran, stage: Stage) -> Vec<Diagnostic> {
    let mut errors = Vec::new();
    for file in &ran.files {
        if output.files.contains_key(&file.path) {
            errors.push(Diagnostic::error(format!(
                "{}: hook `{}` wrote `{}`, which is already part of the site; \
                 a hook can add files, not replace them",
                stage.name(),
                file.hook,
                file.path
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

/// Writes `output` into the empty folder `dir`.
fn write_copy(output: &Output, dir: &Path) -> io::Result<()> {
    for (path, file) in &output.files {
        let target = dir.join(path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        match file {
            OutputFile::Page { html, .. } => fs::write(&target, html.as_bytes())?,
            OutputFile::Data(data) => fs::write(&target, data)?,
            OutputFile::Copy(source) => {
                fs::copy(source, &target)?;
            }
        }
    }
    Ok(())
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

/// Runs one hook and waits for it. The error is what went wrong ("failed
/// with exit code 3") and the last lines of its stderr.
fn run_one(
    root: &Path,
    command: &HookCommand,
    env: &[(&str, std::ffi::OsString)],
    timeout: Duration,
) -> Result<(), (String, String)> {
    use std::os::unix::process::CommandExt;

    let (program, args) = command.parts();
    // A path is the site's file; a bare name is looked up in `PATH`.
    let path = if program.contains('/') {
        root.join(program)
    } else {
        PathBuf::from(program)
    };
    let mut child = Command::new(&path)
        .args(args)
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
    let stdout = drain(child.stdout.take());
    let stderr = drain(child.stderr.take());
    let status = wait(&mut child, timeout);
    let _ = stdout.join();
    let stderr = stderr.join().unwrap_or_default();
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
/// writes a lot never blocks.
fn drain(pipe: Option<impl Read + Send + 'static>) -> JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut bytes);
        }
        bytes
    })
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
                if let Some(group) = rustix::process::Pid::from_raw(child.id() as i32) {
                    let _ =
                        rustix::process::kill_process_group(group, rustix::process::Signal::KILL);
                }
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

    #[test]
    fn only_the_last_lines_are_kept() {
        let text: String = (1..=30).map(|n| format!("{n}\n")).collect();
        assert_eq!(last_lines(&text, 3), "28\n29\n30");
        assert_eq!(last_lines("one\n\n", 20), "one");
    }
}
