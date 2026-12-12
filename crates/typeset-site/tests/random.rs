//! Random input tests (8.2) for what a site adds to its pages: damaged
//! copies of a real `site.toml`, and frontmatter with random values. Loading,
//! building and writing the site must end in a result or an error, never in
//! a crash, and must write nothing outside the output folder.
//!
//! `PROPTEST_CASES=500 cargo test --test random` runs more cases.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use proptest::prelude::*;
use typeset_site::{LoadOptions, Site, SiteOptions};

/// A new, empty folder for one case.
fn case_dir() -> PathBuf {
    static CASE: AtomicUsize = AtomicUsize::new(0);
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("random-site")
        .join(CASE.fetch_add(1, Ordering::Relaxed).to_string());
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// Builds and writes the site in `dir`, checking the properties.
fn check(dir: &Path, what: &str) -> Result<(), TestCaseError> {
    let options = SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        offline: true,
        now: Some(1_798_761_600),
        jobs: Some(1),
        ..SiteOptions::default()
    };
    // An error while loading (a bad `site.toml`) is a fine result.
    let Ok(site) = Site::load(dir, &options) else {
        return Ok(());
    };
    let build = site.build();
    for error in &build.errors {
        prop_assert!(
            !error.message.starts_with("typeset crashed"),
            "{}\n--- {what}",
            error.message
        );
    }
    if let Some(output) = &build.output
        && build.errors.is_empty()
    {
        let _ = output.write(&site, &dir.join("dist"));
    }
    // Nothing next to the output folder but the site's own files.
    let entries: BTreeSet<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    for entry in &entries {
        prop_assert!(
            [
                "site.toml",
                "content",
                "dist",
                ".typeset",
                "themes",
                "typeset.lock",
                "data",
                "assets",
            ]
            .contains(&entry.as_str()),
            "unexpected {entry} in the site folder\n--- {what}"
        );
    }
    Ok(())
}

