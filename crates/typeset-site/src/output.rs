//! The output folder: what goes into it, checking its links, and writing it.
//!
//! - A page at `/news/first/` becomes `news/first/index.html` (the 404 page
//!   is `404.html`); generated
//!   files (feeds, sitemap) and files pages use go to their URL; everything in `static/` is copied as
//!   it is.
//! - Two outputs at one path are an error.
//! - Every internal link and source in the finished HTML (templates
//!   included) must point to an output, and a `#fragment` to an `id` on the
//!   target page.
//! - Accessibility problems in the finished HTML are warnings
//!   ([`crate::a11y`]).
//! - The folder is written next to the old one first and then swapped in, so
//!   a failed build never leaves a half-written site.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use percent_encoding::percent_decode_str;
use rayon::prelude::*;
use scraper::{Html, Selector};
use typeset_typst::Diagnostic;
use url::Url;

use crate::a11y;
use crate::problems::{PageProblem, Problem};
use crate::render::Rendering;
use crate::site::{Compilation, Site};

/// Files copied into the output as they are.
pub const STATIC_DIR: &str = "static";

/// The default output folder, relative to the site root.
pub const DEFAULT_OUT_DIR: &str = "dist";

/// Folders of a site that must never be the output.
const SOURCE_DIRS: &[&str] = &[
    "content",
    crate::data_files::DATA_DIR,
    STATIC_DIR,
    "templates",
    "themes",
    "assets",
    "fonts",
    "vendor",
    "i18n",
];

/// What [`Output::check`] found.
#[derive(Debug, Default)]
pub struct Checks {
    /// Broken links (errors), then accessibility problems (warnings).
    pub problems: Vec<PageProblem>,
    /// External http(s) links (without fragment) → the pages using them.
    pub external: BTreeMap<String, Vec<String>>,
}

/// What the output folder contains, by path relative to it (`/`-separated).
#[derive(Debug, Default)]
pub struct Output {
    pub files: BTreeMap<String, OutputFile>,
}

/// The contents of an output file.
#[derive(Debug, Clone)]
pub enum OutputFile {
    /// A rendered page, with the URL it is served at.
    Page { url: String, html: Arc<str> },
    /// A file a page uses.
    Data(Arc<[u8]>),
    /// A file from `static/`, by its path.
    Copy(PathBuf),
}

impl Output {
    /// Plans the output of a compiled and rendered site, including `static/`.
    pub fn plan(
        site: &Site,
        compilation: &Compilation,
        rendering: &Rendering,
    ) -> Result<Self, Vec<Diagnostic>> {
        let mut output = Self::default();
        let mut sources: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut add = |path: String, file: OutputFile, source: String| {
            sources.entry(path.clone()).or_default().push(source);
            output.files.insert(path, file);
        };

        for page in &rendering.pages {
            add(
                page_file(&page.url),
                OutputFile::Page {
                    url: page.url.clone(),
                    html: page.html.clone(),
                },
                crate::site::slash_path(&page.path),
            );
        }
        for file in &rendering.files {
            add(
                file.url.trim_start_matches('/').to_owned(),
                OutputFile::Data(file.data.as_bytes().into()),
                file.origin.clone(),
            );
        }
        for asset in &rendering.assets {
            add(
                asset.url.trim_start_matches('/').to_owned(),
                OutputFile::Data(asset.data.clone()),
                format!("generated `{}`", asset.url),
            );
        }
        for asset in &compilation.assets {
            add(
                asset.url.trim_start_matches('/').to_owned(),
                OutputFile::Data(asset.data.clone()),
                format!("file `{}`", asset.url),
            );
        }
        for (logical, file) in &compilation.processed_assets.files {
            add(
                file.path.clone(),
                OutputFile::Data(file.data.clone()),
                format!("assets/{logical}"),
            );
        }
        for part in &compilation.processed_assets.parts {
            add(
                part.path.clone(),
                OutputFile::Data(part.data.clone()),
                "a part of the compiled scripts".to_owned(),
            );
        }
        let mut errors = Vec::new();
        // The site's `static/` over its themes': the first folder with a
        // file wins.
        let mut statics: BTreeMap<String, (PathBuf, String)> = BTreeMap::new();
        for dir in site.static_dirs() {
            let full = site.root.join(&dir);
            if !full.is_dir() {
                continue;
            }
            let shown = crate::site::slash_path(&dir);
            match static_files(&full) {
                Ok(files) => {
                    for (relative, path) in files {
                        statics
                            .entry(relative.clone())
                            .or_insert_with(|| (path, format!("{shown}/{relative}")));
                    }
                }
                Err(err) => errors.push(Diagnostic::error(format!("{shown}: {err}"))),
            }
        }
        for (relative, (path, origin)) in statics {
            add(relative, OutputFile::Copy(path), origin);
        }

        for (path, users) in &sources {
            if users.len() > 1 {
                errors.push(Diagnostic::error(format!(
                    "several outputs would be written to `{path}`: {}",
                    users.join(", ")
                )));
            }
        }
        if errors.is_empty() {
            Ok(output)
        } else {
            Err(errors)
        }
    }

