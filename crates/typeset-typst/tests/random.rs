//! Random input tests (8.2): random Typst pages, and damaged copies of real
//! ones, must never crash typeset. A page that compiles must give HTML a browser
//! reads the same way, and the same HTML every time.
//!
//! `PROPTEST_CASES=2000 cargo test --test random` runs more cases.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use proptest::prelude::*;
use typeset_typst::{Compiled, Environment, EnvironmentOptions, PackageOptions};

/// One environment for all cases; each case gets its own file.
fn env() -> &'static (Environment, PathBuf) {
    static ENV: OnceLock<(Environment, PathBuf)> = OnceLock::new();
    ENV.get_or_init(|| {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("random");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let mut options = EnvironmentOptions::new(&dir);
        options.font_dirs = vec![];
        options.packages = PackageOptions {
            dirs: vec![],
            cache: None,
            online: false,
        };
        options.now = Some(0);
        (Environment::new(&options).unwrap(), dir)
    })
}

/// What a compilation produced, for comparing two runs.
fn outcome(compiled: &Compiled) -> String {
    let mut out = match &compiled.output {
        Ok(page) => typeset_html::serialize(&page.body),
        Err(errors) => format!("{errors:?}"),
    };
    out.push_str(&format!("{:?}", compiled.warnings));
    out
}

/// Compiles on a thread with the stack `typeset build` gives its threads.
fn compile(env: &Environment, name: &str) -> Compiled {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(8 * 1024 * 1024)
            .spawn_scoped(scope, || env.compile_page(Path::new(name)))
            .unwrap()
            .join()
            .unwrap()
    })
}

/// Compiles `source` and checks the properties.
fn check(source: &str) -> Result<(), TestCaseError> {
    static CASE: AtomicUsize = AtomicUsize::new(0);
    let (env, dir) = env();
    let name = format!(
        "{}-{}.typ",
        std::thread::current().name().unwrap_or("case"),
        CASE.fetch_add(1, Ordering::Relaxed)
    );
    fs::write(dir.join(&name), source).unwrap();

    let compiled = compile(env, &name);
    if let Err(errors) = &compiled.output {
        for error in errors {
            prop_assert!(
                !error.message.starts_with("typeset crashed"),
                "{}\n--- source:\n{source}",
                error.message
            );
        }
    }
    // `raw-html` is written as given: its HTML is the page author's.
    if let Ok(page) = &compiled.output
        && !source.contains("raw-html")
    {
        let html = typeset_html::serialize(&page.body);
        let parsed = scraper::Html::parse_fragment(&html);
        prop_assert!(
            parsed.errors.is_empty(),
            "HTML parse errors {:?}\n{html}\n--- source:\n{source}",
            parsed.errors
        );
        let reserialized = parsed.root_element().inner_html();
        prop_assert_eq!(
            reserialized,
            html.replace('\u{a0}', "&nbsp;"),
            "browsers would build a different DOM\n--- source:\n{}",
            source
        );
    }

    // Again, without Typst's caches: the same result.
    comemo::evict(0);
    let again = compile(env, &name);
    prop_assert_eq!(outcome(&compiled), outcome(&again), "source:\n{}", source);
    Ok(())
}