/// Checks twice on a clean build and verifies deterministic results.
fn check_deterministic(dir: &Path, what: &str) -> Result<(), TestCaseError> {
    let options = SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        offline: true,
        now: Some(1_798_761_600),
        jobs: Some(1),
        cache: false,
        hooks: false,
        ..SiteOptions::default()
    };
    let run = || {
        let site = match Site::load(dir, &options) {
            Ok(site) => site,
            Err(err) => return Err(err.to_string()),
        };
        let build = site.build();
        let errors: Vec<String> = build.errors.iter().map(|e| format!("{e:?}")).collect();
        let warnings: Vec<String> = build.warnings.iter().map(|w| format!("{w:?}")).collect();
        let files: BTreeMap<String, Vec<u8>> = build
            .output
            .as_ref()
            .map(|out| {
                out.files
                    .iter()
                    .map(|(k, f)| {
                        let bytes = match f {
                            typeset_site::output::OutputFile::Page { html, .. } => {
                                html.as_bytes().to_vec()
                            }
                            typeset_site::output::OutputFile::Data(d) => d.to_vec(),
                            typeset_site::output::OutputFile::Copy(p) => fs::read(p).unwrap(),
                        };
                        (k.clone(), bytes)
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok((errors, warnings, files))
    };
    let first = run();
    let second = run();
    if let Ok((ref errors, _, _)) = first {
        for err in errors {
            prop_assert!(!err.contains("typeset crashed"), "{err}\n--- {what}");
        }
    }
    prop_assert_eq!(first, second, "non-deterministic result\n--- {}", what);
    Ok(())
}

/// Writes a site with `config` and a few pages; `a` and `b` get `frontmatter`.
fn write_site(dir: &Path, config: &str, frontmatter: [&str; 2]) {
    fs::write(dir.join("site.toml"), config).unwrap();
    let content = dir.join("content");
    fs::create_dir_all(content.join("posts")).unwrap();
    fs::write(
        content.join("index.typ"),
        "#metadata((title: \"Home\"))<frontmatter>\n= Home\n#link(\"/posts/a/\")[A]",
    )
    .unwrap();
    for (name, frontmatter) in ["posts/a.typ", "posts/b.typ"].iter().zip(frontmatter) {
        fs::write(
            content.join(name),
            format!("#metadata({frontmatter})<frontmatter>\n= Post\nText *here*."),
        )
        .unwrap();
    }
}

/// The example site's `site.toml`, without its theme (the test site has
/// none).
fn showcase_config() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/showcase/site.toml");
    fs::read_to_string(path)
        .unwrap()
        .replace("theme = \"default\"\n", "")
}

/// A plain `site.toml`, for the frontmatter tests.
const CONFIG: &str = "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/\"\n\
default_lang = \"tr\"\nlanguages = [\"tr\", \"en\"]\n\
[taxonomies]\ntags = { feed = true, paginate = 1 }\ncategories = {}\n\
[build]\nsitemap = true\nrobots = true\nnot_found = true\n\
[feeds]\nformats = [\"atom\", \"rss\", \"json\"]\n";

/// The showcase `site.toml` with a few random edits: a cut, a doubled piece,
/// or a character that means something in TOML.
fn damaged_config() -> impl Strategy<Value = String> {
    let edit = (
        0..3usize,
        any::<prop::sample::Index>(),
        0..30usize,
        prop::sample::select(vec![
            "[", "]", "{", "}", "\"", "'", "=", ",", ".", "#", "\n", "0", "-1", "true", "\"\"",
            "[]", "{}", "/", "../", "é",
        ]),
    );
    prop::collection::vec(edit, 1..4).prop_map(|edits| {
        let mut chars: Vec<char> = showcase_config().chars().collect();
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

/// Settings of `site.toml`: section, key, good values and bad ones.
type Setting = (
    &'static str,
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
);

const SETTINGS: &[Setting] = &[
    ("", "title", &["\"T\"", "\"<b>İ</b>\""], &["\"\"", "1"]),
    ("", "author", &["\"A\""], &["\"\"", "[]"]),
    (
        "",
        "base_url",
        &[
            "\"https://example.com/\"",
            "\"https://example.com/sub/dir\"",
            "\"http://localhost:1111\"",
        ],
        &["\"example.com\"", "\"\"", "\"file:///etc/\""],
    ),
    (
        "",
        "default_lang",
        &["\"tr\"", "\"en\""],
        &["\"xx\"", "\"\""],
    ),
    (
        "",
        "languages",
        &["[\"tr\", \"en\"]", "[\"tr\"]", "[\"en\", \"tr\"]"],
        &["[]", "[\"tr\", \"tr\"]", "[\"../x\"]"],
    ),
    ("", "theme", &[], &["\"missing\"", "\"../..\""]),
    (
        "menu",
        "main",
        &[
            "[{ title = \"A\", url = \"/posts/a/\" }]",
            "[{ title = \"Y\", url = \"https://x.org\" }, { title = \"İ\", url = \"/\" }]",
            "[]",
        ],
        &[
            "[{ title = \"\", url = \"\" }]",
            "[{ title = \"X\", url = \"/missing/\" }]",
            "\"x\"",
        ],
    ),
    ("lang.en", "title", &["\"E\""], &["\"\"", "0"]),
    ("lang.xx", "title", &[], &["\"X\""]),
    (
        "taxonomies",
        "tags",
        &[
            "{}",
            "{ feed = true, paginate = 1 }",
            "{ paginate = 3 }",
            "{ title = \"Etiketler\" }",
            "{ title = { tr = \"Etiketler\", en = \"Tags\" } }",
            "{ title = { en = \"Tags\" } }",
        ],
        &[
            "{ paginate = 0 }",
            "{ feed = \"yes\" }",
            "{ unknown = 1 }",
            "{ title = 1 }",
            "{ title = \"\" }",
            "{ title = { xx = \"X\" } }",
            "{ title = { tr = 1 } }",
            "{ title = [\"a\"] }",
        ],
    ),
    ("taxonomies", "categories", &["{}", "{ feed = true }"], &[]),
    ("taxonomies", "posts", &["{}"], &[]),
    ("taxonomies", "\"a b/../c\"", &[], &["{}"]),
    ("build", "minify", &["true", "false"], &["1"]),
    ("build", "pdf", &["true", "false"], &[]),
    ("build", "search", &["true", "false"], &[]),
    ("build", "og_images", &["true", "false"], &[]),
    ("build", "drafts", &["true", "false"], &[]),
    ("build", "future", &["true", "false"], &[]),
    ("build", "sitemap", &["true", "false"], &[]),
    ("build", "robots", &["true", "false"], &[]),
    ("build", "not_found", &["true", "false"], &[]),
    ("build", "math", &["\"mathml\"", "\"svg\""], &["\"latex\""]),
    (
        "images",
        "widths",
        &["[480, 800]", "[]", "[1]"],
        &["[0]", "[100000]", "[-1]"],
    ),
    ("images", "avif", &["true", "false"], &[]),
    (
        "images",
        "quality",
        &["70", "1", "100"],
        &["0", "255", "256"],
    ),
    (
        "feeds",
        "formats",
        &["[\"atom\", \"rss\", \"json\"]", "[]", "[\"json\"]"],
        &["[\"atom\", \"atom\"]", "[\"html\"]"],
    ),
    ("feeds", "limit", &["20", "1"], &["0", "-1"]),
    (
        "seo",
        "image",
        &["\"/x.png\"", "\"https://x.org/a.png\""],
        &["\"\"", "\"../x.png\""],
    ),
    ("seo", "twitter", &["\"@a\""], &["\"\""]),
    ("scripts", "minify", &["true", "false"], &["1"]),
    (
        "scripts",
        "typecheck",
        &["\"auto\"", "\"always\"", "\"off\""],
        &["\"never\"", "true"],
    ),
    ("scripts", "integrity", &["true", "false"], &["\"sha384\""]),
    (
        "scripts",
        "env",
        &["{ API = \"x\", N = 1, ON = true }", "{}"],
        &["{ DEV = 1 }", "{ \"a-b\" = 1 }", "{ L = [1] }"],
    ),
    ("extra", "x", &["1", "{ a = [1, \"b\"] }"], &[]),
    (
        "env.production",
        "base_url",
        &["\"https://p.example.com\""],
        &["\"x\""],
    ),
    (
        "env.production",
        "build",
        &["{ drafts = true }"],
        &["{ nope = 1 }"],
    ),
];

/// A `site.toml` with a random choice of good settings, and sometimes one
/// bad one.
fn random_config() -> impl Strategy<Value = String> {
    let good: Vec<_> = SETTINGS
        .iter()
        .map(|&(_, _, good, _)| {
            let good = if good.is_empty() { &[""][..] } else { good };
            prop::option::weighted(0.6, prop::sample::select(good))
        })
        .collect();
    let bad = prop::option::weighted(
        0.3,
        prop::sample::select(
            SETTINGS
                .iter()
                .enumerate()
                .flat_map(|(i, &(_, _, _, bad))| bad.iter().map(move |&value| (i, value)))
                .collect::<Vec<_>>(),
        ),
    );
    (good, bad).prop_map(|(mut values, bad)| {
        if let Some((i, value)) = bad {
            values[i] = Some(value);
        }
        let mut config = String::from("schema_version = 1\n");
        let mut section = "";
        let mut lines = Vec::new();
        for (&(table, key, _, _), value) in SETTINGS.iter().zip(values) {
            match value {
                Some(value) if !value.is_empty() => {
                    lines.push((table, format!("{key} = {value}\n")));
                }
                // Required: a default.
                _ if table.is_empty() && key == "title" => {
                    lines.push((table, "title = \"T\"\n".into()));
                }
                _ if table.is_empty() && key == "base_url" => {
                    lines.push((table, "base_url = \"https://example.com/\"\n".into()));
                }
                _ => {}
            }
        }
        for (table, line) in lines {
            if table != section {
                config.push_str(&format!("[{table}]\n"));
                section = table;
            }
            config.push_str(&line);
        }
        config
    })
}

/// A Typst value: the right type for some fields, the wrong one for others.
fn value() -> impl Strategy<Value = String> {
    prop::sample::select(vec![
        "\"\"",
        "\" \"",
        "\"Title\"",
        "\"İğüş ünicode\"",
        "\"<script>x</script>\"",
        "\"2026-12-01\"",
        "\"2026-12-01T09:30:00\"",
        "\"2026-13-45\"",
        "\"3000-01-01\"",
        "\"yesterday\"",
        "\"/x/\"",
        "\"/posts/a/\"",
        "\"../../escape\"",
        "\"/../../escape/\"",
        "\"a/b\"",
        "\"a b?c#d\"",
        "\"https://example.com/x\"",
        "\"javascript:alert(1)\"",
        "\"tr\"",
        "\"en\"",
        "\"xx-invalid\"",
        "\"page.html\"",
        "\"missing.html\"",
        "\"image.png\"",
        "0",
        "-1",
        "9223372036854775807",
        "1.5",
        "true",
        "false",
        "none",
        "auto",
        "()",
        "(\"a\", \"b\")",
        "(\"a\", \"a\")",
        "(\"\",)",
        "(1, 2)",
        "(a: 1)",
        "[content]",
        "datetime(year: 2026, month: 1, day: 2)",
    ])
    .prop_map(str::to_owned)
}

/// Values of the right type for a frontmatter field.
fn typed_value(key: &'static str) -> impl Strategy<Value = String> {
    let values: &[&str] = match key {
        "date" | "updated" => &[
            "datetime(year: 2026, month: 12, day: 1)",
            "datetime(year: 2026, month: 12, day: 1, hour: 9, minute: 30, second: 0)",
            "datetime(year: 3000, month: 1, day: 1)",
            "datetime(year: 1, month: 1, day: 1)",
            "datetime(hour: 9, minute: 0, second: 0)",
        ],
        "draft" | "noindex" | "pdf" => &["true", "false"],
        "weight" => &[
            "0",
            "-1",
            "1",
            "9223372036854775807",
            "-9223372036854775808",
        ],
        "lang" => &["\"tr\"", "\"en\"", "\"xx\"", "\"\""],
        "template" => &["\"page.html\"", "\"missing.html\"", "\"../x.html\""],
        "aliases" | "author" | "tags" | "categories" => &[
            "\"a\"",
            "(\"a\", \"b\")",
            "(\"a\", \"a\")",
            "()",
            "(\"/posts/a/\",)",
            "(\"/x/\", \"/x/\")",
            "(\"İğüş\", \"a b/c\")",
            "(\" \",)",
        ],
        _ => &[
            "\"\"",
            "\"x\"",
            "\"/x/\"",
            "\"/posts/a/\"",
            "\"../../escape\"",
            "\"a/b\"",
            "\"İğüş ü\"",
            "\"https://example.com/x\"",
        ],
    };
    prop::sample::select(values).prop_map(str::to_owned)
}

/// A frontmatter dictionary with random fields.
fn frontmatter() -> impl Strategy<Value = String> {
    let keys = [
        "title",
        "summary",
        "date",
        "updated",
        "draft",
        "noindex",
        "weight",
        "template",
        "slug",
        "lang",
        "translation_key",
        "image",
        "canonical",
        "pdf",
        "aliases",
        "author",
        "tags",
        "categories",
        "unknown",
    ];
    let field = prop::sample::select(keys.to_vec())
        .prop_flat_map(|key| (Just(key), prop_oneof![4 => typed_value(key), 1 => value()]));
    prop::collection::vec(field, 0..8).prop_map(|fields| {
        // One value per key: the last one given.
        let fields: BTreeMap<&str, String> = fields.into_iter().collect();
        let fields: Vec<String> = fields
            .into_iter()
            .map(|(key, value)| format!("{key}: {value}"))
            .collect();
        format!("({},)", fields.join(", ")).replace("(,)", "(:)")
    })
}

proptest! {
    #[test]
    fn damaged_configs(config in damaged_config()) {
        let dir = case_dir();
        write_site(&dir, &config, ["(title: \"A\")", "(title: \"B\")"]);
        check(&dir, &format!("site.toml:\n{config}"))?;
    }

    #[test]
    fn random_configs(config in random_config()) {
        let dir = case_dir();
        write_site(&dir, &config, ["(title: \"A\")", "(title: \"B\", tags: \"t\")"]);
        check(&dir, &format!("site.toml:\n{config}"))?;
    }

    #[test]
    fn random_frontmatter(a in frontmatter(), b in frontmatter()) {
        let dir = case_dir();
        write_site(&dir, CONFIG, [&a, &b]);
        check(&dir, &format!("a: {a}\nb: {b}"))?;
    }

    #[test]
    fn random_theme_manifests(manifest in random_theme_toml(), options in random_theme_options()) {
        let dir = case_dir();
        let config = format!("{CONFIG}\n[theme]\nname = \"rnd\"\n[theme.options]\n{options}\n");
        write_site(&dir, &config, ["(title: \"A\")", "(title: \"B\")"]);
        fs::create_dir_all(dir.join("themes/rnd")).unwrap();
        fs::write(dir.join("themes/rnd/theme.toml"), &manifest).unwrap();
        check_deterministic(&dir, &format!("theme.toml:\n{manifest}\noptions:\n{options}"))?;
    }

    #[test]
    fn random_lockfiles(lock in random_lock_toml()) {
        let dir = case_dir();
        write_site(&dir, CONFIG, ["(title: \"A\")", "(title: \"B\")"]);
        fs::write(dir.join("typeset.lock"), &lock).unwrap();
        let first = typeset_site::lock::Lock::read(&dir);
        let second = typeset_site::lock::Lock::read(&dir);
        if let Err(ref err) = first {
            prop_assert!(!err.contains("typeset crashed"), "{err}\n--- {lock}");
        }
        prop_assert_eq!(first, second, "non-deterministic lock\n--- {}", lock);
        let check1 = typeset_site::lock::check(&dir);
        let check2 = typeset_site::lock::check(&dir);
        prop_assert_eq!(check1.errors, check2.errors);
        prop_assert_eq!(check1.warnings, check2.warnings);
    }

    #[test]
    fn random_hooks_configs(hooks in random_hooks_toml()) {
        let dir = case_dir();
        let config = format!("{CONFIG}\n[hooks]\n{hooks}\n");
        write_site(&dir, &config, ["(title: \"A\")", "(title: \"B\")"]);
        check_deterministic(&dir, &format!("hooks:\n{hooks}"))?;
    }

    #[test]
    fn random_schemas(schema in random_schema_toml()) {
        let dir = case_dir();
        write_site(&dir, CONFIG, ["(title: \"A\", rating: 3)", "(title: \"B\")"]);
        fs::write(dir.join("content/posts/_collection.toml"), format!("[schema]\n{schema}\n")).unwrap();
        check_deterministic(&dir, &format!("collection schema:\n{schema}"))?;
    }

    #[test]
    fn random_data_files(
        ext in prop::sample::select(vec!["toml", "json", "yaml", "csv"]),
        body in random_data_body(),
        schema in prop::option::weighted(0.5, random_schema_toml()),
    ) {
        let dir = case_dir();
        write_site(&dir, CONFIG, ["(title: \"A\")", "(title: \"B\")"]);
        fs::create_dir_all(dir.join("data")).unwrap();
        fs::write(dir.join(format!("data/items.{ext}")), &body).unwrap();
        if let Some(ref s) = schema {
            fs::write(dir.join("data/items.schema.toml"), s).unwrap();
        }
        check_deterministic(&dir, &format!("data/items.{ext}:\n{body}\nschema: {schema:?}"))?;
    }
}

proptest! {
    // Island props run `tsc`; keep the default case count fast while honoring
    // `PROPTEST_CASES` in stability runs.
    #![proptest_config(ProptestConfig {
        cases: std::env::var("PROPTEST_CASES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(24),
        ..ProptestConfig::default()
    })]

    #[test]
    fn random_island_props(props in frontmatter(), load in random_island_load()) {
        let dir = case_dir();
        write_site(&dir, CONFIG, ["(title: \"A\")", "(title: \"B\")"]);
        fs::create_dir_all(dir.join("assets/islands")).unwrap();
        fs::write(
            dir.join("assets/islands/box.ts"),
            "import type { Island } from \"typeset\";\n\
             const init: Island<{ title?: string }> = (el, p) => { el.dataset.ok = p.title ?? \"\"; };\n\
             export default init;\n",
        )
        .unwrap();
        let page = format!(
            "#import \"@typeset/web:0.1.0\": island\n\
             #metadata((title: \"Island\"))<frontmatter>\n\
             #island(\"islands/box.ts\", props: {props}, load: {load})[Fallback]\n"
        );
        fs::write(dir.join("content/posts/a.typ"), &page).unwrap();
        check_deterministic(&dir, &format!("island props: {props}, load: {load}"))?;
    }
}

fn random_theme_toml() -> impl Strategy<Value = String> {
    let parts = vec![
        "schema_version = 1",
        "schema_version = 2",
        "name = \"rnd\"",
        "name = \"other\"",
        "name = \"../bad\"",
        "version = \"1.0.0\"",
        "version = \"not-semver\"",
        "typeset = \">=0.1, <2.0\"",
        "typeset = \"bad\"",
        "extends = \"missing\"",
        "extends = \"rnd\"",
        "languages = [\"tr\", \"en\"]",
        "languages = [1]",
        "unknown_key = true",
        "[options.accent]\ntype = \"color\"\ndefault = \"#112233\"\ncss = \"--accent\"",
        "[options.bad]\ntype = \"nope\"",
        "[options.count]\ntype = \"int\"\nmin = 10\nmax = 1",
        "[options.mode]\ntype = \"enum\"\nvalues = [\"a\", \"b\"]\ndefault = \"c\"",
        "[broken",
    ];
    prop::collection::vec(prop::sample::select(parts), 0..7).prop_map(|lines| lines.join("\n"))
}

fn random_theme_options() -> impl Strategy<Value = String> {
    let lines = vec![
        "accent = \"#112233\"",
        "accent = \"not-a-color\"",
        "accent = 42",
        "count = 5",
        "mode = \"a\"",
        "extra = true",
        "bad = [",
    ];
    prop::collection::vec(prop::sample::select(lines), 0..4).prop_map(|l| l.join("\n"))
}

fn random_lock_toml() -> impl Strategy<Value = String> {
    let lines = vec![
        "version = 1",
        "version = 99",
        "version = \"one\"",
        "[[theme]]",
        "name = \"rnd\"",
        "version = \"1.0.0\"",
        "source = \"./rnd\"",
        "hash = \"blake3:0000\"",
        "ref = \"v1\"",
        "commit = \"abc\"",
        "unknown = 1",
        "[[broken",
    ];
    prop::collection::vec(prop::sample::select(lines), 0..8).prop_map(|l| l.join("\n"))
}

fn random_hooks_toml() -> impl Strategy<Value = String> {
    let lines = vec![
        "pre_build = []",
        "post_build = []",
        "pre_build = [\"hooks/missing.sh\"]",
        "post_build = [[\"hooks/missing.sh\", \"arg\"]]",
        "pre_build = [\"\"]",
        "pre_build = [\"../escape.sh\"]",
        "timeout = 10",
        "timeout = 0",
        "timeout = -1",
        "runtime = \"auto\"",
        "runtime = \"node\"",
        "runtime = \"invalid\"",
        "unknown = 1",
    ];
    prop::collection::vec(prop::sample::select(lines), 0..5).prop_map(|l| l.join("\n"))
}

fn random_schema_toml() -> impl Strategy<Value = String> {
    let lines = vec![
        "strict = true",
        "strict = false",
        "strict = \"yes\"",
        "title = { type = \"string\", required = true, min = 1, max = 50 }",
        "rating = { type = \"int\", min = 1, max = 5, default = 3 }",
        "rating = { type = \"int\", min = 5, max = 1 }",
        "level = { type = \"enum\", values = [\"a\", \"b\"], default = \"a\" }",
        "level = { type = \"enum\", values = [] }",
        "date = { type = \"date\" }",
        "author = { type = \"ref\", to = \"collection:posts\" }",
        "author = { type = \"ref\", to = \"bad:target\" }",
        "cover = { type = \"image\" }",
        "body = { type = \"markup\" }",
        "bad = { type = \"unknown\" }",
        "pattern = { type = \"string\", pattern = \"[unclosed\" }",
        "broken = {",
    ];
    prop::collection::vec(prop::sample::select(lines), 0..6).prop_map(|l| l.join("\n"))
}

fn random_data_body() -> impl Strategy<Value = String> {
    prop::sample::select(vec![
        "",
        "a = 1\nb = \"hi\"\n",
        "[[items]]\nslug = \"x\"\nname = \"X\"\n",
        "{\"a\": [1, 2, null], \"b\": true}",
        "[1, 2, 3]",
        "a: 1\nb:\n  - x\n  - y\n",
        "slug,name,count\na,Alpha,1\nb,Beta,two\n",
        "slug,name\n\"unclosed",
        "{broken json",
        "[broken toml",
        ":::invalid yaml:::\n\t- bad",
    ])
    .prop_map(str::to_owned)
}

fn random_island_load() -> impl Strategy<Value = String> {
    prop::sample::select(vec![
        "\"load\"",
        "\"idle\"",
        "\"visible\"",
        "\"interaction\"",
        "\"manual\"",
        "\"media((min-width: 600px))\"",
        "\"invalid\"",
        "42",
    ])
    .prop_map(str::to_owned)
}
