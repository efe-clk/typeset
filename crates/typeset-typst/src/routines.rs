//! Our own compiler routine table (architecture decision KR-1).
//!
//! It is identical to the one in the `typst` facade crate except that the HTML
//! native show rules of `typst-html` are replaced by our own (see `rules.rs`),
//! so semantic elements such as headings and lists survive realization. Paged
//! native rules are registered because the SVG fallback lays content out with
//! the paged target.

use std::sync::LazyLock;

use typst_library::foundations::NativeRuleMap;
use typst_library::routines::Routines;
use typst_library::{Feature, Library, LibraryBuilder};

static ROUTINES: LazyLock<Routines> = LazyLock::new(|| Routines {
    rules: || {
        let mut rules = NativeRuleMap::new();
        typst_layout::register(&mut rules);
        crate::rules::register(&mut rules);
        rules
    },
    eval_string: typst_eval::eval_string,
    eval_closure: typst_eval::eval_closure,
    realize: typst_realize::realize,
    layout_frame: typst_layout::layout_frame,
    // The `html` module (`html.elem`, `html.frame`, `html.div` …) and which
    // of its elements are MathML come from `typst-html`; its export and its
    // show rules are never used (the converter writes `HtmlElem` itself).
    html_module: typst_html::module,
    html_mathml_body: typst_html::html_mathml_body,
    // Typst colours highlighted raw text with this; typeset highlights code
    // itself (`highlight.rs`).
    html_span_filled: |content, _| content,
});

/// Builds the standard library backed by our routine table, with the
/// functions of `lib.typ` ([`crate::collation::define`]). The `html` feature
/// only adds the `html` module to the library.
pub(crate) fn library() -> Library {
    let mut library = LibraryBuilder::from_routines(&ROUTINES)
        .with_features([Feature::Html].into_iter().collect())
        .build();
    crate::collation::define(library.global.scope_mut());
    library
}
