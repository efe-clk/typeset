//! The page cache: `.tfw/cache/pages/`.
//!
//! A compiled page is stored with every file it read (path and content
//! hash). It is used again only if:
//!
//! - the environment's fingerprint is the same (same `tfw` executable,
//!   fonts and package locations),
//! - every file it read still has the same contents, and
//! - if it read the site settings (`site` of `@tfw/web`), they are the same.
//!
//! Pages that read other pages' data (`page()`, `pages()`, `collection()`,
//! `terms()`), asked for the current date, or failed are never stored. A
//! broken or outdated record is ignored and the page compiled again; the
//! cache can make a build faster, never different.
//!
//! Open Graph images (`.tfw/cache/og/`, see [`crate::og`]) are kept the same
//! way, by a key of everything they are made from besides files: the files
//! the template read are checked like a page's, and the other pages' data
//! only if the template read it.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use tfw_html::Node;
use tfw_typst::{Asset, Dependency, Diagnostic, Page, content_hash};

use crate::discover::Source;
use crate::site::slash_path;

/// The cache folder, relative to the site root.
pub const CACHE_DIR: &str = ".tfw/cache";

/// Changes whenever the record layout changes.
const FORMAT: u32 = 1;

#[derive(Serialize, Deserialize)]
struct Record {
    format: u32,
    fingerprint: String,
    /// The page's source, relative to the site root.
    source: String,
    /// The hash of the site settings, if the page read them.
    site: Option<String>,
    dependencies: Vec<Dependency>,
    body: Vec<Node>,
    assets: Vec<(String, Vec<u8>)>,
    /// The frontmatter as JSON (the binary format cannot hold free JSON).
    frontmatter: String,
    warnings: Vec<Diagnostic>,
}

/// A stored Open Graph image.
#[derive(Serialize, Deserialize)]
struct OgRecord {
    format: u32,
    fingerprint: String,
    key: String,
    dependencies: Vec<Dependency>,
    /// The hash of all pages' data, if the template read it.
    index: Option<String>,
    png: Vec<u8>,
    warnings: Vec<Diagnostic>,
}

/// What is stored with a page besides the page itself.
pub(crate) struct Details<'a> {
    pub warnings: &'a [Diagnostic],
    pub dependencies: &'a [Dependency],
    pub read_site: bool,
}

/// A page taken from the cache.
pub(crate) struct Hit {
    pub page: Page,
    pub warnings: Vec<Diagnostic>,
}

/// The cache, for one build.
pub(crate) struct Cache {
    dir: PathBuf,
    og_dir: PathBuf,
    fingerprint: String,
    site: String,
    /// Hashes of files already looked at in this build.
    hashes: Mutex<HashMap<PathBuf, Option<String>>>,
    hits: AtomicU64,
    /// The Open Graph records this build used or wrote.
    og_used: Mutex<HashSet<PathBuf>>,
}

impl Cache {
    /// The cache of the site at `root`; `site_json` is what `site` gives
    /// pages.
    pub(crate) fn new(root: &Path, fingerprint: &str, site_json: &str) -> Self {
        Self {
            dir: root.join(CACHE_DIR).join("pages"),
            og_dir: root.join(CACHE_DIR).join("og"),
            fingerprint: fingerprint.to_owned(),
            site: content_hash(site_json.as_bytes()),
            hashes: Mutex::new(HashMap::new()),
            hits: AtomicU64::new(0),
            og_used: Mutex::new(HashSet::new()),
        }
    }

    /// How many pages came from the cache.
    pub(crate) fn hits(&self) -> u64 {
        self.hits.load(Ordering::Relaxed)
    }

    fn record_path(&self, source: &Source) -> PathBuf {
        let name = content_hash(slash_path(&source.path).as_bytes());
        self.dir.join(format!("{}.bin", &name[..32]))
    }

    /// The cached page, if it is still valid.
    pub(crate) fn get(&self, source: &Source) -> Option<Hit> {
        let bytes = fs::read(self.record_path(source)).ok()?;
        let record: Record = postcard::from_bytes(&bytes).ok()?;
        let valid = record.format == FORMAT
            && record.fingerprint == self.fingerprint
            && record.source == slash_path(&source.path)
            && record.site.as_ref().is_none_or(|site| *site == self.site)
            && record
                .dependencies
                .iter()
                .all(|dep| self.hash(&dep.path).as_ref() == Some(&dep.hash));
        if !valid {
            return None;
        }
        let frontmatter = serde_json::from_str(&record.frontmatter).ok()?;
        self.hits.fetch_add(1, Ordering::Relaxed);
        Some(Hit {
            page: Page {
                body: record.body,
                assets: record
                    .assets
                    .into_iter()
                    .map(|(src, data)| Asset {
                        src,
                        data: data.into(),
                    })
                    .collect(),
                frontmatter,
            },
            warnings: record.warnings,
        })
    }

