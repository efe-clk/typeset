//! `data/`: the same file by the same name in pages, templates and scripts.

use std::fs;
use std::path::Path;

use typeset_site::build::Build;
use typeset_site::output::OutputFile;
use typeset_site::reuse::Reuse;
use typeset_site::site::SearchIndex;
use typeset_site::{LoadOptions, Site, SiteOptions};

const TOML: &str = "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/\"\n\
                    default_lang = \"en\"\n[build]\nminify = false\nsearch = false\n";

const TEAM: &str = "[[members]]\nslug = \"ayse\"\nname = \"Ayşe\"\njoined = 2024-03-01\n\
                    [[members]]\nslug = \"ali\"\nname = \"Ali\"\njoined = 2025-01-15\n";

fn write(root: &Path, files: &[(&str, &str)]) {
    for (path, text) in files {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
}

fn site(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        &[
            ("site.toml", TOML),
            ("data/team.toml", TEAM),
            ("content/index.typ", "Hello"),
        ],
    );
    write(dir.path(), files);
    dir
}

fn load(root: &Path, cache: bool) -> Site {
    // TypeScript may have to be downloaded on the first run.
    let options = SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        now: Some(1_798_761_600),
        cache,
        ..SiteOptions::default()
    };
    Site::load(root, &options).unwrap_or_else(|err| panic!("{err}"))
}

fn built(root: &Path) -> Build {
    let build = load(root, true).build();
    assert!(build.succeeded(), "{:#?}", build.errors);
    build
}

fn text(build: &Build, path: &str) -> String {
    match &build.output.as_ref().unwrap().files[path] {
        OutputFile::Page { html, .. } => html.to_string(),
        OutputFile::Data(data) => String::from_utf8_lossy(data).into_owned(),
        OutputFile::Copy(source) => fs::read_to_string(source).unwrap(),
    }
}

/// A page that shows every format; dates of TOML are Typst's.
#[test]
fn pages_read_every_format() {
    let dir = site(&[
        ("data/a.json", "{\"n\": [1, 2.5, null]}"),
        ("data/org/units.yaml", "- name: Depo\n  open: true\n"),
        ("data/prices.csv", "item,price\nBook,\"1,50\"\n"),
        (
            "content/index.typ",
            "#import \"@typeset/web:0.1.0\": data-file\n\
             #for m in data-file(\"team\").members [- #m.name: #m.joined.display(\"[day].[month].[year]\")]\n\
             #repr(data-file(\"a\")) #repr(data-file(\"org/units\")) #repr(data-file(\"prices\"))\n",
        ),
    ]);
    let page = text(&built(dir.path()), "index.html");
    for part in [
        "Ayşe: 01.03.2024",
        "Ali: 15.01.2025",
        "(n: (1, 2.5, none))",
        "((name: \"Depo\", open: true),)",
        "((item: \"Book\", price: \"1,50\"),)",
    ] {
        let part = part.replace('"', "&quot;");
        let page = page.replace('"', "&quot;");
        assert!(page.contains(&part), "{part}\n{page}");
    }
}

#[test]
fn a_name_that_is_not_there_is_an_error_at_the_call() {
    for (name, message) in [
        ("tema", "there is no data file `tema`; data files: team"),
        ("team.toml", "write its name without the extension: `team`"),
    ] {
        let page = format!("#import \"@typeset/web:0.1.0\": data-file\n\n#data-file(\"{name}\")\n");
        let dir = site(&[("content/index.typ", &page)]);
        let errors = format!("{:?}", load(dir.path(), false).build().errors);
        assert!(errors.contains(message), "{errors}");
    }
    let dir = site(&[(
        "templates/page.html",
        "{{ data.tema.members }}{{ page.content }}",
    )]);
    let errors = format!("{:?}", load(dir.path(), false).build().errors);
    assert!(errors.contains("undefined value"), "{errors}");
}

#[test]
fn broken_files_are_shown_at_their_line() {
    let dir = site(&[("data/team.toml", "a = 1\nb = [\n"), ("data/x.json", "{")]);
    let Err(error) = Site::load(dir.path(), &SiteOptions::default()) else {
        panic!("loaded");
    };
    let found = error.diagnostics(dir.path());
    let places: Vec<_> = found
        .iter()
        .map(|d| d.location.as_ref().map(|at| (at.file.as_str(), at.line)))
        .collect();
    assert_eq!(
        places,
        [Some(("data/team.toml", 2)), Some(("data/x.json", 1))],
        "{found:#?}"
    );
}

#[test]
fn templates_read_files_and_folders() {
    let dir = site(&[
        ("data/org/units.json", "[\"Depo\"]"),
        ("data/org/deep/x.json", "{\"y\": 1}"),
        (
            "templates/page.html",
            "{% for m in data.team.members %}[{{ m.name }} {{ m.joined }}]{% endfor %}\
             {{ data.org.units[0] }} {{ data.org.deep.x.y }} {{ data[\"org/units\"] is defined }}\
             {% for name in data.org %}<{{ name }}>{% endfor %} {{ data.nope is defined }}",
        ),
    ]);
    let page = text(&built(dir.path()), "index.html");
    assert_eq!(
        page.trim(),
        "[Ayşe 2024-03-01][Ali 2025-01-15]Depo 1 True<deep><units> False"
    );
}

