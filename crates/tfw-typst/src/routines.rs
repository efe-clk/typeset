//! Our own compiler routine table (architecture decision KR-1).
//!
//! It is identical to the one in the `typst` facade crate except that the HTML
//! native show rules of `typst-html` are replaced by our own (see `rules.rs`),
//! so semantic elements such as headings and lists survive realization. Paged
//! native rules are registered because the SVG fallback lays content out with
//! the paged target.

use std::sync::LazyLock;

use typst_library::foundations::{Module, NativeRuleMap, Scope};
use typst_library::routines::Routines;
use typst_library::{Library, LibraryBuilder};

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
    // The `html` module is only defined when the HTML feature is enabled,
    // which we never do. These exist only to satisfy the routine table.
    html_module: || Module::new("html", Scope::new()),
    html_mathml_body: |_, _| None,
    html_span_filled: |content, _| content,
});

/// Builds the standard library backed by our routine table.
pub(crate) fn library() -> Library {
    LibraryBuilder::from_routines(&ROUTINES).build()
}
