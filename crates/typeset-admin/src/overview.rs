//! What the panel's first screen shows of a build: every page of the site,
//! and what needs correcting.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::UNIX_EPOCH;

use serde::Serialize;
use typeset_site::Site;
use typeset_site::build::Build;
use typeset_site::collections::Collection;
use typeset_site::config::CONFIG_FILE;
use typeset_site::discover::{CONTENT_DIR, Source};
use typeset_site::hooks;
use typeset_site::output::STATIC_DIR;
use typeset_site::problems::Problem;
use typeset_site::site::{ASSETS_DIR, slash_path};
use typeset_typst::{Diagnostic, Severity, SourceLocation};

/// A build of the site, for the first screen.
#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct Overview {
    /// The site could not be read, its settings or its templates: the pages
    /// are those of the build before.
    unreadable: bool,
    title: String,
    lang: String,
    languages: Vec<String>,
    /// Where the site is published (the preview has an address of its own).
    pub(crate) base_url: String,
    collections: Vec<CollectionInfo>,
    folders: Vec<Folder>,
    pub(crate) pages: Vec<PageInfo>,
    pub(crate) findings: Vec<Finding>,
    large_files: Vec<LargeFile>,
    hooks: Vec<HookRun>,
}

#[derive(Debug, Clone, Serialize)]
struct CollectionInfo {
    name: String,
    lang: String,
    title: Option<String>,
    /// Where the list of its pages is.
    url: String,
}

/// Where a new page can go.
#[derive(Debug, Clone, Serialize)]
struct Folder {
    /// The collection it is in; none for a page on its own.
    collection: Option<String>,
    lang: String,
    path: String,
    /// What its file name ends with before `.typ`: `.en` where languages
    /// are told apart that way.
    suffix: String,
}

/// A page with a source of its own. (Lists that typeset makes have none.)
#[derive(Debug, Clone, Serialize)]
pub(crate) struct PageInfo {
    /// Its source, relative to the site.
    pub(crate) path: String,
    /// The data file it is made from, if it is: then `path` is no file.
    from: Option<String>,
    pub(crate) url: String,
    lang: String,
    title: Option<String>,
    collection: Option<String>,
    date: Option<String>,
    words: usize,
    draft: bool,
    /// Dated after today.
    later: bool,
    /// It does not compile: what is served is its last good version.
    failed: bool,
    noindex: bool,
    has_summary: bool,
    /// It has a picture for where it is shared.
    has_image: bool,
    /// The other languages it is in.
    translations: Vec<String>,
    /// When a draft was last written to, in milliseconds since 1970.
    modified: Option<u64>,
}

/// Something to correct, or to think about.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct Finding {
    severity: Severity,
    #[serde(flatten)]
    what: What,
    /// Typeset's own words.
    message: String,
    hints: Vec<String>,
    /// Where it is written, as far as that is known.
    pub(crate) places: Vec<SourceLocation>,
    /// The URLs of the pages that have it.
    pub(crate) pages: Vec<String>,
}

/// What a finding is, for the panel to say it in its own words and to help.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
enum What {
    Known(Known),
    Problem(Problem),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Known {
    /// Pages do not compile.
    Failed,
    /// An `image("…")` without `alt`.
    ImageAlt {
        /// The file as the call names it; none if the call does not say it.
        written: Option<String>,
        /// The file, relative to the site.
        image: Option<String>,
    },
    Other,
}

/// A large file of the site.
#[derive(Debug, Clone, Serialize)]
struct LargeFile {
    path: String,
    bytes: u64,
    /// Smaller copies are published in its place.
    resized: bool,
}

#[derive(Debug, Clone, Serialize)]
struct HookRun {
    stage: &'static str,
    hook: String,
    ms: u64,
    succeeded: bool,
}

/// From how many bytes on a file is large: one published as it is, and a
/// picture that gets smaller copies.
const LARGE: u64 = 1024 * 1024;
const LARGE_PICTURE: u64 = 5 * 1024 * 1024;

/// How many large files are listed.
const MOST_FILES: usize = 20;

/// A problem on more pages than this is not in their sources, but in what
/// they share.
const MOST_SOURCES: usize = 50;

/// What browsers show or play: other files of `content/` are not published.
const MEDIA: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "webp", "avif", "svg", "mp4", "webm", "mov", "mp3", "wav", "ogg",
    "m4a", "flac", "pdf",
];