    /// Checks every finished page: internal links and sources (errors),
    /// accessibility (warnings, see [`crate::a11y`]). Problems with the same
    /// message are reported once, with the pages that have them. Also
    /// collects the external links, for [`Site::check_external`].
    pub fn check(&self, site: &Site, compilation: &Compilation) -> Checks {
        let config = &site.config;
        // Every path that exists, decoded, relative to the site: `/news/`.
        let mut paths: HashSet<String> = HashSet::new();
        let mut pages: HashMap<String, usize> = HashMap::new();
        let page_list: Vec<(&String, &Arc<str>)> = self
            .files
            .iter()
            .filter_map(|(path, file)| {
                paths.insert(format!("/{path}"));
                match file {
                    OutputFile::Page { url, html } => Some((url, html)),
                    _ => None,
                }
            })
            .collect();
        for (i, (url, _)) in page_list.iter().enumerate() {
            paths.insert((*url).clone());
            pages.insert((*url).clone(), i);
        }
        // Pages that did not compile have errors of their own.
        paths.extend(compilation.failed.iter().map(|page| page.url.clone()));
        // Files from Typst's `image()`: a missing `alt` was reported while
        // compiling, with the place in the source.
        let typst_files: HashSet<Url> = compilation
            .assets
            .iter()
            .filter_map(|asset| config.base_url.join(asset.url.trim_start_matches('/')).ok())
            .collect();

        // Every page, parsed in parallel.
        let parsed: Vec<Parsed> = page_list.par_iter().map(|(_, html)| parse(html)).collect();

        let ids: Vec<&HashSet<String>> = parsed.iter().map(|page| &page.ids).collect();
        // Each page's findings, in parallel, then merged in page order.
        let found: Vec<Vec<Finding>> = page_list
            .par_iter()
            .zip(&parsed)
            .map(|((url, _), parsed)| {
                let mut found = Vec::new();
                let Ok(page_url) = config.base_url.join(url.trim_start_matches('/')) else {
                    return found;
                };
                for link in &parsed.links {
                    match check(link, &page_url, &config.base_url, &paths, &pages, &ids) {
                        Target::Fine => {}
                        Target::Broken(why) => {
                            let target = link.clone();
                            found.push(Finding::Problem(Problem::BrokenLink { target, why }));
                        }
                        Target::External(target) => found.push(Finding::External(target)),
                    }
                }
                for problem in &parsed.problems {
                    if let Problem::MissingAlt { src } = problem
                        && page_url
                            .join(src)
                            .is_ok_and(|target| typst_files.contains(&target))
                    {
                        continue;
                    }
                    found.push(Finding::Problem(problem.clone()));
                }
                found
            })
            .collect();

        // Each problem with the pages that have it, in the order of the
        // messages.
        let mut broken: BTreeMap<String, (Problem, Vec<String>)> = BTreeMap::new();
        let mut inaccessible: BTreeMap<String, (Problem, Vec<String>)> = BTreeMap::new();
        let mut external: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for ((url, _), found) in page_list.iter().zip(found) {
            for finding in found {
                let users = match finding {
                    Finding::External(target) => external.entry(target).or_default(),
                    Finding::Problem(problem) => {
                        let map = match problem {
                            Problem::BrokenLink { .. } => &mut broken,
                            _ => &mut inaccessible,
                        };
                        &mut map
                            .entry(problem.to_string())
                            .or_insert((problem, Vec::new()))
                            .1
                    }
                };
                users.push((*url).clone());
            }
        }
        for users in external.values_mut() {
            users.dedup();
        }
        let all = |found: BTreeMap<String, (Problem, Vec<String>)>,
                   diagnostic: fn(String) -> Diagnostic| {
            found
                .into_iter()
                .map(move |(message, (problem, mut pages))| {
                    pages.dedup();
                    PageProblem {
                        diagnostic: diagnostic(on_pages(&message, &pages)),
                        problem,
                        pages,
                    }
                })
        };
        Checks {
            problems: all(broken, Diagnostic::error)
                .chain(all(inaccessible, Diagnostic::warning))
                .collect(),
            external,
        }
    }

