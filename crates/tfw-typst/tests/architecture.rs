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

/// Guards architecture decision KR-1: our code never uses `typst-html` or the
/// `typst` facade. (`typst-realize` depends on `typst-html` internally; that
/// is allowed and checked to be unused at runtime by design.)
#[test]
fn no_direct_use_of_typst_html_or_facade() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
    for line in manifest.lines().map(str::trim) {
        assert!(
            !line.starts_with("typst-html"),
            "direct typst-html dependency: {line}"
        );
        assert!(
            !line.starts_with("typst ="),
            "direct typst facade dependency: {line}"
        );
    }
    let mut offenders = Vec::new();
    for crate_dir in std::fs::read_dir(root.join("crates")).unwrap() {
        visit(&crate_dir.unwrap().path().join("src"), &mut offenders);
    }
    assert!(
        offenders.is_empty(),
        "typst_html / typst facade used in: {offenders:?}"
    );
}

fn visit(dir: &std::path::Path, offenders: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries {
        let path = entry.unwrap().path();
        if path.is_dir() {
            visit(&path, offenders);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let text = std::fs::read_to_string(&path).unwrap();
            if text.contains("typst_html") || text.contains("use typst::") {
                offenders.push(path);
            }
        }
    }
}
