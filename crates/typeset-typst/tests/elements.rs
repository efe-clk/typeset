//! Golden tests: every `tests/elements/*.typ` is compiled and its HTML and
//! diagnostics are compared with the stored snapshot. Review and accept
//! changes with `cargo insta review` (or `INSTA_UPDATE=always cargo test`).
//!
//! Every output must also survive an HTML5 parse/serialize round trip
//! unchanged, which proves it is valid and that browsers build exactly the
//! DOM we intended (FOG-5).

use std::fmt::Write;
use std::path::Path;

use typeset_typst::{Diagnostic, Environment, EnvironmentOptions, PackageOptions};

#[test]
fn elements() {
    insta::glob!("elements/*.typ", |path| {
        insta::assert_snapshot!(render(path));
    });
}

fn render(path: &Path) -> String {
    let mut options = EnvironmentOptions::new(path.parent().unwrap());
    options.font_dirs = vec![];
    options.packages = PackageOptions {
        dirs: vec![],
        cache: None,
        online: false,
    };
    options.now = Some(0);
    let env = Environment::new(&options).unwrap();
    let compiled = env.compile_page(Path::new(path.file_name().unwrap()));

    let mut out = String::new();
    match compiled.output {
        Ok(page) => {
            let html = typeset_html::serialize(&page.body);
            assert_round_trips(&html, path);
            out.push_str(&html);
            for island in &page.islands {
                let at = island
                    .location
                    .as_ref()
                    .map_or(String::new(), |l| format!(" ({}:{})", l.line, l.column));
                write!(
                    out,
                    "\n--- island{at}: {} {} {:?}",
                    island.script, island.props, island.load
                )
                .unwrap();
            }
        }
        Err(errors) => {
            out.push_str("COMPILATION FAILED");
            for error in &errors {
                write_diagnostic(&mut out, "error", error);
            }
        }
    }
    for warning in &compiled.warnings {
        write_diagnostic(&mut out, "warning", warning);
    }
    out
}

fn write_diagnostic(out: &mut String, kind: &str, diag: &Diagnostic) {
    let at = diag
        .location
        .as_ref()
        .map_or(String::new(), |l| format!(" ({}:{})", l.line, l.column));
    write!(out, "\n--- {kind}{at}: {}", diag.message).unwrap();
}

fn assert_round_trips(html: &str, path: &Path) {
    let parsed = scraper::Html::parse_fragment(html);
    assert!(
        parsed.errors.is_empty(),
        "{}: HTML parse errors {:?}\n{html}",
        path.display(),
        parsed.errors
    );
    let reserialized = parsed.root_element().inner_html();
    // html5ever writes U+00A0 as an entity; we write the character itself.
    let ours = html.replace('\u{a0}', "&nbsp;");
    assert_eq!(
        reserialized,
        ours,
        "{}: browsers would build a different DOM",
        path.display()
    );
}