    /// Writes the output to `out`, replacing what is there only when
    /// everything was written.
    pub fn write(&self, site: &Site, out: &Path) -> Result<(), String> {
        let out = absolute(&site.root, out);
        check_out_dir(&site.root, &out)?;
        let name = out
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| format!("`{}` is not a folder name", out.display()))?;
        let parent = out.parent().unwrap_or(Path::new("/"));
        let temp = parent.join(format!(".{name}.tmp"));
        let old = parent.join(format!(".{name}.old"));
        let fail = |what: &str, path: &Path, err: io::Error| {
            format!("cannot {what} `{}`: {err}", path.display())
        };

        for leftover in [&temp, &old] {
            if leftover.exists() {
                fs::remove_dir_all(leftover).map_err(|err| fail("remove", leftover, err))?;
            }
        }
        fs::create_dir_all(&temp).map_err(|err| fail("create", &temp, err))?;
        let written: Result<(), String> = self.files.par_iter().try_for_each(|(path, file)| {
            let target = temp.join(path);
            if let Some(dir) = target.parent() {
                fs::create_dir_all(dir).map_err(|err| fail("create", dir, err))?;
            }
            match file {
                OutputFile::Page { html, .. } => fs::write(&target, html.as_bytes()),
                OutputFile::Data(data) => fs::write(&target, data),
                OutputFile::Copy(source) => fs::copy(source, &target).map(|_| ()),
            }
            .map_err(|err| fail("write", &target, err))
        });
        if let Err(err) = written {
            let _ = fs::remove_dir_all(&temp);
            return Err(err);
        }

        // Swap the new folder in.
        if out.exists() {
            fs::rename(&out, &old).map_err(|err| fail("move", &out, err))?;
        }
        if let Err(err) = fs::rename(&temp, &out) {
            // Put the old output back.
            let _ = fs::rename(&old, &out);
            return Err(fail("move", &temp, err));
        }
        if old.exists() {
            fs::remove_dir_all(&old).map_err(|err| fail("remove", &old, err))?;
        }
        Ok(())
    }
}

/// `path` relative to `root` unless it is absolute, with `.` and `..`
/// resolved.
fn absolute(root: &Path, path: &Path) -> PathBuf {
    let path = if path.is_absolute() {
        path.to_owned()
    } else {
        root.join(path)
    };
    let path = std::path::absolute(&path).unwrap_or(path);
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// `path` with symbolic links resolved, even if it does not exist yet: its
/// deepest existing ancestor is resolved and the rest appended. Without
/// this, a folder in a site reached through a link (macOS: `/var` →
/// `/private/var`) would not be seen as inside the site.
fn resolve(path: &Path) -> PathBuf {
    let mut rest = Vec::new();
    let mut existing = path;
    loop {
        if let Ok(real) = fs::canonicalize(existing) {
            return rest.iter().rev().fold(real, |path, name| path.join(name));
        }
        match (existing.parent(), existing.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name.to_owned());
                existing = parent;
            }
            _ => return path.to_owned(),
        }
    }
}