impl Overview {
    /// `build` of `site`, with its findings.
    pub(crate) fn new(site: &Site, build: &Build) -> Self {
        let config = &site.config;
        Self {
            unreadable: false,
            title: config.title.clone(),
            lang: config.default_lang.clone(),
            languages: config.languages.clone(),
            base_url: config.base_url.to_string(),
            collections: build
                .collections
                .iter()
                .map(|it| CollectionInfo {
                    name: it.name.clone(),
                    lang: it.lang.clone(),
                    title: collection_title(it, build),
                    url: it.url.clone(),
                })
                .collect(),
            folders: folders(site, build),
            pages: pages(site, build),
            findings: findings(site, build),
            large_files: large_files(&site.root),
            hooks: build.hook_runs.iter().map(hook_run).collect(),
        }
    }

    /// A site that could not be loaded: the pages are those of `before`.
    pub(crate) fn broken(before: Option<&Self>, errors: &[Diagnostic]) -> Self {
        let mut overview = before.cloned().unwrap_or_default();
        overview.unreadable = true;
        overview.findings = errors
            .iter()
            .map(|error| other(error, Vec::new()))
            .collect();
        overview
    }

    /// The files `finding` is about: where it is written, and the pages that
    /// have it.
    pub(crate) fn files_of<'a>(&'a self, finding: &'a Finding) -> impl Iterator<Item = &'a str> {
        let places = finding.places.iter().map(|place| place.file.as_str());
        places.chain(
            self.pages
                .iter()
                .filter(|page| finding.pages.contains(&page.url))
                .map(|page| page.path.as_str()),
        )
    }
}

impl Finding {
    /// Whether `other`, of another build, is the same finding. The pages
    /// that have a problem can differ: one build has the drafts too.
    pub(crate) fn is_same(&self, other: &Self) -> bool {
        match (&self.what, &other.what) {
            (What::Problem(one), What::Problem(two)) => one == two,
            _ => self.message == other.message && self.places == other.places,
        }
    }
}

/// What the collection's list page is called.
fn collection_title(collection: &Collection, build: &Build) -> Option<String> {
    let list_page = collection.list_page.as_deref().map(slash_path);
    build
        .index
        .pages
        .iter()
        .find(|page| Some(&page.path) == list_page.as_ref())
        .and_then(|page| page.title.clone())
        .or_else(|| collection.config.title.clone())
}

/// Where new pages can go: on their own, or into a collection, in each
/// language.
fn folders(site: &Site, build: &Build) -> Vec<Folder> {
    let config = &site.config;
    let alone = config
        .languages
        .iter()
        .map(|lang| (None, lang, Vec::new(), Path::new(CONTENT_DIR)));
    let collections = build.collections.iter().map(|it| {
        let dirs = it.name.split('/').filter(|dir| !dir.is_empty());
        let dirs = dirs.map(str::to_owned).collect();
        (Some(it.name.clone()), &it.lang, dirs, it.path.as_path())
    });
    alone
        .chain(collections)
        .map(|(collection, lang, dirs, path)| {
            // As the pages there are.
            let beside = site
                .content
                .pages
                .iter()
                .find(|page| page.lang == *lang && page.dirs == dirs && page.item.is_none());
            let (path, suffix) = match beside {
                Some(page) => {
                    let name = page.path.file_stem().unwrap_or_default().to_string_lossy();
                    let suffix = format!(".{lang}");
                    let folder = page.path.parent().unwrap_or(path);
                    let suffix = if name.ends_with(&suffix) {
                        suffix
                    } else {
                        String::new()
                    };
                    (slash_path(folder), suffix)
                }
                None if *lang == config.default_lang
                    || path.starts_with(Path::new(CONTENT_DIR).join(lang)) =>
                {
                    (slash_path(path), String::new())
                }
                None => {
                    let rest = path.strip_prefix(CONTENT_DIR).unwrap_or(path);
                    let folder = Path::new(CONTENT_DIR).join(lang).join(rest);
                    (slash_path(&folder), String::new())
                }
            };
            Folder {
                collection,
                lang: lang.clone(),
                path,
                suffix,
            }
        })
        .collect()
}