/// Short pieces of inline content.
fn leaf() -> impl Strategy<Value = String> {
    prop_oneof![
        Just("word".to_owned()),
        Just("İğüş ünicode".to_owned()),
        Just("a < b & c > d \"q\" 'r'".to_owned()),
        Just(" ".to_owned()),
        Just("~".to_owned()),
        Just("--- ...".to_owned()),
        Just(" \\ ".to_owned()),
        Just("$x^2 + y_1$".to_owned()),
        Just("$a/b$".to_owned()),
        Just("$sqrt(x) + sum_(i=0)^n i$".to_owned()),
        Just("$cancel(x)$".to_owned()),
        Just("$x #text(red)[*red*] y$".to_owned()),
        Just("$#link(\"https://example.com\")[$a$] + #box[b]$".to_owned()),
        Just("$mat(1, 2; 3, 4)$".to_owned()),
        Just("$ lr(( a/b )) $".to_owned()),
        Just("`code`".to_owned()),
        Just("#raw(\"fn main() {}\", lang: \"rust\")".to_owned()),
        Just("#link(\"https://example.com\")".to_owned()),
        Just("<lbl>".to_owned()),
        Just("@lbl".to_owned()),
        Just("#footnote[note]".to_owned()),
        Just("#h(1em)".to_owned()),
        Just("#sym.arrow.r".to_owned()),
        Just("#emoji.face".to_owned()),
        Just("#counter(heading).display()".to_owned()),
        Just("#context counter(page).get().first()".to_owned()),
        Just("#rect(width: 2em, height: 1em)".to_owned()),
        Just("#circle(radius: 3pt, fill: blue)".to_owned()),
        Just("#image(bytes((0, 0, 0)), format: (encoding: \"rgb8\", width: 1, height: 1), alt: \"x\")".to_owned()),
        Just("#html.span(class: \"c\")[span]".to_owned()),
        Just("#html.br()".to_owned()),
        Just("#html.frame[frame]".to_owned()),
        Just("#hide[hidden]".to_owned()),
        Just("#smartquote()".to_owned()),
        Just("#datetime(year: 2024, month: 1, day: 2).display()".to_owned()),
        Just("#lorem(5)".to_owned()),
        Just("#box(fill: aqua, inset: 2pt)[boxed]".to_owned()),
    ]
}

/// Wrappers taking content: `{}` is replaced by it.
const WRAPPERS: &[&str] = &[
    "*{}*",
    "_{}_",
    "#strong[{}]",
    "#emph[{}]",
    "#underline[{}]",
    "#overline[{}]",
    "#strike[{}]",
    "#highlight[{}]",
    "#smallcaps[{}]",
    "#sub[{}]",
    "#super[{}]",
    "#text(fill: red, size: 1.2em)[{}]",
    "#text(font: \"DejaVu Sans Mono\", weight: 300)[{}]",
    "#text(lang: \"de\")[{}]",
    "#link(\"https://example.com\")[{}]",
    "#box[{}]",
    "#box(stroke: 1pt, radius: 2pt)[{}]",
    "#block(fill: luma(230), inset: 4pt)[{}]",
    "#pad(x: 1em)[{}]",
    "#align(center)[{}]",
    "#align(right + horizon)[{}]",
    "#quote[{}]",
    "#quote(block: true, attribution: [A])[{}]",
    "#footnote[{}]",
    "#hide[{}]",
    "#place(top + right)[{}]",
    "#stack(dir: ltr, [{}], [x])",
    "#rotate(10deg)[{}]",
    "#scale(50%)[{}]",
    "#move(dx: 2pt)[{}]",
    "#rect(fill: yellow)[{}]",
    "#html.div(id: \"d\")[{}]",
    "#html.details[#html.summary[s]{}]",
    "#html.frame[{}]",
    "#pdf.artifact[{}]",
    "#par(justify: true)[{}]",
    "#columns(2)[{}]",
    "#figure([{}], caption: [cap]) <lbl>",
    "#figure(table(columns: 2, [{}], [b]), caption: [t])",
    "#table(columns: 2, table.header[H][I], [{}], table.cell(colspan: 2)[wide])",
    "#grid(columns: (1fr, 2fr), [{}], [g])",
    "#math.equation(block: true, $ a = {} $)",
    "$ x = #[{}] $",
    "#[#set text(fill: green); {}]",
    "#[#show strong: emph; {}]",
    "#[#show \"word\": [W]; {}]",
    "#[#set align(center); {}]",
    "#[#set par(justify: true); {}]",
    "#[#show heading: it => it.body; {}]",
    "#[#set enum(numbering: \"a)\"); {}]",
    "#[#set list(marker: [→]); {}]",
    "#[#show math.equation: set text(blue); {}]",
];

