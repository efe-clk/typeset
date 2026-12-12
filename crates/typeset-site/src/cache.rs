//! The page cache: `.typeset/cache/pages/`.
//!
//! A compiled page is stored with every file it read (path and content
//! hash). It is used again only if:
//!
//! - the environment's fingerprint is the same (same `typeset` executable,
//!   fonts and package locations),
//! - every file it read still has the same contents, and
//! - if it read the site settings (`site` of `@typeset/web`), they are the same.
//!
//! A page that read the site data (`page()`, `pages()`, `collection()`,
//! `terms()`) is stored with a hash of that data, and used again only for
//! the same data. Before the data is final (the first pass, see
//! [`crate::site::Site::compile`]), its record stands in provisionally: the
//! page goes to the next pass like a compiled one, which checks it against
//! the final data. Pages that asked for the current date, or failed, are
//! never stored. A broken or outdated record is ignored and the page
//! compiled again; the cache can make a build faster, never different.
//!
//! Open Graph images (`.typeset/cache/og/`, see [`crate::og`]) and PDF versions
//! of pages (`.typeset/cache/pdf/`, see [`crate::pdf`]) are kept the same way, by
//! a key of everything they are made from besides files: the files
//! the template read are checked like a page's, and the other pages' data
//! only if the template read it.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use typeset_html::Node;
use typeset_typst::{Asset, Dependency, Diagnostic, Island, Page, SiteData, content_hash};

use crate::discover::Source;
use crate::site::slash_path;

/// The cache folder, relative to the site root.
pub const CACHE_DIR: &str = ".typeset/cache";

/// The working folder of TypeScript (`typeset_assets::Options::scripts_dir`).
pub const SCRIPTS_DIR: &str = ".typeset/scripts";

/// Changes whenever the record layout changes.
const FORMAT: u32 = 3;

#[derive(Serialize, Deserialize)]
struct Record {
    format: u32,
    fingerprint: String,
    /// See [`identity`].
    source: String,
    /// The hash of the site settings, if the page read them.
    site: Option<String>,
    /// The hash of the site data, if the page read it ([`data_hash`]).
    index: Option<String>,
    dependencies: Vec<Dependency>,
    body: Vec<Node>,
    assets: Vec<(String, Vec<u8>)>,
    /// The frontmatter as JSON (the binary format cannot hold free JSON).
    frontmatter: String,
    islands: Vec<Island>,
    warnings: Vec<Diagnostic>,
}

/// A stored file made from a Typst template.
#[derive(Serialize, Deserialize)]
struct MadeRecord {
    format: u32,
    fingerprint: String,
    key: String,
    dependencies: Vec<Dependency>,
    /// The hash of all pages' data, if the template read it.
    index: Option<String>,
    data: Vec<u8>,
    warnings: Vec<Diagnostic>,
}

/// Files made from Typst templates, each kind in its own folder.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Made {
    /// `.typeset/cache/og/`
    OgImage,
    /// `.typeset/cache/pdf/`
    Pdf,
}

/// The records of one kind of made file.
struct Store {
    dir: PathBuf,
    /// The records this build used or wrote.
    used: Mutex<HashSet<PathBuf>>,
}

impl Store {
    fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            used: Mutex::new(HashSet::new()),
        }
    }

    fn path(&self, key: &str) -> PathBuf {
        self.dir.join(format!("{}.bin", &key[..32]))
    }
}

/// What the record of `source` must be of: its file, and for a page made from
/// data its template and item.
fn identity(source: &Source) -> String {
    let path = slash_path(&source.path);
    match &source.item {
        None => path,
        Some(item) => format!(
            "{path}\0{}\0{}",
            slash_path(&item.template),
            content_hash(item.value.as_bytes())
        ),
    }
}

/// What is stored with a page besides the page itself.
pub(crate) struct Details<'a> {
    pub warnings: &'a [Diagnostic],
    pub dependencies: &'a [Dependency],
    pub read_site: bool,
    /// The data the page was compiled with, if it read it.
    pub read_data: Option<&'a SiteData>,
}

/// A hash of the site data a page reads: its own and all pages'.
pub(crate) fn data_hash(data: &SiteData) -> String {
    let mut hasher = blake3::Hasher::new();
    for part in [&data.page, &data.index] {
        hasher.update(&(part.len() as u64).to_le_bytes());
        hasher.update(part.as_bytes());
    }
    hasher.finalize().to_hex().to_string()
}

/// A page taken from the cache.
pub(crate) struct Hit {
    pub page: Page,
    pub warnings: Vec<Diagnostic>,
    /// Whether the page read the site data: checked against `data`, or
    /// standing in provisionally.
    pub read_index: bool,
}

/// The cache, for one build.
pub(crate) struct Cache {
    dir: PathBuf,
    og: Store,
    pdf: Store,
    fingerprint: String,
    site: String,
    /// Hashes of files already looked at in this build.
    hashes: Mutex<HashMap<PathBuf, Option<String>>>,
    hits: AtomicU64,
}