fn hook_run(run: &hooks::Run) -> HookRun {
    HookRun {
        stage: run.stage.name(),
        hook: run.hook.clone(),
        ms: run.elapsed.as_millis().try_into().unwrap_or(u64::MAX),
        succeeded: run.succeeded,
    }
}

/// The pages in the order of their files.
fn pages(site: &Site, build: &Build) -> Vec<PageInfo> {
    let compiled: HashMap<&str, usize> = build
        .index
        .pages
        .iter()
        .enumerate()
        .map(|(i, entry)| (entry.path.as_str(), i))
        .collect();
    let mut members: HashMap<usize, &str> = HashMap::new();
    for collection in &build.collections {
        members.extend(collection.pages.iter().map(|&i| (i, &*collection.name)));
    }
    let with_image = site.config.build.og_images || site.config.seo.image.is_some();
    let failed: HashMap<&Path, _> = build
        .failed
        .iter()
        .map(|page| (page.source.path.as_path(), page))
        .collect();
    site.content
        .pages
        .iter()
        .filter_map(|source| {
            let path = slash_path(&source.path);
            let from = source.item.as_ref().map(|item| slash_path(&item.data));
            if let Some(page) = failed.get(source.path.as_path()) {
                return Some(PageInfo {
                    path,
                    from,
                    url: page.url.clone(),
                    lang: source.lang.clone(),
                    title: page.title.clone(),
                    collection: collection_of(source, &build.collections),
                    date: None,
                    words: 0,
                    draft: false,
                    later: false,
                    failed: true,
                    noindex: false,
                    has_summary: true,
                    has_image: true,
                    translations: Vec::new(),
                    modified: None,
                });
            }
            let i = *compiled.get(path.as_str())?;
            let entry = &build.index.pages[i];
            Some(PageInfo {
                modified: entry.draft.then(|| modified(&site.root, source)).flatten(),
                path,
                from,
                url: entry.url.clone(),
                lang: entry.lang.clone(),
                title: entry.title.clone(),
                collection: members.get(&i).map(|&name| name.to_owned()),
                date: entry.date.clone(),
                words: entry.word_count.unwrap_or(0),
                draft: entry.draft,
                later: entry.date.as_ref().is_some_and(|date| site.is_future(date)),
                failed: false,
                noindex: entry.noindex,
                has_summary: entry.summary.is_some(),
                has_image: with_image || entry.frontmatter.contains_key("image"),
                translations: entry
                    .translations
                    .iter()
                    .map(|translation| translation.lang.clone())
                    .collect(),
            })
        })
        .collect()
}

/// The collection of a page that did not compile: the nearest one around
/// its folder.
fn collection_of(source: &Source, collections: &[Collection]) -> Option<String> {
    let name = (0..=source.dirs.len())
        .rev()
        .map(|depth| source.dirs[..depth].join("/"))
        .find(|name| {
            collections
                .iter()
                .any(|it| it.name == *name && it.lang == source.lang)
        })?;
    let is_list = source.name.is_none() && source.dirs.join("/") == name;
    (!is_list).then_some(name)
}