/// Inline content: leaves, wrapped and joined.
fn inline() -> impl Strategy<Value = String> + Clone {
    leaf().prop_recursive(4, 24, 3, |inner| {
        prop_oneof![
            (0..WRAPPERS.len(), inner.clone())
                .prop_map(|(i, body)| WRAPPERS[i].replace("{}", &body)),
            prop::collection::vec(inner, 1..4).prop_map(|parts| parts.join(" ")),
        ]
    })
}

/// A block: a line or a few, starting at the beginning of a line.
fn block() -> impl Strategy<Value = String> {
    let inline = inline();
    prop_oneof![
        inline.clone(),
        inline.clone().prop_map(|s| format!("= {s}")),
        inline.clone().prop_map(|s| format!("=== {s}")),
        prop::collection::vec(inline.clone(), 1..4)
            .prop_map(|items| items.iter().map(|i| format!("- {i}\n")).collect()),
        prop::collection::vec(inline.clone(), 1..4).prop_map(|items| items
            .iter()
            .map(|i| format!("+ {i}\n  - nested\n"))
            .collect()),
        inline.clone().prop_map(|s| format!("/ Term: {s}")),
        inline.clone().prop_map(|s| format!("$ {s} $")),
        Just("```rust\nfn main() {}\n```".to_owned()),
        Just("#outline()".to_owned()),
        Just("#title()".to_owned()),
        Just("#v(1em)".to_owned()),
        Just("#line(length: 100%)".to_owned()),
        Just("#set document(title: [T])".to_owned()),
        Just("#pagebreak()".to_owned()),
        Just("#colbreak()".to_owned()),
        // Content that contains itself: an outline in a heading.
        Just("= Title #outline()".to_owned()),
    ]
}

/// A page: blocks separated by line or paragraph breaks.
fn page() -> impl Strategy<Value = String> {
    prop::collection::vec(
        (block(), prop_oneof![Just("\n"), Just("\n\n"), Just(" ")]),
        1..6,
    )
    .prop_map(|blocks| blocks.into_iter().map(|(b, sep)| b + sep).collect())
}

/// The example site's pages and the element tests, as text.
fn real_pages() -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut pages = Vec::new();
    for dir in [
        root.join("tests/elements"),
        root.join("../../examples/showcase/content"),
        root.join("../../examples/showcase/content/rehber"),
    ] {
        let mut entries: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|e| e == "typ"))
            .collect();
        entries.sort();
        pages.extend(entries.iter().map(|path| fs::read_to_string(path).unwrap()));
    }
    pages
}

/// A real page with a few random edits: a cut, a doubled piece, or a
/// character that means something in Typst.
fn damaged() -> impl Strategy<Value = String> {
    let pages = real_pages();
    let edit = (
        0..3usize,
        any::<prop::sample::Index>(),
        0..40usize,
        prop::sample::select(vec![
            "[", "]", "{", "}", "(", ")", "#", "$", "*", "_", "`", "\\", "\n", "<", ">", "@", "=",
            "\"", "//", "/*", "-", "+", ",", ";", ":",
        ]),
    );
    (
        prop::sample::select(pages),
        prop::collection::vec(edit, 1..5),
    )
        .prop_map(|(page, edits)| {
            let mut chars: Vec<char> = page.chars().collect();
            for (kind, at, len, token) in edits {
                let at = at.index(chars.len() + 1);
                let end = (at + len).min(chars.len());
                match kind {
                    0 => {
                        chars.drain(at..end);
                    }
                    1 => {
                        let piece: Vec<char> = chars[at..end].to_vec();
                        chars.splice(at..at, piece);
                    }
                    _ => {
                        chars.splice(at..at, token.chars());
                    }
                }
            }
            chars.into_iter().collect()
        })
}

proptest! {
    #[test]
    fn random_pages(source in page()) {
        check(&source)?;
    }

    #[test]
    fn damaged_pages(source in damaged()) {
        check(&source)?;
    }
}