/// `typeset clean`: removes the output folder `out` (relative to the site
/// folder), what an interrupted build left next to it, and the cache folder
/// `.typeset/`. Only folders inside the site are
/// removed. Returns what was
/// removed.
pub fn clean(root: &Path, out: &Path) -> Result<Vec<PathBuf>, String> {
    if !root.join(crate::config::CONFIG_FILE).is_file() {
        return Err(format!(
            "`{}` has no `{}`; is it a site folder?",
            root.display(),
            crate::config::CONFIG_FILE
        ));
    }
    let out = absolute(root, out);
    check_out_dir(root, &out)
        .map_err(|message| message.replace("write the site into", "remove"))?;
    let real_root = resolve(root);
    let real_out = resolve(&out);
    if !real_out.starts_with(&real_root) {
        return Err(format!(
            "refusing to remove `{}`: it is outside the site; remove it yourself",
            out.display()
        ));
    }
    let mut targets = vec![out.clone()];
    if let (Some(parent), Some(name)) = (out.parent(), out.file_name()) {
        let name = name.to_string_lossy();
        targets.push(parent.join(format!(".{name}.tmp")));
        targets.push(parent.join(format!(".{name}.old")));
    }
    targets.push(root.join(WORK_DIR));
    let mut removed = Vec::new();
    for target in targets {
        if target.symlink_metadata().is_ok() {
            fs::remove_dir_all(&target)
                .map_err(|err| format!("cannot remove `{}`: {err}", target.display()))?;
            removed.push(target);
        }
    }
    Ok(removed)
}

/// One thing the check found on a page.
enum Finding {
    Problem(Problem),
    External(String),
}

/// Whether the site may be written into `out` (relative to the site
/// folder); the reason if not.
pub fn check_out(root: &Path, out: &Path) -> Result<(), String> {
    check_out_dir(root, &absolute(root, out))
}

/// The folder of typeset's own working files (the cache), in the site
/// folder.
pub const WORK_DIR: &str = ".typeset";

/// Refuses output folders whose replacement would destroy something: the
/// site itself, a folder containing it, one of its source folders, or a
/// non-empty folder outside the site.
fn check_out_dir(root: &Path, out: &Path) -> Result<(), String> {
    let root = resolve(root);
    let out = resolve(out);
    let refuse = |why: &str| {
        Err(format!(
            "refusing to write the site into `{}`: {why}",
            out.display()
        ))
    };
    if root.starts_with(&out) {
        return refuse("it is the site's folder or contains it");
    }
    if let Ok(inside) = out.strip_prefix(&root) {
        if let Some(first) = inside.components().next()
            && SOURCE_DIRS.contains(&first.as_os_str().to_string_lossy().as_ref())
        {
            return refuse("it is one of the site's source folders");
        }
        return Ok(());
    }
    let empty = fs::read_dir(&out).map_or(true, |mut entries| entries.next().is_none());
    if !empty {
        return refuse("it is outside the site and not empty");
    }
    Ok(())
}

/// The files under `dir`, by path relative to it, in path order. Symbolic
/// links are followed if they stay inside `dir`.
fn static_files(dir: &Path) -> io::Result<Vec<(String, PathBuf)>> {
    let root = fs::canonicalize(dir)?;
    let mut files = Vec::new();
    let mut stack = vec![(dir.to_owned(), String::new())];
    while let Some((folder, prefix)) = stack.pop() {
        let mut entries: Vec<_> = fs::read_dir(&folder)?.collect::<Result<_, _>>()?;
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                return Err(io::Error::other(format!(
                    "`{}` has a name that is not valid UTF-8",
                    entry.path().display()
                )));
            };
            let path = entry.path();
            let real = fs::canonicalize(&path)?;
            if !real.starts_with(&root) {
                return Err(io::Error::other(format!(
                    "`{}` is a symbolic link that leads outside `{STATIC_DIR}/`",
                    path.display()
                )));
            }
            let relative = format!("{prefix}{name}");
            if real.is_dir() {
                stack.push((path, format!("{relative}/")));
            } else {
                files.push((relative, path));
            }
        }
    }
    files.sort();
    Ok(files)
}

/// The output file of a page's URL: `/news/` → `news/index.html`; a URL
/// naming a file (`/404.html`) is that file.
pub fn page_file(url: &str) -> String {
    let path = url.trim_start_matches('/');
    if path.is_empty() || path.ends_with('/') {
        format!("{path}index.html")
    } else {
        path.to_owned()
    }
}