fn modified(root: &Path, source: &Source) -> Option<u64> {
    let time = fs::metadata(root.join(source.file()))
        .ok()?
        .modified()
        .ok()?;
    let since = time.duration_since(UNIX_EPOCH).ok()?;
    since.as_millis().try_into().ok()
}

/// The errors and warnings of `build`, each once: errors first, in the order
/// of the build.
fn findings(site: &Site, build: &Build) -> Vec<Finding> {
    let paths: HashMap<&str, &str> = build
        .index
        .pages
        .iter()
        .map(|entry| (entry.url.as_str(), entry.path.as_str()))
        .collect();
    let sources: HashMap<String, &Source> = site
        .content
        .pages
        .iter()
        .map(|source| (slash_path(&source.path), source))
        .collect();
    let known: HashMap<&str, _> = build
        .page_problems
        .iter()
        .map(|found| (found.diagnostic.message.as_str(), found))
        .collect();
    let mut found: Vec<Finding> = Vec::new();
    // Positions in `found`, by message.
    let mut seen: HashMap<&str, Vec<usize>> = HashMap::new();
    for diagnostic in build.errors.iter().chain(&build.warnings) {
        let finding = if let Some(it) = known.get(diagnostic.message.as_str()) {
            let files = it
                .pages
                .iter()
                .filter_map(|url| sources.get(*paths.get(url.as_str())?))
                .map(|source| slash_path(source.file()));
            let problem = without_base(&it.problem, site);
            Finding {
                places: written_at(site, &problem, files.collect()),
                what: What::Problem(problem),
                pages: it.pages.clone(),
                ..other(diagnostic, Vec::new())
            }
        } else if diagnostic.message == typeset_typst::MISSING_ALT {
            Finding {
                what: What::Known(image_alt(&site.root, diagnostic)),
                ..other(diagnostic, Vec::new())
            }
        } else {
            let pages: Vec<String> = build
                .failed
                .iter()
                .filter(|page| page.errors.contains(diagnostic))
                .map(|page| page.url.clone())
                .collect();
            let is_failure = !pages.is_empty();
            let mut finding = other(diagnostic, pages);
            if is_failure {
                finding.what = What::Known(Known::Failed);
            }
            finding
        };
        // The same on several pages, or at several places, is one thing.
        let others = seen.entry(diagnostic.message.as_str()).or_default();
        let same = others.iter().copied().find(|&i| {
            let it = &found[i];
            it.what == finding.what
                && it.severity == finding.severity
                && it.hints == finding.hints
                && (it.places == finding.places || finding.what == What::Known(Known::Other))
        });
        match same {
            Some(i) => {
                let places = &mut found[i].places;
                for place in finding.places {
                    if !places.contains(&place) {
                        places.push(place);
                    }
                }
            }
            None => {
                others.push(found.len());
                found.push(finding);
            }
        }
    }
    found
}

/// A finding in typeset's own words.
fn other(diagnostic: &Diagnostic, pages: Vec<String>) -> Finding {
    Finding {
        severity: diagnostic.severity,
        what: What::Known(Known::Other),
        message: diagnostic.message.clone(),
        hints: diagnostic.hints.clone(),
        places: diagnostic.location.iter().cloned().collect(),
        pages,
    }
}

/// `problem` with its link as it is written in the source: without the path
/// of `base_url`.
fn without_base(problem: &Problem, site: &Site) -> Problem {
    let base = site.config.base_url.path().trim_end_matches('/');
    let mut problem = problem.clone();
    if let Problem::BrokenLink { target, .. }
    | Problem::NamelessLink { target }
    | Problem::MissingAlt { src: target } = &mut problem
        && let Some(bare) = target
            .strip_prefix(base)
            .filter(|bare| bare.starts_with('/'))
    {
        *target = bare.to_owned();
    }
    problem
}

