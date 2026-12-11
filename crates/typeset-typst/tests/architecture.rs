//! Guards architecture decision KR-3: every Typst crate is pinned to one exact version.

use std::collections::BTreeSet;

#[test]
fn typst_crates_are_pinned_to_one_exact_version() {
    let manifest = include_str!("../../../Cargo.toml");
    let mut versions = BTreeSet::new();
    for line in manifest.lines().map(str::trim) {
        if !line.starts_with("typst-") {
            continue;
        }
        let (name, spec) = line.split_once('=').expect("dependency line has `=`");
        let start = spec.find('"').expect("version is quoted") + 1;
        let end = start + spec[start..].find('"').expect("version is quoted");
        let version = &spec[start..end];
        assert!(
            version.starts_with('='),
            "{} must be pinned with `=x.y.z`, found `{version}`",
            name.trim()
        );
        versions.insert(version.to_owned());
    }
    assert!(!versions.is_empty(), "no typst-* dependencies found");
    assert_eq!(
        versions.len(),
        1,
        "all typst-* crates must share one version: {versions:?}"
    );
}

/// What our code may use from `typst-html` (KR-1, 7.7): the `html` module
/// and its element definitions, and whether an element is MathML. Never its
/// HTML export or its show rules: typeset writes the HTML itself.
const TYPST_HTML_ALLOWED: &[&str] = &["module", "html_mathml_body", "HtmlElem", "FrameElem"];

/// Guards architecture decision KR-1: our code never uses the `typst` facade,
/// and uses `typst-html` only for what `TYPST_HTML_ALLOWED` lists, only in
/// `typeset-typst`.
#[test]
fn no_direct_use_of_typst_html_or_facade() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
    for line in manifest.lines().map(str::trim) {
        assert!(
            !line.starts_with("typst ="),
            "direct typst facade dependency: {line}"
        );
    }
    let mut offenders = Vec::new();
    for crate_dir in std::fs::read_dir(root.join("crates")).unwrap() {
        let crate_dir = crate_dir.unwrap().path();
        let html_allowed = crate_dir.ends_with("typeset-typst");
        visit(&crate_dir.join("src"), html_allowed, &mut offenders);
    }
    assert!(
        offenders.is_empty(),
        "typst_html / typst facade used in: {offenders:?}"
    );
}

fn visit(dir: &std::path::Path, html_allowed: bool, offenders: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries {
        let path = entry.unwrap().path();
        if path.is_dir() {
            visit(&path, html_allowed, offenders);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let text = std::fs::read_to_string(&path).unwrap();
            if text.contains("use typst::") {
                offenders.push(format!("{}: typst facade", path.display()));
            }
            for name in typst_html_names(&text) {
                if !html_allowed || !TYPST_HTML_ALLOWED.contains(&name.as_str()) {
                    offenders.push(format!("{}: typst_html::{name}", path.display()));
                }
            }
        }
    }
}

/// The names used from `typst_html` in `text`: `typst_html::name` and
/// `typst_html::{a, b}`.
fn typst_html_names(text: &str) -> Vec<String> {
    let mut names = Vec::new();
    for (index, _) in text.match_indices("typst_html") {
        let rest = &text[index + "typst_html".len()..];
        let Some(rest) = rest.strip_prefix("::") else {
            // A mention in a comment or the bare crate name.
            names.push(String::new());
            continue;
        };
        let list = match rest.strip_prefix('{') {
            Some(list) => &list[..list.find('}').unwrap_or(list.len())],
            None => rest,
        };
        let parts: Vec<&str> = if rest.starts_with('{') {
            list.split(',').collect()
        } else {
            vec![list]
        };
        for part in parts {
            let name: String = part
                .trim()
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            if !name.is_empty() {
                names.push(name);
            }
        }
    }
    names
}

#[test]
fn typst_html_names_are_found() {
    assert_eq!(
        typst_html_names("use typst_html::{FrameElem, HtmlElem};\nx: typst_html::module,"),
        ["FrameElem", "HtmlElem", "module"]
    );
    assert_eq!(typst_html_names("typst_html::tag::span"), ["tag"]);
}
