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
