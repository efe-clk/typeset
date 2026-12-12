//! PDF versions of pages (`[build] pdf`, frontmatter `pdf`).
//!
//! - With `[build] pdf = true` every compiled page gets one, except 404
//!   pages and pages with `pdf: false`; with it off, only pages with
//!   `pdf: true`. Generated list and term pages have none.
//! - The PDF is Typst's own output of the page, laid out by `template` of
//!   `templates/pdf.typ` of the site, else of its theme, else by
//!   `pdf-template` of `@typeset/web` (see `typeset_typst::PdfRequest`).
//! - It is published next to the page, named after its last URL segment:
//!   `/news/first/first.pdf`, the home page's `/index.pdf`. Templates find
//!   its URL in `page.pdf`.
//! - PDFs are kept in `.typeset/cache/pdf/` like Open Graph images: made again
//!   only when the page's data, a file it or the template read, or (if read)
//!   the site settings or the other pages changed.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use typeset_typst::{Diagnostic, Environment, PdfRequest, SiteData, content_hash};

use crate::cache::{Cache, Made};
use crate::config::Config;
use crate::discover::Source;
use crate::meta::PageMeta;
use crate::route;
use crate::templates::TEMPLATES_DIR;

/// The file name of the template in a templates folder.
pub const TEMPLATE: &str = "pdf.typ";

/// The site's template, else its theme's (relative to the site root);
/// `None` means the built-in one.
pub(crate) fn template(root: &Path, theme: Option<&crate::theme::Theme>) -> Option<PathBuf> {
    let site = Path::new(TEMPLATES_DIR).join(TEMPLATE);
    let themes = theme
        .map(crate::theme::Theme::dirs)
        .unwrap_or_default()
        .into_iter()
        .map(|dir| dir.join(TEMPLATES_DIR).join(TEMPLATE));
    std::iter::once(site)
        .chain(themes)
        .find(|path| root.join(path).is_file())
}

/// Whether the page gets a PDF.
pub(crate) fn wanted(source: &Source, meta: &PageMeta, config: &Config) -> bool {
    !route::is_not_found(source) && meta.pdf.unwrap_or(config.build.pdf)
}

/// Where the PDF of the page at `page_url` is published:
/// `/news/first/first.pdf`, `/index.pdf`, `/old.pdf` for `/old.html`.
pub(crate) fn url(page_url: &str) -> String {
    if let Some(folder) = page_url.strip_suffix('/') {
        let name = folder.rsplit('/').next().filter(|name| !name.is_empty());
        format!("{page_url}{}.pdf", name.unwrap_or("index"))
    } else {
        let stem = page_url.rsplit_once('.').map_or(page_url, |(stem, _)| stem);
        format!("{stem}.pdf")
    }
}

/// What a page's PDF is made from besides the files read.
pub(crate) struct Input<'a> {
    pub source: &'a Path,
    pub url: &'a str,
    pub data: &'a SiteData,
    /// `page-link` targets as written and the full URLs they lead to.
    pub links: &'a [(String, String)],
}

/// A page's PDF.
pub(crate) struct Pdf {
    pub data: Arc<[u8]>,
    pub warnings: Vec<Diagnostic>,
}

/// The PDF of a page, from the cache or made anew, with its warnings.
pub(crate) fn make(
    env: &Environment,
    template: Option<&Path>,
    cache: Option<&Cache>,
    config: &Config,
    input: &Input<'_>,
) -> Result<Pdf, Vec<Diagnostic>> {
    let key = cache_key(template, config, input);
    let index = content_hash(input.data.index.as_bytes());
    if let Some((pdf, warnings)) = cache.and_then(|cache| cache.made_get(Made::Pdf, &key, &index)) {
        return Ok(Pdf {
            data: pdf.into(),
            warnings,
        });
    }
    let rendered = env.render_pdf(&PdfRequest {
        page: input.source,
        template,
        data: input.data,
        links: input.links,
        base_url: config.base_url.as_str(),
        ident: input.url,
    });
    let pdf = rendered.output?;
    if let Some(cache) = cache
        && !rendered.used_today
    {
        let index = rendered.read_index.then_some(index.as_str());
        cache.made_put(
            Made::Pdf,
            &key,
            &rendered.dependencies,
            index,
            &pdf,
            &rendered.warnings,
        );
    }
    Ok(Pdf {
        data: pdf.into(),
        warnings: rendered.warnings,
    })
}

/// Everything the PDF depends on besides the files it read.
fn cache_key(template: Option<&Path>, config: &Config, input: &Input<'_>) -> String {
    let template = template.map_or("built-in".into(), crate::site::slash_path);
    let mut text = format!(
        "{template}\0{}\0{}\0{}\0{}\0{}\0{}",
        crate::site::slash_path(input.source),
        input.url,
        config.base_url,
        input.data.lang.as_deref().unwrap_or_default(),
        input.data.page,
        input.data.item.as_deref().unwrap_or_default(),
    );
    // The site settings are part of the key even if the template did not
    // read them: the built-in one shows the site's title.
    text.push('\0');
    text.push_str(&input.data.site);
    for (target, url) in input.links {
        text.push('\0');
        text.push_str(target);
        text.push('\0');
        text.push_str(url);
    }
    content_hash(text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::url;

    #[test]
    fn urls_follow_the_page() {
        assert_eq!(url("/"), "/index.pdf");
        assert_eq!(url("/en/"), "/en/en.pdf");
        assert_eq!(url("/news/first/"), "/news/first/first.pdf");
        assert_eq!(url("/old.html"), "/old.pdf");
    }
}