/// The site's file takes the place of the theme's, whatever the formats.
#[test]
fn the_sites_files_come_before_the_themes() {
    let dir = site(&[
        (
            "site.toml",
            &TOML.replace("[build]", "theme = \"t\"\n[build]"),
        ),
        (
            "themes/t/theme.toml",
            "schema_version = 1\nname = \"t\"\nversion = \"1.0.0\"\nextends = \"base\"\n",
        ),
        (
            "themes/base/theme.toml",
            "schema_version = 1\nname = \"base\"\nversion = \"1.0.0\"\n",
        ),
        ("themes/base/data/a.json", "\"base a\""),
        ("themes/base/data/b.json", "\"base b\""),
        ("themes/base/data/c.json", "\"base c\""),
        ("themes/t/data/b.json", "\"theme b\""),
        ("themes/t/data/c.json", "\"theme c\""),
        ("data/c.yaml", "site c"),
        (
            "templates/page.html",
            "{{ data.a }}, {{ data.b }}, {{ data.c }}; {{ page.content }}",
        ),
        (
            "content/index.typ",
            "#import \"@typeset/web:0.1.0\": data-file\n\
             #data-file(\"a\"), #data-file(\"b\"), #data-file(\"c\")\n",
        ),
    ]);
    let page = text(&built(dir.path()), "index.html");
    assert_eq!(page.matches("base a, theme b, site c").count(), 2, "{page}");
}

/// Only the pages that read a data file are compiled again when it changes,
/// and all that read one when a name gets another file.
#[test]
fn the_cache_follows_the_files_a_page_read() {
    let read = |name: &str| {
        format!("#import \"@typeset/web:0.1.0\": data-file\n#repr(data-file(\"{name}\"))\n")
    };
    let dir = site(&[
        ("data/b.json", "\"one\""),
        ("content/a.typ", &read("team")),
        ("content/b.typ", &read("b")),
    ]);
    let root = dir.path();
    built(root);
    assert_eq!(built(root).cached, 3);
    write(root, &[("data/b.json", "\"two\"")]);
    let build = built(root);
    assert_eq!(build.cached, 2);
    assert!(text(&build, "b/index.html").contains("two"));
    // The same name, another file.
    fs::remove_file(root.join("data/b.json")).unwrap();
    write(root, &[("data/b.toml", "x = \"three\"")]);
    let build = built(root);
    assert_eq!(build.cached, 1);
    assert!(text(&build, "b/index.html").contains("three"));
    // A new one no page reads yet: the pages that looked among the names.
    write(root, &[("data/c.json", "1")]);
    assert_eq!(built(root).cached, 1);
}

/// `typeset dev` renders only the pages again whose template read the file.
#[test]
fn templates_are_rendered_again_for_what_they_read() {
    let dir = site(&[
        ("data/b.json", "\"one\""),
        ("data/org/x.json", "1"),
        (
            "templates/page.html",
            "{% if page.title == 'B' %}{{ data.b }}{% elif page.title == 'O' %}\
             {% for name in data.org %}{{ name }};{% endfor %}{% endif %}",
        ),
        ("content/b.typ", "#metadata((title: \"B\"))<frontmatter>"),
        ("content/o.typ", "#metadata((title: \"O\"))<frontmatter>"),
    ]);
    let root = dir.path();
    let reuse = Reuse::default();
    let dev = || {
        let build = load(root, true).build_with(SearchIndex::Now, Some(&reuse));
        assert!(build.succeeded(), "{:#?}", build.errors);
        (build, reuse.reused())
    };
    dev();
    // Three pages and the built-in 404 page.
    assert_eq!(dev().1, 4);
    write(root, &[("data/team.toml", "")]);
    assert_eq!(dev().1, 4);
    write(root, &[("data/b.json", "\"two\"")]);
    let (build, reused) = dev();
    assert_eq!(reused, 3);
    assert_eq!(text(&build, "b/index.html").trim(), "two");
    write(root, &[("data/org/y.json", "1")]);
    let (build, reused) = dev();
    assert_eq!(reused, 3);
    assert_eq!(text(&build, "o/index.html").trim(), "x;y;");
}

#[test]
fn scripts_import_the_data_with_its_types() {
    let script = |code: &str| {
        format!(
            "import team from \"typeset/data/team\";\nimport n from \"typeset/data/org/n\";\n{code}\n"
        )
    };
    let good = script(
        "const names: string[] = team.members.map((m) => m.name + m.joined);\n\
         document.title = names.join() + n.toFixed(1);",
    );
    let dir = site(&[
        ("data/org/n.json", "41"),
        ("assets/js/main.ts", &good),
        ("templates/page.html", "{{ script('js/main.ts') }}"),
    ]);
    let root = dir.path();
    let js = |build: &Build| {
        let files = &build.output.as_ref().unwrap().files;
        let path = files
            .keys()
            .find(|path| path.starts_with("assets/js/main."))
            .unwrap();
        text(build, path)
    };
    let first = js(&built(root));
    assert!(
        first.contains("Ayşe") && first.contains("2024-03-01"),
        "{first}"
    );
    assert!(first.contains("41"), "{first}");
    // Another value of the same type.
    write(root, &[("data/org/n.json", "42")]);
    let second = js(&built(root));
    assert!(second.contains("42") && !second.contains("41"), "{second}");

    for (code, message) in [
        ("console.log(team.members[0]?.nmae);", "nmae"),
        ("n.trim();", "'trim' does not exist on type 'number'"),
    ] {
        write(root, &[("assets/js/main.ts", &script(code))]);
        let errors = load(root, true).build().errors;
        assert!(format!("{errors:?}").contains(message), "{errors:#?}");
        assert_eq!(errors[0].location.as_ref().unwrap().line, 3);
    }
    write(
        root,
        &[(
            "assets/js/main.ts",
            "// @ts-ignore\nimport x from \"typeset/data/nope\";\nconsole.log(x);\n",
        )],
    );
    let errors = format!("{:?}", load(root, true).build().errors);
    assert!(
        errors.contains("there is no data file for `typeset/data/nope`; data files: org/n, team"),
        "{errors}"
    );
}
