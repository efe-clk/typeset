//! Words of the interface: `i18n/<lang>.toml`, `t()`, month names and the
//! built-in 404 page of every language.

use std::fs;
use std::path::Path;

use typeset_site::output::{Output, OutputFile};
use typeset_site::{LoadOptions, Site, SiteOptions};

fn site(config: &str, files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("site.toml"),
        format!(
            "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/\"\n\
             default_lang = \"tr\"\nlanguages = [\"tr\", \"en-GB\", \"de\"]\n{config}\n"
        ),
    )
    .unwrap();
    for (path, data) in files {
        let path = dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, data).unwrap();
    }
    dir
}

fn build(root: &Path) -> Result<Output, Vec<String>> {
    let mut options = SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        offline: true,
        now: Some(1_798_761_600),
        ..SiteOptions::default()
    };
    options
        .config
        .overrides
        .push(typeset_site::config::Override::new(
            "test",
            "build.minify",
            false,
        ));
    let site = Site::load(root, &options).map_err(|err| vec![err.to_string()])?;
    let build = site.build();
    if build.succeeded() {
        Ok(build.output.unwrap())
    } else {
        Err(build.errors.into_iter().map(|e| e.message).collect())
    }
}

fn text(output: &Output, path: &str) -> String {
    match output.files.get(path) {
        Some(OutputFile::Page { html, .. }) => html.to_string(),
        other => panic!("`{path}`: {other:?}"),
    }
}

const DATED: &str =
    "#metadata((title: \"P\", date: datetime(year: 2026, month: 3, day: 1)))<frontmatter>\nP";

#[test]
fn words_come_from_the_site_then_the_theme() {
    let dir = site(
        "theme = \"plain\"",
        &[
            (
                "themes/plain/templates/page.html",
                "{{ t(\"next\") }}|{{ t(\"nav.home\") }}|{{ t(\"count\", n=3, what=\"yazı\") }}|\
                 {{ page.date | date(t(\"date\")) }}",
            ),
            (
                "themes/plain/i18n/tr.toml",
                "next = \"Sonraki\"\ncount = \"{n} {what}\"\ndate = \"[day padding:none] \
                 [month repr:long] [year]\"\n[nav]\nhome = \"Tema ana sayfa\"\n",
            ),
            (
                "themes/plain/i18n/en.toml",
                "next = \"Next\"\ncount = \"{n} {what}s\"\ndate = \"[month repr:short] \
                 [day padding:none], [year]\"\nnav.home = \"Home\"\n",
            ),
            (
                "themes/plain/i18n/de.toml",
                "next = \"Weiter\"\ncount = \"{n}\"\ndate = \"[day].[month].[year]\"\n\
                 nav.home = \"Start\"\n",
            ),
            // The site's word wins over the theme's.
            ("i18n/tr.toml", "[nav]\nhome = \"Ana sayfa\"\n"),
            ("content/index.typ", DATED),
            ("content/en-GB/index.typ", DATED),
            ("content/de/index.typ", DATED),
        ],
    );
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    assert_eq!(
        text(&output, "index.html"),
        "Sonraki|Ana sayfa|3 yazı|1 Mart 2026"
    );
    // `en-GB` falls back to `en`.
    assert_eq!(
        text(&output, "en-GB/index.html"),
        "Next|Home|3 yazıs|Mar 1, 2026"
    );
    assert_eq!(text(&output, "de/index.html"), "Weiter|Start|3|01.03.2026");
}

#[test]
fn a_missing_word_is_an_error() {
    let dir = site(
        "",
        &[
            ("templates/page.html", "{{ t(\"next\") }}"),
            ("i18n/tr.toml", "next = \"Sonraki\"\n"),
            ("content/index.typ", "Ana"),
            ("content/de/index.typ", "Start"),
        ],
    );
    let errors = build(dir.path()).unwrap_err();
    assert!(
        errors[0].contains("t(\"next\"): there is no `next` in `de`; add it to `i18n/de.toml`"),
        "{errors:#?}"
    );
}

#[test]
fn month_names_are_needed_for_other_languages() {
    let dir = site(
        "",
        &[
            (
                "templates/page.html",
                "{{ page.date | date(\"[month repr:long]\") }}",
            ),
            ("content/index.typ", DATED),
            ("content/de/index.typ", DATED),
        ],
    );
    let errors = build(dir.path()).unwrap_err();
    assert!(
        errors[0].contains("there is no `months.long` in `de`; add it to `i18n/de.toml`"),
        "{errors:#?}"
    );
}

#[test]
fn broken_word_files_are_reported() {
    let cases = [
        ("i18n/notes.txt", "x", "only `<language>.toml` files"),
        (
            "i18n/tr.toml",
            "x = 1",
            "`x` must be a text or a list of texts",
        ),
        (
            "i18n/tr.toml",
            "x = [\"a\", 1]",
            "`x`: a list may only have texts",
        ),
        (
            "i18n/tr.toml",
            "months.long = [\"Ocak\"]",
            "`months.long` must be a list of the twelve month names",
        ),
        ("i18n/tr.toml", "x = ", "i18n/tr.toml"),
    ];
    for (path, data, expected) in cases {
        let dir = site("", &[(path, data), ("content/index.typ", "Ana")]);
        let errors = build(dir.path()).unwrap_err();
        assert!(
            errors.iter().any(|error| error.contains(expected)),
            "{data}: {errors:#?}"
        );
    }
}

#[test]
fn every_language_gets_a_404_page() {
    let dir = site(
        "",
        &[
            ("content/index.typ", "Ana"),
            ("content/de/index.typ", "Start"),
            // A language's own 404 page, or one in `static/`, wins.
            (
                "content/en-GB/404.typ",
                "#metadata((title: \"Lost\"))<frontmatter>\nLost",
            ),
        ],
    );
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    let tr = text(&output, "404.html");
    assert!(tr.contains("<h1>Sayfa bulunamadı</h1>"), "{tr}");
    assert!(tr.contains("<a href=\"/\">Ana sayfaya dön</a>"), "{tr}");
    assert!(tr.contains("<html lang=\"tr\">"), "{tr}");
    // typeset has no German words: the built-in page falls back to English,
    // and leads to the German home page.
    let de = text(&output, "de/404.html");
    assert!(de.contains("<h1>Page not found</h1>"), "{de}");
    assert!(
        de.contains("<a href=\"/de/\">Back to the home page</a>"),
        "{de}"
    );
    assert!(de.contains("<html lang=\"de\">"), "{de}");
    assert!(text(&output, "en-GB/404.html").contains("Lost"));

    // A site's words replace typeset's; a 404 page in `static/` wins.
    let dir = site(
        "",
        &[
            ("content/index.typ", "Ana"),
            ("i18n/de.toml", "[not_found]\ntitle = \"Nicht gefunden\"\n"),
            ("static/en-GB/404.html", "static"),
        ],
    );
    let output = build(dir.path()).unwrap_or_else(|errors| panic!("{errors:#?}"));
    assert!(text(&output, "de/404.html").contains("<h1>Nicht gefunden</h1>"));
    // No German home page: the link leads to the site's.
    assert!(text(&output, "de/404.html").contains("<a href=\"/\">"));
    assert!(matches!(
        output.files.get("en-GB/404.html"),
        Some(OutputFile::Copy(_))
    ));
}