/// Where a broken link is written: in the sources `files` of the pages that
/// have it, or among the menus of `site.toml`.
fn written_at(site: &Site, problem: &Problem, files: Vec<String>) -> Vec<SourceLocation> {
    let (Problem::BrokenLink { target, .. } | Problem::BrokenPageLink { target, .. }) = problem
    else {
        return Vec::new();
    };
    let mut places = Vec::new();
    if files.len() <= MOST_SOURCES {
        for file in files {
            let text = fs::read_to_string(site.root.join(&file)).unwrap_or_default();
            places.extend(typeset_typst::string_locations(&file, &text, &[target]));
        }
    }
    if places.is_empty() {
        let text = fs::read_to_string(site.root.join(CONFIG_FILE)).unwrap_or_default();
        let quoted = [format!("\"{target}\""), format!("'{target}'")];
        places.extend(text.lines().enumerate().filter_map(|(i, line)| {
            let at = quoted.iter().find_map(|quoted| line.find(quoted))?;
            Some(SourceLocation {
                file: CONFIG_FILE.to_owned(),
                line: i + 1,
                column: line[..at].chars().count() + 1,
                line_text: line.to_owned(),
                length: quoted[0].chars().count(),
            })
        }));
    }
    places
}

/// Which image the warning `diagnostic` is about.
fn image_alt(root: &Path, diagnostic: &Diagnostic) -> Known {
    let written = diagnostic.location.as_ref().and_then(|at| {
        let text = fs::read_to_string(root.join(&at.file)).ok()?;
        let written = typeset_typst::image_path(&text, at.line, at.column)?;
        Some((at.file.clone(), written))
    });
    Known::ImageAlt {
        image: written
            .as_ref()
            .and_then(|(file, written)| beside(file, written)),
        written: written.map(|(_, written)| written),
    }
}

/// The path `written` in the source `file`, relative to the site.
fn beside(file: &str, written: &str) -> Option<String> {
    let (mut parts, rest): (Vec<&str>, &str) = match written.strip_prefix('/') {
        Some(rooted) => (Vec::new(), rooted),
        None => {
            let mut folders: Vec<&str> = file.split('/').collect();
            folders.pop();
            (folders, written)
        }
    };
    for part in rest.split('/') {
        match part {
            "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// The large files of the site, the largest first.
fn large_files(root: &Path) -> Vec<LargeFile> {
    let mut found = Vec::new();
    for dir in [CONTENT_DIR, ASSETS_DIR, STATIC_DIR] {
        add_large_files(&root.join(dir), dir, &mut found);
    }
    found.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
    found.truncate(MOST_FILES);
    found
}

fn add_large_files(folder: &Path, path: &str, found: &mut Vec<LargeFile>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = format!("{path}/{name}");
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() && !name.starts_with('.') {
            add_large_files(&entry.path(), &path, found);
        }
        let extension = name
            .rsplit_once('.')
            .map(|(_, extension)| extension.to_ascii_lowercase())
            .unwrap_or_default();
        let is_static = path.starts_with(STATIC_DIR);
        if !kind.is_file() || !(is_static || MEDIA.contains(&extension.as_str())) {
            continue;
        }
        let bytes = entry.metadata().map_or(0, |data| data.len());
        let resized = !is_static && typeset_assets::has_variants(&extension);
        if bytes >= if resized { LARGE_PICTURE } else { LARGE } {
            found.push(LargeFile {
                path,
                bytes,
                resized,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_beside_a_source() {
        let at = |written| beside("content/notes/a.typ", written);
        assert_eq!(at("b.png").as_deref(), Some("content/notes/b.png"));
        assert_eq!(
            at("./img/b.png").as_deref(),
            Some("content/notes/img/b.png")
        );
        assert_eq!(at("../b.png").as_deref(), Some("content/b.png"));
        assert_eq!(at("/assets/b.png").as_deref(), Some("assets/b.png"));
        assert_eq!(at("../../../b.png"), None);
    }
}
