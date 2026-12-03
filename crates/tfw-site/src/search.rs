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
//! - `[build] search = false` turns it off.

use std::sync::Arc;

use pagefind::api::PagefindIndex;
use pagefind::options::PagefindServiceConfig;

use crate::config::Config;
use crate::data;
use crate::render::RenderedPage;
use crate::site::SiteAsset;

/// The folder of the search files, relative to `base_url`.
pub const BUNDLE_DIR: &str = "pagefind";

/// The search files for `pages`.
pub(crate) fn index(config: &Config, pages: &[RenderedPage]) -> Result<Vec<SiteAsset>, String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .map_err(|err| format!("search: cannot start: {err}"))?;
    let base = data::base_path(config);
    runtime.block_on(async {
        let options = PagefindServiceConfig::builder().build();
        let mut index = PagefindIndex::new(Some(options))
            .map_err(|err| format!("search: cannot start Pagefind: {err}"))?;
        for page in pages.iter().filter(|page| page.search) {
            index
                .add_html_file(None, Some(format!("{base}{}", page.url)), page.html.clone())
                .await
                .map_err(|err| format!("search: cannot index `{}`: {err}", page.url))?;
        }
        let mut files = index
            .get_files()
            .await
            .map_err(|err| format!("search: cannot build the index: {err}"))?;
        files.sort_by(|a, b| a.filename.cmp(&b.filename));
        Ok(files
            .into_iter()
            .map(|file| SiteAsset {
                url: format!("/{BUNDLE_DIR}/{}", crate::site::slash_path(&file.filename)),
                data: Arc::from(file.contents),
            })
            .collect())
    })
}
