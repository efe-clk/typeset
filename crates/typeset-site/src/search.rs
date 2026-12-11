//! The search index: Pagefind, as a library.
//!
//! - Every compiled page that search engines may index is in it: not
//!   `noindex`, canonical URL its own, not a 404 page. Lists, taxonomies
//!   and terms are not.
//! - Pagefind reads the finished HTML: the language from `<html lang>` (one
//!   index per language), the title from the first `<h1>`, the text from
//!   the element with `data-pagefind-body` (the built-in `base.html` puts it
//!   on `<main>`), or else from the whole `<body>`.
//! - The index, Pagefind's JavaScript and its search interface are
//!   published under `/pagefind/` (see [`BUNDLE_DIR`]). The files have
//!   content hashes in their names; the same pages give the same files.
//! - The last index is kept in `.typeset/cache/search.bin`, with a key of
//!   everything it is made from: `typeset` itself, the base path and every
//!   indexed page's URL and HTML. A build whose pages are the same takes it
//!   from there instead of running Pagefind.
//! - `typeset dev` does not wait for the index ([`PendingSearch`]): it serves
//!   the pages with the last index and swaps the new one in once it is
//!   built.
//! - `[build] search = false` turns it off.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use pagefind::api::PagefindIndex;
use pagefind::options::PagefindServiceConfig;
use serde::{Deserialize, Serialize};

use crate::render::RenderedPage;
use crate::site::SiteAsset;

/// The folder of the search files, relative to `base_url`.
pub const BUNDLE_DIR: &str = "pagefind";

/// The stored index, relative to the cache folder.
const CACHE_FILE: &str = "search.bin";

/// Changes whenever the record layout changes.
const FORMAT: u32 = 1;

#[derive(Serialize, Deserialize)]
struct Record {
    format: u32,
    key: String,
    /// (URL, contents) of each file.
    files: Vec<(String, Vec<u8>)>,
}

/// What an index is made from: the pages in it, with what they need.
pub struct PendingSearch {
    /// The base path pages are under (`/` or `/blog/`).
    base: String,
    /// (URL relative to `base_url`, HTML) of each page in the index.
    pages: Vec<(String, Arc<str>)>,
    /// Where the index is stored, if the cache is used.
    cache: Option<PathBuf>,
    key: String,
}

impl std::fmt::Debug for PendingSearch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PendingSearch")
            .field("pages", &self.pages.len())
            .finish_non_exhaustive()
    }
}

impl PendingSearch {
    /// The index of `pages`: those with `search` set. `cache_dir` is the
    /// cache folder if the cache is used; `fingerprint` that of the
    /// environment (which includes `typeset` itself, so Pagefind's version).
    pub(crate) fn new(
        base: String,
        pages: &[RenderedPage],
        cache_dir: Option<PathBuf>,
        fingerprint: &str,
    ) -> Self {
        let pages: Vec<(String, Arc<str>)> = pages
            .iter()
            .filter(|page| page.search)
            .map(|page| (page.url.clone(), page.html.clone()))
            .collect();
        let mut hasher = blake3::Hasher::new();
        for part in [fingerprint, &base] {
            hasher.update(part.as_bytes());
            hasher.update(b"\0");
        }
        for (url, html) in &pages {
            hasher.update(url.as_bytes());
            hasher.update(b"\0");
            hasher.update(&(html.len() as u64).to_le_bytes());
            hasher.update(html.as_bytes());
        }
        Self {
            base,
            pages,
            cache: cache_dir.map(|dir| dir.join(CACHE_FILE)),
            key: hasher.finalize().to_hex().to_string(),
        }
    }

    /// The stored index, if it was made from the same pages.
    pub(crate) fn stored(&self) -> Option<Vec<SiteAsset>> {
        let bytes = fs::read(self.cache.as_ref()?).ok()?;
        let record: Record = postcard::from_bytes(&bytes).ok()?;
        (record.format == FORMAT && record.key == self.key).then(|| {
            record
                .files
                .into_iter()
                .map(|(url, data)| SiteAsset {
                    url,
                    data: Arc::from(data),
                })
                .collect()
        })
    }

    /// Builds the index with Pagefind and stores it. The files are sorted
    /// by URL.
    pub fn run(self) -> Result<Vec<SiteAsset>, String> {
        if let Some(files) = self.stored() {
            return Ok(files);
        }
        let files = typeset_html::guard::catch("while building the search index", || self.index())
            .unwrap_or_else(|crash| {
                Err(format!("search: {crash}; {}", typeset_html::guard::REPORT))
            })?;
        let mut files: Vec<SiteAsset> = files
            .into_iter()
            .map(|file| SiteAsset {
                url: format!("/{BUNDLE_DIR}/{}", crate::site::slash_path(&file.filename)),
                data: Arc::from(file.contents),
            })
            .collect();
        files.sort_by(|a, b| a.url.cmp(&b.url));
        if let Some(path) = &self.cache {
            let record = Record {
                format: FORMAT,
                key: self.key.clone(),
                files: files
                    .iter()
                    .map(|file| (file.url.clone(), file.data.to_vec()))
                    .collect(),
            };
            if let Ok(bytes) = postcard::to_allocvec(&record) {
                crate::cache::write_atomically(path.parent().expect("in a folder"), path, &bytes);
            }
        }
        Ok(files)
    }

    /// Runs Pagefind on the pages.
    fn index(&self) -> Result<Vec<pagefind::api::SyntheticFile>, String> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .map_err(|err| format!("search: cannot start: {err}"))?;
        runtime.block_on(async {
            let options = PagefindServiceConfig::builder().build();
            let mut index = PagefindIndex::new(Some(options))
                .map_err(|err| format!("search: cannot start Pagefind: {err}"))?;
            for (url, html) in &self.pages {
                index
                    .add_html_file(None, Some(format!("{}{url}", self.base)), html.to_string())
                    .await
                    .map_err(|err| format!("search: cannot index `{url}`: {err}"))?;
            }
            index
                .get_files()
                .await
                .map_err(|err| format!("search: cannot build the index: {err}"))
        })
    }
}

/// Whether `url` (relative to `base_url`) is one of the search files.
pub fn is_search_file(url: &str) -> bool {
    url.trim_start_matches('/')
        .strip_prefix(BUNDLE_DIR)
        .is_some_and(|rest| rest.starts_with('/'))
}
