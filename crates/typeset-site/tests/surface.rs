//! `docs/reference/surface.md` lists every `site.toml` key, every
//! `_collection.toml` and `_from_data.toml` key, every frontmatter field and every name of
//! `@typeset/web`: the names are read from the code, so a new one that the
//! page does not list breaks this test.

use typeset_site::collections::CollectionConfig;
use typeset_site::from_data::FromData;
use typeset_site::{Config, ConfigError, LoadOptions};

const SURFACE: &str = include_str!("../../../docs/reference/surface.md");
const WEB_PACKAGE: &str = include_str!("../../typeset-typst/src/typeset_pkg/web/0.1.0/lib.typ");

/// The part of the page under the heading `## <title>`, up to the next one.
fn section(title: &str) -> &'static str {
    let start = SURFACE
        .find(&format!("\n## {title}\n"))
        .unwrap_or_else(|| panic!("no section `{title}`"));
    let rest = &SURFACE[start + 1..];
    let end = rest[3..].find("\n## ").map_or(rest.len(), |end| end + 3);
    &rest[..end]
}

/// The names serde expects, from its "unknown field" message: "unknown
/// field `zzz`, expected one of `a`, `b`" (or "expected `a` or `b`").
fn expected_fields(message: &str) -> Vec<String> {
    let (_, expected) = message
        .split_once("expected")
        .unwrap_or_else(|| panic!("not an unknown-field error: {message}"));
    let expected = expected.lines().next().unwrap_or_default();
    expected
        .split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// The keys of the table of `site.toml` that `toml` (with `zzz = 1` in it)
/// is parsed into.
fn site_keys(toml: &str) -> Vec<String> {
    let text = format!("title = \"T\"\nbase_url = \"https://example.com\"\n{toml}");
    match Config::parse(&text, &LoadOptions::default()) {
        Err(ConfigError::Invalid { message, .. }) => expected_fields(&message),
        other => panic!("`zzz` was accepted: {other:?}"),
    }
}

fn assert_listed(section: &str, names: impl IntoIterator<Item = String>) {
    let text = self::section(section);
    let missing: Vec<String> = names
        .into_iter()
        .filter(|name| !text.contains(&format!("| `{name}` |")))
        .collect();
    assert!(
        missing.is_empty(),
        "docs/reference/surface.md, section `{section}`, does not list: {missing:?}"
    );
}

#[test]
fn site_toml_keys_are_listed() {
    let mut keys = site_keys("zzz = 1\n");
    assert!(keys.contains(&"build".to_owned()), "{keys:?}");
    // Checked by hand in `Raw`; not a key of its own.
    keys.retain(|key| key != "_env");
    for (prefix, toml) in [
        ("build", "[build]\nzzz = 1\n"),
        ("images", "[images]\nzzz = 1\n"),
        ("feeds", "[feeds]\nzzz = 1\n"),
        ("seo", "[seo]\nzzz = 1\n"),
        ("scripts", "[scripts]\nzzz = 1\n"),
        ("hooks", "[hooks]\nzzz = 1\n"),
        ("lang.<dil>", "[lang.en]\nzzz = 1\n"),
        ("taxonomies.<ad>", "[taxonomies.tags]\nzzz = 1\n"),
        (
            "menu.<ad>[]",
            "[menu]\nmain = [{ title = \"A\", url = \"/\", zzz = 1 }]\n",
        ),
    ] {
        let nested = site_keys(toml);
        assert!(!nested.is_empty(), "{prefix}");
        keys.extend(nested.into_iter().map(|key| format!("{prefix}.{key}")));
    }
    assert_listed("`site.toml`", keys);
}

#[test]
fn collection_keys_are_listed() {
    let message = toml::from_str::<CollectionConfig>("zzz = 1")
        .unwrap_err()
        .to_string();
    assert_listed("`_collection.toml`", expected_fields(&message));
}

#[test]
fn from_data_keys_are_listed() {
    let message = toml::from_str::<FromData>("zzz = 1")
        .unwrap_err()
        .to_string();
    assert_listed("`_from_data.toml`", expected_fields(&message));
}

#[test]
fn frontmatter_fields_are_listed() {
    assert_listed(
        "Frontmatter",
        typeset_typst::frontmatter_fields().map(str::to_owned),
    );
}

#[test]
fn web_package_names_are_listed() {
    let names: Vec<String> = WEB_PACKAGE
        .lines()
        .filter_map(|line| line.strip_prefix("#let "))
        .map(|rest| {
            rest.split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_'))
                .next()
                .unwrap_or_default()
                .to_owned()
        })
        .filter(|name| !name.starts_with('_'))
        .collect();
    assert!(names.contains(&"page-link".to_owned()), "{names:?}");
    assert_listed("`@typeset/web`", names);
}