    /// Stores a freshly compiled page. The caller leaves out pages that may
    /// not be cached (see the module documentation). Failing to write only
    /// means the page is compiled again next time.
    pub(crate) fn put(&self, source: &Source, page: &Page, details: &Details<'_>) {
        let record = Record {
            format: FORMAT,
            fingerprint: self.fingerprint.clone(),
            source: slash_path(&source.path),
            site: details.read_site.then(|| self.site.clone()),
            dependencies: details.dependencies.to_vec(),
            body: page.body.clone(),
            assets: page
                .assets
                .iter()
                .map(|asset| (asset.src.clone(), asset.data.to_vec()))
                .collect(),
            frontmatter: serde_json::Value::Object(page.frontmatter.clone()).to_string(),
            warnings: details.warnings.to_vec(),
        };
        let Ok(bytes) = postcard::to_stdvec(&record) else {
            return;
        };
        write_atomically(&self.dir, &self.record_path(source), &bytes);
    }

    fn og_path(&self, key: &str) -> PathBuf {
        self.og_dir.join(format!("{}.bin", &key[..32]))
    }

    /// The stored Open Graph image with `key` and its warnings, if still
    /// valid; `index` is the hash of all pages' data now.
    pub(crate) fn og_get(&self, key: &str, index: &str) -> Option<(Vec<u8>, Vec<Diagnostic>)> {
        let path = self.og_path(key);
        self.og_used
            .lock()
            .expect("not poisoned")
            .insert(path.clone());
        let bytes = fs::read(path).ok()?;
        let record: OgRecord = postcard::from_bytes(&bytes).ok()?;
        let valid = record.format == FORMAT
            && record.fingerprint == self.fingerprint
            && record.key == key
            && record.index.as_deref().is_none_or(|hash| hash == index)
            && record
                .dependencies
                .iter()
                .all(|dep| self.hash(&dep.path).as_ref() == Some(&dep.hash));
        valid.then_some((record.png, record.warnings))
    }

    /// Stores an Open Graph image; `index` is the hash of all pages' data if
    /// the template read it.
    pub(crate) fn og_put(
        &self,
        key: &str,
        dependencies: &[Dependency],
        index: Option<&str>,
        png: &[u8],
        warnings: &[Diagnostic],
    ) {
        let record = OgRecord {
            format: FORMAT,
            fingerprint: self.fingerprint.clone(),
            key: key.to_owned(),
            dependencies: dependencies.to_vec(),
            index: index.map(str::to_owned),
            png: png.to_vec(),
            warnings: warnings.to_vec(),
        };
        if let Ok(bytes) = postcard::to_stdvec(&record) {
            write_atomically(&self.og_dir, &self.og_path(key), &bytes);
        }
    }

    /// Removes the Open Graph records this build did not use: those of
    /// pages that changed or are gone.
    pub(crate) fn og_prune(&self) {
        let used = self.og_used.lock().expect("not poisoned");
        let Ok(entries) = fs::read_dir(&self.og_dir) else {
            return;
        };
        for entry in entries.flatten() {
            if !used.contains(&entry.path()) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    /// The content hash of a file, once per build.
    fn hash(&self, path: &Path) -> Option<String> {
        if let Some(hash) = self.hashes.lock().expect("not poisoned").get(path) {
            return hash.clone();
        }
        let hash = fs::read(path).ok().map(|bytes| content_hash(&bytes));
        self.hashes
            .lock()
            .expect("not poisoned")
            .insert(path.to_owned(), hash.clone());
        hash
    }
}

/// Writes a record next to `path` and renames it, so a reader never sees
/// half a record. Failing only means the work is done again next time.
fn write_atomically(dir: &Path, path: &Path, bytes: &[u8]) {
    let temp = path.with_extension(format!("tmp{}", std::process::id()));
    let written = fs::create_dir_all(dir)
        .and_then(|()| fs::write(&temp, bytes))
        .and_then(|()| fs::rename(&temp, path));
    if written.is_err() {
        let _ = fs::remove_file(&temp);
    }
}
