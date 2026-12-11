//! `typeset theme check` and `typeset theme info` on themes with mistakes.

use std::fs;
use std::path::{Path, PathBuf};

use typeset_site::theme_check::{Report, check};
use typeset_site::theme_info;

const TOML: &str = "schema_version = 1\nname = \"docs\"\nversion = \"1.0.0\"\n";

/// The theme `docs` in `dir/docs`, with the given files.
fn theme(dir: &Path, files: &[(&str, &str)]) -> PathBuf {
    let root = dir.join("docs");
    for (path, text) in files {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    root
}

fn errors(report: &Report) -> Vec<&str> {
    report.errors.iter().map(|e| e.message.as_str()).collect()
}

#[test]
fn a_theme_without_mistakes_passes() {
    let dir = tempfile::tempdir().unwrap();
    let root = theme(dir.path(), &[("theme.toml", TOML)]);
    let report = check(&root, true).unwrap();
    assert_eq!(errors(&report), [""; 0]);
    assert!(report.warnings.is_empty(), "{:#?}", report.warnings);
    assert_eq!(report.languages, ["en"]);
    assert!(report.pages > 5);
    // Nothing is left in the theme's folder.
    assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
}

#[test]
fn settings_templates_use_must_exist() {
    let dir = tempfile::tempdir().unwrap();
    let toml = format!(
        "{TOML}\n[options.accent]\ntype = \"color\"\ndefault = \"#111111\"\n\n\
         [options.card]\ntype = \"object\"\n\n[options.card.fields.width]\ntype = \"int\"\ndefault = 3\n"
    );
    let root = theme(
        dir.path(),
        &[
            ("theme.toml", &toml),
            // Never rendered by the sample site: found by reading it.
            (
                "templates/extra.html",
                "{# theme.options.comment #}\ntheme.options.prose\n{{ theme.options.accent }}\n\
                 {{ theme.options.acent }}{% if theme.options.card.width %}{% endif %}\n\
                 {{ theme.options['card'].height }}{{ theme.options.items() }}\n",
            ),
        ],
    );
    let report = check(&root, true).unwrap();
    assert_eq!(
        errors(&report),
        [
            "templates/extra.html:4: `theme.options.acent` is not a setting in theme.toml; did you mean `accent`?",
            "templates/extra.html:5: `theme.options.card.height` is not a setting in theme.toml",
        ]
    );
}

#[test]
fn every_language_needs_every_word() {
    let dir = tempfile::tempdir().unwrap();
    let root = theme(
        dir.path(),
        &[
            (
                "theme.toml",
                &format!("{TOML}languages = [\"en\", \"tr\"]\n"),
            ),
            ("i18n/en.toml", "next = \"Next\"\nprevious = \"Previous\"\n"),
            ("i18n/tr.toml", "next = \"Sonraki\"\n"),
            ("templates/extra.html", "{{ t(\"unwritten\") }}"),
        ],
    );
    let report = check(&root, true).unwrap();
    assert_eq!(
        errors(&report),
        [
            "i18n/en.toml: the language `en` lacks these words: unwritten",
            "i18n/tr.toml: the language `tr` lacks these words: previous, unwritten",
        ]
    );
    assert_eq!(report.languages, ["en", "tr"]);
}

#[test]
fn the_sample_site_shows_bad_html_and_internal_names() {
    let dir = tempfile::tempdir().unwrap();
    let root = theme(
        dir.path(),
        &[
            ("theme.toml", TOML),
            (
                "templates/page.html",
                "{% extends \"base.html\" %}{% block main %}<span id=\"main\">x</span>\
                 <img src=\"/sample.svg\">{{ page.content }}</section>{% if __x is defined %}{% endif %}{% endblock %}",
            ),
        ],
    );
    let report = check(&root, true).unwrap();
    let errors = errors(&report).join("\n");
    assert!(
        errors.contains("the id `main` is used more than once, on /"),
        "{errors}"
    );
    assert!(errors.contains("other pages"), "{errors}");
    assert!(errors.contains("`</section>` does not close"), "{errors}");
    let warnings: Vec<&str> = report.warnings.iter().map(|w| w.message.as_str()).collect();
    let warnings = warnings.join("\n");
    assert!(
        warnings.contains("templates/page.html: `__x` is internal"),
        "{warnings}"
    );
    assert!(!warnings.contains("themes/docs"), "{warnings}");
    assert!(warnings.contains("alt"), "{warnings}");
}

#[test]
fn broken_templates_and_manifests_name_their_line() {
    let dir = tempfile::tempdir().unwrap();
    let root = theme(
        dir.path(),
        &[
            ("theme.toml", TOML),
            ("templates/page.html", "ok\n{% if %}\n"),
            ("templates/term.html", "{% endblock %}"),
        ],
    );
    let report = check(&root, true).unwrap();
    let found = errors(&report).join("\n");
    assert!(found.contains("templates/page.html: "), "{found}");
    assert!(found.contains("templates/term.html: "), "{found}");
    assert!(!found.contains("themes/docs"), "{found}");

    fs::write(root.join("theme.toml"), format!("{TOML}color = 1\n")).unwrap();
    let err = check(&root, true).unwrap_err();
    assert!(
        err.starts_with("theme.toml:4:1: unknown field `color`"),
        "{err}"
    );
    fs::write(root.join("theme.toml"), "name = \n").unwrap();
    let err = check(&root, true).unwrap_err();
    assert!(err.starts_with("theme.toml:1:"), "{err}");
    let err = check(dir.path(), true).unwrap_err();
    assert!(err.contains("has no `theme.toml`"), "{err}");
}

#[test]
fn required_settings_are_filled_in() {
    let dir = tempfile::tempdir().unwrap();
    let required = "\n[options.repo]\ntype = \"url\"\nrequired = true\n";
    let root = theme(
        dir.path(),
        &[
            ("theme.toml", &format!("{TOML}{required}")),
            (
                "templates/page.html",
                "{% extends \"base.html\" %}{% block main %}<a href=\"{{ theme.options.repo }}\">r</a>{% endblock %}",
            ),
        ],
    );
    let report = check(&root, true).unwrap();
    assert_eq!(errors(&report), [""; 0]);
    assert!(report.pages > 0);

    let pattern = "\n[options.code]\ntype = \"string\"\npattern = \"^[0-9]+$\"\nrequired = true\n";
    fs::write(
        root.join("theme.toml"),
        format!("{TOML}{required}{pattern}"),
    )
    .unwrap();
    let report = check(&root, true).unwrap();
    assert_eq!(report.pages, 0);
    assert!(
        report.warnings[0]
            .message
            .contains("the setting `code` is required"),
        "{:?}",
        report.warnings
    );
}

#[test]
fn extended_themes_are_taken_from_beside() {
    let dir = tempfile::tempdir().unwrap();
    let root = theme(
        dir.path(),
        &[("theme.toml", &format!("{TOML}extends = \"base\"\n"))],
    );
    let err = check(&root, true).unwrap_err();
    assert!(
        err.contains("the theme `base` is not beside this one"),
        "{err}"
    );

    let base = dir.path().join("base");
    fs::create_dir_all(base.join("templates")).unwrap();
    fs::write(
        base.join("theme.toml"),
        "schema_version = 1\nname = \"base\"\nversion = \"1.0.0\"\n\n[options.wide]\ntype = \"bool\"\ndefault = false\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("templates")).unwrap();
    fs::write(
        root.join("templates/extra.html"),
        "{{ theme.options.wide }}",
    )
    .unwrap();
    let report = check(&root, true).unwrap();
    assert_eq!(errors(&report), [""; 0]);
    let theme = theme_info::load(&root).unwrap();
    assert!(theme_info::markdown(&theme, "en").contains("| `wide` | bool | `false` |"));

    fs::write(
        base.join("theme.toml"),
        "schema_version = 1\nname = \"base\"\nversion = \"1.0.0\"\nextends = \"docs\"\n",
    )
    .unwrap();
    let err = check(&root, true).unwrap_err();
    assert!(err.contains("in a circle"), "{err}");
}

#[test]
fn settings_are_shown_as_a_table_and_json() {
    let dir = tempfile::tempdir().unwrap();
    let toml = format!(
        "{TOML}\n[options.side]\ntype = \"enum\"\nvalues = [\"left\", \"right\"]\ndefault = \"left\"\n\
         description = {{ tr = \"Menü | yanı\", en = \"Side of the menu\" }}\n\n\
         [options.columns]\ntype = \"int\"\nmin = 1\nmax = 4\nrequired = true\nlabel = \"Columns\"\n\n\
         [options.links]\ntype = \"list\"\nitems = \"url\"\n\n\
         [options.card]\ntype = \"object\"\n\n[options.card.fields.width]\ntype = \"int\"\ndefault = 3\n"
    );
    let root = theme(dir.path(), &[("theme.toml", &toml)]);
    let theme = theme_info::load(&root).unwrap();
    assert_eq!(
        theme_info::markdown(&theme, "tr"),
        "| Ayar | Tür | Varsayılan | Açıklama |\n\
         |---|---|---|---|\n\
         | `card` | object | – |  |\n\
         | `card.width` | int | `3` |  |\n\
         | `columns` | int (1–4) | zorunlu | Columns |\n\
         | `links` | list (url) | – |  |\n\
         | `side` | enum: `left`, `right` | `\"left\"` | Menü \\| yanı |\n"
    );
    let json = theme_info::json(&theme);
    assert_eq!(json["name"], "docs");
    assert_eq!(json["settings"][1]["name"], "card.width");
    assert_eq!(json["settings"][2]["max"], 4);
    assert_eq!(json["settings"][2]["required"], true);
    assert_eq!(json["settings"][3]["items"]["type"], "url");
    assert_eq!(json["settings"][4]["values"][1], "right");
}
