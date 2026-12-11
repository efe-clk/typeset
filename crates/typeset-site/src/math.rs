//! What browsers need to show MathML well (`[build] math = "mathml"`).
//!
//! - A math font: New Computer Modern Math, the font Typst uses, as WOFF2
//!   (see `assets/math/README.md`). Browsers have no good math font of
//!   their own on many systems.
//! - A small stylesheet: the font, and the rules that are the same in every
//!   equation (tables in matrices and multiline equations; a numbered block
//!   equation keeps its number on its line). Its selectors are in `:where()`
//!   so any rule of a theme wins.
//! - Both are published under `/assets/typeset/` with content hashes in their
//!   names, only if some page has MathML; only those pages load them
//!   (`page.math` in templates, used by `typeset/head.html`).

use std::sync::{Arc, LazyLock};

use typeset_typst::content_hash;

use crate::site::SiteAsset;

/// The folder of the files, relative to `base_url`.
pub const DIR: &str = "assets/typeset";

const FONT: &[u8] = include_bytes!("../assets/math/math.woff2");

/// The files, as published.
pub(crate) struct MathFiles {
    /// The URLs, relative to `base_url`.
    pub css_url: String,
    pub font_url: String,
    css: Arc<[u8]>,
    font: Arc<[u8]>,
}

impl MathFiles {
    pub(crate) fn assets(&self) -> Vec<SiteAsset> {
        vec![
            SiteAsset {
                url: self.css_url.clone(),
                data: self.css.clone(),
            },
            SiteAsset {
                url: self.font_url.clone(),
                data: self.font.clone(),
            },
        ]
    }
}

pub(crate) static FILES: LazyLock<MathFiles> = LazyLock::new(|| {
    let font_name = format!("math.{}.woff2", &content_hash(FONT)[..10]);
    let css = format!(
        "@font-face{{font-family:\"typeset math\";src:url({font_name}) format(\"woff2\");\
         font-display:swap}}\n\
         :where(math){{font-family:\"typeset math\",math}}\n\
         :where(div.math>math[display=block]){{display:inline math}}\n\
         :where(mtable){{math-style:inherit}}\n\
         :where(mtable:not(.typeset-lines)>mtr>mtd){{math-depth:auto-add;math-style:compact;\
         math-shift:compact}}\n\
         :where(mtable.typeset-lines>mtr>mtd){{padding:0}}\n"
    );
    MathFiles {
        css_url: format!("/{DIR}/math.{}.css", &content_hash(css.as_bytes())[..10]),
        font_url: format!("/{DIR}/{font_name}"),
        css: Arc::from(css.into_bytes()),
        font: Arc::from(FONT),
    }
});

/// Whether a page's HTML has MathML.
pub(crate) fn has_math(html: &str) -> bool {
    html.contains("<math")
}
