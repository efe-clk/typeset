//! How much JavaScript each page loads: `--report` and `[scripts]
//! budget_kb`. Sizes are gzipped, as servers send them.
//!
//! A page is charged for its scripts, its islands' scripts whenever they
//! load, and everything those import. What a script fetches only when it
//! asks for it (`import()`, workers) and scripts of other sites are left
//! out.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Write;

use rayon::prelude::*;
use scraper::{Html, Selector};
use typeset_typst::Diagnostic;

use crate::output::{Output, OutputFile};

/// For each compiled script, the parts it imports; by their paths in the
/// output.
pub type Parts = BTreeMap<String, Vec<String>>;

/// The scripts of a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageWeight {
    pub url: String,
    /// How many islands the page has.
    pub islands: usize,
    /// The gzipped size of every script, in bytes.
    pub total: usize,
    /// The part of `total` that only islands load later (`load` other than
    /// `"load"`).
    pub later: usize,
    /// The scripts with their gzipped sizes, the largest first.
    pub files: Vec<(String, usize)>,
}

/// The parts of the compiled scripts.
pub(crate) fn parts(assets: &typeset_assets::Assets) -> Parts {
    assets
        .preload
        .iter()
        .filter_map(|(logical, parts)| Some((assets.path(logical)?.to_owned(), parts.clone())))
        .collect()
}

/// The scripts of every page that has some, the heaviest page first.
pub fn pages(output: &Output, base: &str, parts: &Parts) -> Vec<PageWeight> {
    let used: Vec<(&str, usize, BTreeSet<String>, BTreeSet<String>)> = output
        .files
        .par_iter()
        .filter_map(|(_, file)| match file {
            OutputFile::Page { url, html } => Some((url.as_str(), html)),
            _ => None,
        })
        .filter(|(_, html)| html.contains("<script") || html.contains("data-island"))
        .map(|(url, html)| {
            let html = Html::parse_document(html);
            let local = |url: &str| {
                let path = url.split(['?', '#']).next()?;
                let path = path.strip_prefix(base)?.strip_prefix('/')?;
                output.files.contains_key(path).then(|| path.to_owned())
            };
            let select = |selector: &str| Selector::parse(selector).expect("a valid selector");
            let (mut now, mut later) = (BTreeSet::new(), BTreeSet::new());
            let add = |set: &mut BTreeSet<String>, path: String| {
                set.extend(parts.get(&path).into_iter().flatten().cloned());
                set.insert(path);
            };
            for script in html.select(&select("script[src]")) {
                if let Some(path) = script.attr("src").and_then(local) {
                    add(&mut now, path);
                }
            }
            let mut islands = 0;
            for island in html.select(&select("[data-island]")) {
                let Some(path) = island.attr("data-island").and_then(local) else {
                    continue;
                };
                islands += 1;
                let first = island.attr("data-load") == Some("load");
                add(if first { &mut now } else { &mut later }, path);
            }
            let later = &later - &now;
            (url, islands, now, later)
        })
        .collect();

    let files: BTreeSet<&String> = used
        .iter()
        .flat_map(|(_, _, now, later)| now.iter().chain(later))
        .collect();
    let sizes: HashMap<&String, usize> = files
        .into_par_iter()
        .map(|path| (path, gzipped(&output.files[path])))
        .collect();
    let mut pages: Vec<PageWeight> = used
        .iter()
        .filter(|(_, _, now, later)| !now.is_empty() || !later.is_empty())
        .map(|(url, islands, now, later)| {
            let mut files: Vec<(String, usize)> = now
                .iter()
                .chain(later)
                .map(|path| (path.clone(), sizes[path]))
                .collect();
            files.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            PageWeight {
                url: (*url).to_owned(),
                islands: *islands,
                total: files.iter().map(|(_, size)| size).sum(),
                later: later.iter().map(|path| sizes[path]).sum(),
                files,
            }
        })
        .collect();
    pages.sort_by(|a, b| b.total.cmp(&a.total).then_with(|| a.url.cmp(&b.url)));
    pages
}

fn gzipped(file: &OutputFile) -> usize {
    let data = match file {
        OutputFile::Page { html, .. } => html.as_bytes().into(),
        OutputFile::Data(data) => data.clone(),
        // Its absence is reported when it is copied.
        OutputFile::Copy(path) => std::fs::read(path).unwrap_or_default().into(),
    };
    let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gzip.write_all(&data)
        .and_then(|()| gzip.finish())
        .map_or(0, |compressed| compressed.len())
}

/// `12.3 KB`, of 1024 bytes.
#[allow(clippy::cast_precision_loss)] // sizes of scripts
pub fn kilobytes(bytes: usize) -> String {
    format!("{:.1} KB", bytes as f64 / 1024.0)
}

/// A warning for each page over `[scripts] budget_kb`.
pub(crate) fn over_budget(pages: &[PageWeight], budget_kb: u32) -> Vec<Diagnostic> {
    let budget = budget_kb as usize * 1024;
    pages
        .iter()
        .filter(|page| page.total > budget)
        .map(|page| {
            let largest = page.files.first().map_or_else(String::new, |(path, size)| {
                format!("; the largest is `{path}` ({})", kilobytes(*size))
            });
            Diagnostic::warning(format!(
                "`{}` loads {} of scripts (gzipped), over the {budget_kb} KB of `[scripts] \
                 budget_kb`{largest}",
                page.url,
                kilobytes(page.total),
            ))
        })
        .collect()
}
