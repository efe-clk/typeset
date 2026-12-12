//! Open Graph images made from a Typst template (`[build] og_images`).
//!
//! - Every page without its own frontmatter `image` gets one, except 404
//!   pages. Generated list and term pages keep `[seo] image`.
//! - The template is `templates/og.typ` of the site, else of its theme, else
//!   the one built into typeset. It reads the page like a page does
//!   (`page()`, `site`, `pages()` of `@typeset/web`) and is laid out on a
//!   600 × 315 pt page by default, which becomes a 1200 × 630 px PNG.
//! - The image is published at `/og/<page URL>.<hash>.png`
//!   (`/og/news/first.1a2b3c4d5e.png`, the home page at
//!   `/og/index.<hash>.png`); the content hash in the name lets servers
//!   keep it for good.
//! - Images are kept in `.typeset/cache/og/` with every file the template read;
//!   one is made again only when the page's data, the site settings, a file
//!   it read or (if it read them) the other pages changed.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use typeset_typst::{Diagnostic, Environment, SiteData, content_hash};

use crate::cache::{Cache, Made};
use crate::templates::TEMPLATES_DIR;

/// The folder of the images, relative to `base_url`.
pub const OG_DIR: &str = "og";
/// The file name of the template in a templates folder.
pub const TEMPLATE: &str = "og.typ";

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

/// An image made for a page.
pub(crate) struct OgImage {
    /// Where it is published, relative to `base_url`.
    pub url: String,
    pub png: Arc<[u8]>,
    pub warnings: Vec<Diagnostic>,
}

/// The image of the page at `page_url`, from the cache or made anew.
pub(crate) fn image(
    env: &Environment,
    template: Option<&Path>,
    cache: Option<&Cache>,
    page_url: &str,
    data: &SiteData,
) -> Result<OgImage, Vec<Diagnostic>> {
    let key = cache_key(template, data);
    let index = content_hash(data.index.as_bytes());
    if let Some((png, warnings)) =
        cache.and_then(|cache| cache.made_get(Made::OgImage, &key, &index))
    {
        return Ok(OgImage {
            url: url(page_url, &png),
            png: png.into(),
            warnings,
        });
    }
    let rendered = env.render_og_image(template, data);
    let png = rendered.output?;
    if let Some(cache) = cache
        && !rendered.used_today
    {
        let index = rendered.read_index.then_some(index.as_str());
        cache.made_put(
            Made::OgImage,
            &key,
            &rendered.dependencies,
            index,
            &png,
            &rendered.warnings,
        );
    }
    Ok(OgImage {
        url: url(page_url, &png),
        png: png.into(),
        warnings: rendered.warnings,
    })
}

/// What the image depends on besides the files the template read.
fn cache_key(template: Option<&Path>, data: &SiteData) -> String {
    let template = template.map_or("built-in".into(), crate::site::slash_path);
    let lang = data.lang.as_deref().unwrap_or_default();
    let item = data.item.as_deref().unwrap_or_default();
    content_hash(format!("{template}\0{lang}\0{}\0{}\0{item}", data.site, data.page).as_bytes())
}

/// `/og/news/first.1a2b3c4d5e.png` for the page `/news/first/`.
fn url(page_url: &str, png: &[u8]) -> String {
    let name = page_url.trim_matches('/');
    let name = if name.is_empty() { "index" } else { name };
    let hash = content_hash(png);
    format!("/{OG_DIR}/{name}.{}.png", &hash[..10])
}

#[cfg(test)]
mod tests {
    use super::url;

    #[test]
    fn urls_follow_the_page() {
        assert!(url("/", b"x").starts_with("/og/index."));
        assert!(url("/en/", b"x").starts_with("/og/en."));
        assert!(url("/news/first/", b"x").starts_with("/og/news/first."));
        assert!(url("/news/first/", b"x").ends_with(".png"));
        assert_eq!(url("/a/", b"x").len(), "/og/a.".len() + 10 + ".png".len());
    }
}