/// What the checks need from a page.
struct Parsed {
    ids: HashSet<String>,
    links: Vec<String>,
    problems: Vec<Problem>,
}

fn parse(html: &str) -> Parsed {
    let document = Html::parse_document(html);
    let ids = document
        .select(&Selector::parse("[id]").expect("valid selector"))
        .filter_map(|element| element.value().attr("id"))
        .map(str::to_owned)
        .collect();
    let links = document
        .select(
            &Selector::parse(
                "a[href], area[href], link[href], img[src], script[src], source[src], \
                 iframe[src], video[src], audio[src], track[src], \
                 meta[property=\"og:image\"][content]",
            )
            .expect("valid selector"),
        )
        .filter_map(|element| {
            let value = element.value();
            value
                .attr("href")
                .or_else(|| value.attr("src"))
                .or_else(|| value.attr("content"))
        })
        .map(str::to_owned)
        .collect();
    Parsed {
        ids,
        links,
        problems: a11y::problems(&document),
    }
}

/// Where a link leads.
enum Target {
    /// To something that exists, or nowhere checkable (`mailto:`, ...).
    Fine,
    /// Into the site, to something that does not exist.
    Broken(String),
    /// Out of the site, over http(s): the URL without fragment.
    External(String),
}

/// One diagnostic per problem, with the pages that have it.
pub(crate) fn grouped(
    problems: BTreeMap<String, Vec<String>>,
    diagnostic: fn(String) -> Diagnostic,
) -> Vec<Diagnostic> {
    problems
        .into_iter()
        .map(|(problem, mut users)| {
            users.dedup();
            diagnostic(on_pages(&problem, &users))
        })
        .collect()
}

/// `<problem>, on /a/, /b/, /c/ and 2 more`.
fn on_pages(problem: &str, pages: &[String]) -> String {
    let shown: Vec<&str> = pages.iter().take(3).map(String::as_str).collect();
    let more = match pages.len() {
        0..=3 => String::new(),
        n => format!(" and {} more", n - 3),
    };
    format!("{problem}, on {}{more}", shown.join(", "))
}

/// Where a link leads and, inside the site, what is wrong with it. Links
/// to other hosts or outside `base_url`'s path are external.
fn check(
    link: &str,
    page_url: &Url,
    base_url: &Url,
    paths: &HashSet<String>,
    pages: &HashMap<String, usize>,
    ids: &[&HashSet<String>],
) -> Target {
    let Ok(target) = page_url.join(link) else {
        return Target::Fine;
    };
    let external = |mut target: Url| {
        if !matches!(target.scheme(), "http" | "https") {
            return Target::Fine;
        }
        target.set_fragment(None);
        Target::External(target.into())
    };
    if target.origin() != base_url.origin() {
        return external(target);
    }
    let Some(site_path) = target
        .path()
        .strip_prefix(base_url.path().trim_end_matches('/'))
    else {
        return external(target);
    };
    let Ok(path) = percent_decode_str(site_path).decode_utf8() else {
        return Target::Fine;
    };
    let path = path.into_owned();
    let path = if path.is_empty() {
        "/".to_owned()
    } else {
        path
    };

    // `/news/first/`, `/news/first/index.html` and `/news/first` are one page.
    let page = [
        path.strip_suffix("index.html").unwrap_or(&path).to_owned(),
        path.clone(),
        format!("{path}/"),
    ]
    .into_iter()
    .find(|candidate| paths.contains(candidate));
    let Some(page) = page else {
        return Target::Broken("no such page or file".into());
    };
    let Some(fragment) = target.fragment().filter(|fragment| !fragment.is_empty()) else {
        return Target::Fine;
    };
    let Ok(fragment) = percent_decode_str(fragment).decode_utf8() else {
        return Target::Fine;
    };
    let Some(&index) = pages.get(&page) else {
        return Target::Fine;
    };
    if ids[index].contains(fragment.as_ref()) {
        Target::Fine
    } else {
        Target::Broken(format!("no element with id `{fragment}` there"))
    }
}
