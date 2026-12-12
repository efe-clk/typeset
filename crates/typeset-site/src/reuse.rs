//! What `typeset dev` keeps from one build to the next, to do less work.
//!
//! - A page's template runs only if what it gets has changed: a page's
//!   HTML is kept with a hash of everything that went into it (the
//!   template context, the templates and their words, and the site
//!   settings) and used again for the same hash. Writing in one page
//!   renders that page again; changing a title, which lists show,
//!   renders every page that lists it, through the context.
//!   The data files a template read are kept with the page: a change in
//!   one renders the pages again whose templates read it.
//! - Only `typeset dev` keeps one; `typeset build` always renders every page.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::data_files::DataFiles;

/// A rendered page.
struct Kept {
    /// A hash of what the template got.
    inputs: blake3::Hash,
    /// The data files (and folders of them) it read, each with its hash.
    data: Vec<(String, Option<blake3::Hash>)>,
    html: Arc<str>,
}

/// What a build left for the next one. Pass the same one to every build.
#[derive(Default)]
pub struct Reuse {
    /// Output URL → the last build's page.
    rendered: Mutex<HashMap<String, Kept>>,
    /// How many pages the last build took from here.
    reused: AtomicUsize,
}

impl std::fmt::Debug for Reuse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reuse")
            .field("reused", &self.reused())
            .finish_non_exhaustive()
    }
}

impl Reuse {
    /// How many pages the last build did not render again.
    pub fn reused(&self) -> usize {
        self.reused.load(Ordering::Relaxed)
    }
}

/// One build's use of a [`Reuse`]: the last pages, and this build's.
pub(crate) struct Renders<'a> {
    reuse: &'a Reuse,
    last: HashMap<String, Kept>,
    now: Mutex<HashMap<String, Kept>>,
    hits: AtomicUsize,
}

impl<'a> Renders<'a> {
    pub(crate) fn start(reuse: &'a Reuse) -> Self {
        let last = std::mem::take(&mut *reuse.rendered.lock().expect("not poisoned"));
        Self {
            reuse,
            last,
            now: Mutex::new(HashMap::new()),
            hits: AtomicUsize::new(0),
        }
    }

    /// The HTML of the page at `url` if it was made from `inputs`
    /// and the same data files.
    pub(crate) fn get(
        &self,
        url: &str,
        inputs: &blake3::Hash,
        data: &DataFiles,
    ) -> Option<Arc<str>> {
        let kept = self.last.get(url)?;
        let same = kept.inputs == *inputs
            && kept
                .data
                .iter()
                .all(|(name, hash)| data.hash(name) == *hash);
        same.then(|| {
            self.hits.fetch_add(1, Ordering::Relaxed);
            self.keep(url, *inputs, kept.data.clone(), kept.html.clone());
            kept.html.clone()
        })
    }

    /// Remembers the page at `url` for the next build.
    pub(crate) fn keep(
        &self,
        url: &str,
        inputs: blake3::Hash,
        data: Vec<(String, Option<blake3::Hash>)>,
        html: Arc<str>,
    ) {
        self.now
            .lock()
            .expect("not poisoned")
            .insert(url.to_owned(), Kept { inputs, data, html });
    }

    /// Leaves this build's pages, and only those, for the next one.
    pub(crate) fn finish(self) {
        *self.reuse.rendered.lock().expect("not poisoned") =
            self.now.into_inner().expect("not poisoned");
        self.reuse
            .reused
            .store(self.hits.into_inner(), Ordering::Relaxed);
    }
}