impl Cache {
    /// The cache of the site at `root`; `site_json` is what `site` gives
    /// pages, `data` the data files' hashes
    /// ([`typeset_typst::Environment::data_hashes`]).
    pub(crate) fn new(
        root: &Path,
        fingerprint: &str,
        site_json: &str,
        data: &[(PathBuf, String)],
    ) -> Self {
        Self {
            dir: root.join(CACHE_DIR).join("pages"),
            og: Store::new(root.join(CACHE_DIR).join("og")),
            pdf: Store::new(root.join(CACHE_DIR).join("pdf")),
            fingerprint: fingerprint.to_owned(),
            site: content_hash(site_json.as_bytes()),
            hashes: Mutex::new(
                data.iter()
                    .map(|(path, hash)| (path.clone(), Some(hash.clone())))
                    .collect(),
            ),
            hits: AtomicU64::new(0),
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

    /// The cached page, if it is still valid. A page that read the site
    /// data needs the same `data`, or `None` for a provisional stand-in.
    pub(crate) fn get(&self, source: &Source, data: Option<&SiteData>) -> Option<Hit> {
        let bytes = fs::read(self.record_path(source)).ok()?;
        let record: Record = postcard::from_bytes(&bytes).ok()?;
        let valid = record.format == FORMAT
            && record.fingerprint == self.fingerprint
            && record.source == identity(source)
            && record.site.as_ref().is_none_or(|site| *site == self.site)
            && record
                .index
                .as_ref()
                .is_none_or(|index| data.is_none_or(|data| *index == data_hash(data)))
            && record
                .dependencies
                .iter()
                .all(|dep| self.hash(&dep.path).as_ref() == Some(&dep.hash));
        if !valid {
            return None;
        }
        let frontmatter = serde_json::from_str(&record.frontmatter).ok()?;
        // A provisional stand-in is counted when the next pass checks it.
        if record.index.is_none() || data.is_some() {
            self.hits.fetch_add(1, Ordering::Relaxed);
        }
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
                islands: record.islands,
            },
            warnings: record.warnings,
            read_index: record.index.is_some(),
        })
    }

    /// Stores a freshly compiled page. The caller leaves out pages that may
    /// not be cached (see the module documentation). Failing to write only
    /// means the page is compiled again next time.
    pub(crate) fn put(&self, source: &Source, page: &Page, details: &Details<'_>) {
        let record = Record {
            format: FORMAT,
            fingerprint: self.fingerprint.clone(),
            source: identity(source),
            site: details.read_site.then(|| self.site.clone()),
            index: details.read_data.map(data_hash),
            dependencies: details.dependencies.to_vec(),
            body: page.body.clone(),
            assets: page
                .assets
                .iter()
                .map(|asset| (asset.src.clone(), asset.data.to_vec()))
                .collect(),
            frontmatter: serde_json::Value::Object(page.frontmatter.clone()).to_string(),
            islands: page.islands.clone(),
            warnings: details.warnings.to_vec(),
        };
        let Ok(bytes) = postcard::to_stdvec(&record) else {
            return;
        };
        write_atomically(&self.dir, &self.record_path(source), &bytes);
    }

    fn store(&self, kind: Made) -> &Store {
        match kind {
            Made::OgImage => &self.og,
            Made::Pdf => &self.pdf,
        }
    }

    /// The stored file of `kind` with `key` and its warnings, if still
    /// valid; `index` is the hash of all pages' data now.
    pub(crate) fn made_get(
        &self,
        kind: Made,
        key: &str,
        index: &str,
    ) -> Option<(Vec<u8>, Vec<Diagnostic>)> {
        let store = self.store(kind);
        let path = store.path(key);
        store
            .used
            .lock()
            .expect("not poisoned")
            .insert(path.clone());
        let bytes = fs::read(path).ok()?;
        let record: MadeRecord = postcard::from_bytes(&bytes).ok()?;
        let valid = record.format == FORMAT
            && record.fingerprint == self.fingerprint
            && record.key == key
            && record.index.as_deref().is_none_or(|hash| hash == index)
            && record
                .dependencies
                .iter()
                .all(|dep| self.hash(&dep.path).as_ref() == Some(&dep.hash));
        valid.then_some((record.data, record.warnings))
    }

    /// Stores a made file; `index` is the hash of all pages' data if its
    /// template read it.
    pub(crate) fn made_put(
        &self,
        kind: Made,
        key: &str,
        dependencies: &[Dependency],
        index: Option<&str>,
        data: &[u8],
        warnings: &[Diagnostic],
    ) {
        let record = MadeRecord {
            format: FORMAT,
            fingerprint: self.fingerprint.clone(),
            key: key.to_owned(),
            dependencies: dependencies.to_vec(),
            index: index.map(str::to_owned),
            data: data.to_vec(),
            warnings: warnings.to_vec(),
        };
        if let Ok(bytes) = postcard::to_stdvec(&record) {
            let store = self.store(kind);
            write_atomically(&store.dir, &store.path(key), &bytes);
        }
    }

    /// Removes the records of `kind` this build did not use: those of pages
    /// that changed or are gone.
    pub(crate) fn made_prune(&self, kind: Made) {
        let store = self.store(kind);
        let used = store.used.lock().expect("not poisoned");
        let Ok(entries) = fs::read_dir(&store.dir) else {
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
pub(crate) fn write_atomically(dir: &Path, path: &Path, bytes: &[u8]) {
    let temp = path.with_extension(format!("tmp{}", std::process::id()));
    let written = fs::create_dir_all(dir)
        .and_then(|()| fs::write(&temp, bytes))
        .and_then(|()| fs::rename(&temp, path));
    if written.is_err() {
        let _ = fs::remove_file(&temp);
    }
}
