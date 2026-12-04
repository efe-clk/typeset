//! How the converter handles every element of Typst's standard library.
//!
//! The test fails when the library and the table disagree, so a Typst
//! upgrade that adds, renames or removes an element cannot slip through
//! unnoticed: the new element needs a decision here (and a mapping or a
//! snapshot in `tests/elements/`). The snapshot `tests/elements/coverage.typ`
//! uses the elements no other element test uses by name.

use std::collections::BTreeSet;

use typst_library::foundations::{Scope, Value};

/// What becomes of an element in the HTML output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Handling {
    /// Its own HTML (or its body, for layout wrappers).
    Html,
    /// Converted as part of its parent element (list items, table cells,
    /// curve segments, math inside an equation).
    Part,
    /// Drawn: inline SVG, without a warning.
    Svg,
    /// No output: configuration, introspection or print-only content.
    Nothing,
    /// Not handled yet: SVG with a warning.
    Unhandled,
}

use Handling::{Html, Nothing, Part, Svg, Unhandled};

/// Every element, by the path its constructor has in the library.
const ELEMENTS: &[(&str, Handling)] = &[
    ("align", Html),
    ("bibliography", Html),
    ("block", Html),
    ("box", Html),
    ("circle", Svg),
    ("cite", Html),
    ("colbreak", Nothing),
    ("columns", Html),
    ("curve", Svg),
    ("curve.close", Part),
    ("curve.cubic", Part),
    ("curve.line", Part),
    ("curve.move", Part),
    ("curve.quad", Part),
    ("divider", Html),
    ("document", Nothing),
    ("ellipse", Svg),
    ("emph", Html),
    ("enum", Html),
    ("enum.item", Part),
    ("figure", Html),
    ("figure.caption", Part),
    ("footnote", Html),
    ("footnote.entry", Part),
    ("grid", Html),
    ("grid.cell", Part),
    ("grid.footer", Part),
    ("grid.header", Part),
    ("grid.hline", Nothing),
    ("grid.vline", Nothing),
    ("h", Html),
    ("heading", Html),
    // 7.2: dropped, but it also ends the paragraph around it.
    ("hide", Nothing),
    ("highlight", Html),
    ("image", Html),
    ("line", Html),
    ("linebreak", Html),
    ("link", Html),
    ("list", Html),
    ("list.item", Part),
    ("math.accent", Part),
    ("math.attach", Part),
    ("math.binom", Part),
    // Drawn: MathML Core has no strike-through notation.
    ("math.cancel", Svg),
    ("math.cases", Part),
    ("math.class", Part),
    ("math.equation", Html),
    ("math.frac", Part),
    ("math.limits", Part),
    ("math.lr", Part),
    ("math.mat", Part),
    ("math.mid", Part),
    ("math.op", Part),
    ("math.overbrace", Part),
    ("math.overbracket", Part),
    ("math.overline", Part),
    ("math.overparen", Part),
    ("math.overshell", Part),
    ("math.primes", Part),
    ("math.root", Part),
    ("math.scripts", Part),
    ("math.stretch", Part),
    ("math.text", Part),
    ("math.underbrace", Part),
    ("math.underbracket", Part),
    ("math.underline", Part),
    ("math.underparen", Part),
    ("math.undershell", Part),
    ("math.vec", Part),
    ("metadata", Nothing),
    ("move", Svg),
    ("outline", Html),
    ("outline.entry", Part),
    ("overline", Html),
    ("pad", Html),
    ("page", Html),
    ("pagebreak", Nothing),
    ("par", Html),
    ("par.line", Nothing),
    ("parbreak", Html),
    // 7.2: should be hidden from assistive technology instead.
    ("pdf.artifact", Unhandled),
    // 7.2: dropped, but it also ends the paragraph around it.
    ("pdf.attach", Nothing),
    ("place", Svg),
    ("place.flush", Nothing),
    ("polygon", Svg),
    ("quote", Html),
    ("raw", Html),
    ("raw.line", Part),
    ("rect", Svg),
    ("ref", Html),
    ("repeat", Svg),
    ("rotate", Svg),
    ("scale", Svg),
    ("skew", Svg),
    ("smallcaps", Html),
    ("smartquote", Html),
    ("square", Svg),
    ("stack", Svg),
    ("strike", Html),
    ("strong", Html),
    ("sub", Html),
    ("super", Html),
    ("table", Html),
    ("table.cell", Part),
    ("table.footer", Part),
    ("table.header", Part),
    ("table.hline", Nothing),
    ("table.vline", Nothing),
    ("terms", Html),
    ("terms.item", Part),
    ("text", Html),
    ("title", Html),
    ("underline", Html),
    ("v", Html),
];

/// Collects the paths of all element constructors in `scope`.
fn elements(scope: &Scope, prefix: &str, out: &mut BTreeSet<String>) {
    for (name, binding) in scope.iter() {
        match binding.read() {
            Value::Func(func) => {
                if func.to_element().is_some() {
                    out.insert(format!("{prefix}{name}"));
                }
                if let Some(scope) = func.scope() {
                    elements(scope, &format!("{prefix}{name}."), out);
                }
            }
            Value::Module(module) => elements(module.scope(), &format!("{prefix}{name}."), out),
            _ => {}
        }
    }
}

#[test]
fn every_element_has_a_decision() {
    let library = crate::routines::library();
    let mut found = BTreeSet::new();
    elements(library.global.scope(), "", &mut found);

    let listed: BTreeSet<String> = ELEMENTS.iter().map(|(name, _)| name.to_string()).collect();
    assert_eq!(listed.len(), ELEMENTS.len(), "an element is listed twice");
    let missing: Vec<_> = found.difference(&listed).collect();
    let stale: Vec<_> = listed.difference(&found).collect();
    assert!(
        missing.is_empty() && stale.is_empty(),
        "new elements, decide how they are converted: {missing:?}; \
         elements that no longer exist: {stale:?}"
    );
}
