//! What `typeset dev` keeps from one build to the next, to do less work.
//!
//! - A page's template runs only if what it gets has changed: a page's
//!   HTML is kept with a hash of everything that went into it (the
//!   template context, the templates and their words, and the site
//!   settings) and used again for the same hash. Writing in one page
//!   renders that page again; changing a title, which lists show,
//!   renders every page that lists it, through the context.
//! - Only `typeset dev` keeps one; `typeset build` always renders every page.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// What a build left for the next one. Pass the same one to every build.
#[derive(Default)]
pub struct Reuse {
    /// Output URL → (inputs, HTML) of the last build's pages.
    rendered: Mutex<HashMap<String, (blake3::Hash, Arc<str>)>>,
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
    last: HashMap<String, (blake3::Hash, Arc<str>)>,
    now: Mutex<HashMap<String, (blake3::Hash, Arc<str>)>>,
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

    /// The HTML of the page at `url` if it was made from `inputs`.
    pub(crate) fn get(&self, url: &str, inputs: &blake3::Hash) -> Option<Arc<str>> {
        let (hash, html) = self.last.get(url)?;
        (hash == inputs).then(|| {
            self.hits.fetch_add(1, Ordering::Relaxed);
            self.keep(url, *inputs, html.clone());
            html.clone()
        })
    }

    /// Remembers the page at `url` for the next build.
    pub(crate) fn keep(&self, url: &str, inputs: blake3::Hash, html: Arc<str>) {
        self.now
            .lock()
            .expect("not poisoned")
            .insert(url.to_owned(), (inputs, html));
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
