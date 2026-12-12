//! Pages made from data files: `_from_data.toml`.

use std::fs;
use std::path::Path;

use typeset_site::build::Build;
use typeset_site::output::OutputFile;
use typeset_site::{LoadOptions, Site, SiteOptions};
use typeset_typst::Diagnostic;

const TOML: &str = "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/\"\n\
                    default_lang = \"en\"\n[build]\nminify = false\nsearch = false\n";

const TEAM: &str = r#"[[members]]
slug = "ayse"
name = "Ayşe"
role = "Editor"
joined = 2024-03-01
skills = ["typst", "rust"]

[[members]]
slug = "ali"
name = "Ali"
joined = 2025-01-15
skills = "typst"
hidden = false
"#;

const FROM: &str = "data = \"team\"\nitems = \"members\"\ndraft = \"hidden\"\n\
                    [fields]\ntitle = \"name\"\ndate = \"joined\"\ntags = \"skills\"\n\
                    summary = \"{name}, since {joined}\"\n";

const ITEM: &str = "#import \"@typeset/web:0.1.0\": item, page\n\
                    #metadata((title: \"Nobody\", weight: 3, kind: \"person\"))<frontmatter>\n\
                    = #item().name\n\
                    #item().at(\"role\", default: \"Writer\"), #item().joined.year(), #page().url\n";

fn write(root: &Path, files: &[(&str, &str)]) {
    for (path, text) in files {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
}

/// A site with the team above, and `files`.
fn site(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        &[
            ("site.toml", TOML),
            ("data/team.toml", TEAM),
            ("content/index.typ", "Hello"),
            ("content/team/_from_data.toml", FROM),
            ("content/team/_item.typ", ITEM),
        ],
    );
    write(dir.path(), files);
    dir
}

fn try_load(root: &Path) -> Result<Site, Vec<Diagnostic>> {
    let options = SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        now: Some(1_798_761_600),
        cache: true,
        ..SiteOptions::default()
    };
    Site::load(root, &options).map_err(|err| err.diagnostics(root))
}

fn build(root: &Path) -> Build {
    try_load(root)
        .unwrap_or_else(|err| panic!("{err:#?}"))
        .build()
}

fn file(build: &Build, path: &str) -> String {
    assert!(build.succeeded(), "{:#?}", build.errors);
    match build.output.as_ref().unwrap().files.get(path) {
        Some(OutputFile::Page { html, .. }) => html.to_string(),
        Some(OutputFile::Data(data)) => String::from_utf8(data.to_vec()).unwrap(),
        _ => panic!("no page `{path}`: {:#?}", pages(build)),
    }
}

/// The addresses of the pages with content.
fn pages(build: &Build) -> Vec<String> {
    let files = &build.output.as_ref().unwrap().files;
    files
        .iter()
        .filter(|(path, file)| {
            matches!(file, OutputFile::Page { .. })
                && !path.starts_with("tags/")
                && *path != "404.html"
        })
        .map(|(path, _)| path.trim_end_matches("index.html").to_owned())
        .collect()
}

/// `<file>:<line>:<column>: <message>` of each.
fn shown(diagnostics: &[Diagnostic]) -> Vec<String> {
    diagnostics
        .iter()
        .map(|d| match &d.location {
            Some(at) => format!("{}:{}:{}: {}", at.file, at.line, at.column, d.message),
            None => d.message.clone(),
        })
        .collect()
}

fn load_errors(root: &Path) -> Vec<String> {
    shown(&try_load(root).err().expect("the site must not load"))
}

#[test]
fn every_item_is_a_page() {
    let dir = site(&[
        (
            "content/team/_collection.toml",
            "title = \"Team\"\nfeed = true\nsort_by = \"title\"\n",
        ),
        (
            "content/index.typ",
            "#import \"@typeset/web:0.1.0\": collection, page-link\n\
             #collection(\"team\").map(p => p.title + p.frontmatter.kind).join(\", \")\n\
             #page-link(\"/content/team/ayse.typ\")[her]",
        ),
        (
            "templates/page.html",
            "<html lang=\"en\"></html>{{ page.title }}|{{ page.summary }}|{{ page.date }}|{{ page.weight }}|{{ page.content }}",
        ),
    ]);
    let build = build(dir.path());
    let ayse = file(&build, "team/ayse/index.html");
    assert!(
        ayse.contains("Ayşe|Ayşe, since 2024-03-01|2024-03-01|3|"),
        "{ayse}"
    );
    assert!(ayse.contains("Editor, 2024, /team/ayse/"), "{ayse}");
    let ali = file(&build, "team/ali/index.html");
    assert!(ali.contains("Writer, 2025, /team/ali/"), "{ali}");
    let index = file(&build, "index.html");
    assert!(index.contains("Aliperson, Ayşeperson"), "{index}");
    assert!(index.contains("<a href=\"/team/ayse/\">her</a>"), "{index}");
    assert!(file(&build, "sitemap.xml").contains("https://example.com/team/ali/"));
    assert!(file(&build, "team/atom.xml").contains("Ayşe, since 2024-03-01"));
    assert!(file(&build, "tags/rust/index.html").contains("/team/ayse/"));
    let list = file(&build, "team/index.html");
    assert!(list.find("/team/ali/") < list.find("/team/ayse/"), "{list}");
    assert_eq!(shown(&build.warnings), Vec::<String>::new());
}

#[test]
fn only_the_page_of_a_changed_item_is_compiled() {
    let dir = site(&[(
        "content/team/_item.typ",
        "#import \"@typeset/web:0.1.0\": item\n#item().name",
    )]);
    assert_eq!(build(dir.path()).cached, 0);
    assert_eq!(build(dir.path()).cached, 3);
    write(
        dir.path(),
        &[("data/team.toml", &TEAM.replace("\"Ali\"", "\"Veli\""))],
    );
    let again = build(dir.path());
    assert_eq!(again.cached, 2);
    assert!(file(&again, "team/ali/index.html").contains("Veli"));
    // What the template does not show still comes from the item.
    write(dir.path(), &[("content/team/_item.typ", "x")]);
    assert_eq!(build(dir.path()).cached, 1);
}

#[test]
fn drafts_and_filters() {
    let dir = site(&[(
        "data/team.toml",
        &TEAM.replace("hidden = false", "hidden = true"),
    )]);
    let made = build(dir.path());
    assert_eq!(pages(&made), ["", "team/ayse/"]);
    assert_eq!(made.excluded.len(), 1);
    for (filter, expected) in [
        ("role = \"Editor\"", vec!["", "team/ayse/"]),
        ("skills = \"rust\"", vec!["", "team/ayse/"]),
        ("slug = [\"ali\", \"veli\"]", vec!["", "team/ali/"]),
        ("joined = 2025-01-15", vec!["", "team/ali/"]),
        ("slug = \"x\"", vec![""]),
    ] {
        let dir = site(&[(
            "content/team/_from_data.toml",
            &format!("data = \"team\"\nitems = \"members\"\n[filter]\n{filter}\n"),
        )]);
        let build = build(dir.path());
        assert_eq!(pages(&build), expected, "{filter}");
        if expected.len() == 1 {
            assert_eq!(
                shown(&build.warnings),
                [
                    "content/team/_from_data.toml:3:2: no item passes `[filter]`, so no pages are \
                     made from it"
                ]
            );
        }
    }
}

#[test]
fn slugs() {
    for (slug, expected) in [
        ("name", ["team/ali/", "team/ayse/"]),
        (
            "{joined}-{slug}",
            ["team/2024-03-01-ayse/", "team/2025-01-15-ali/"],
        ),
    ] {
        let dir = site(&[(
            "content/team/_from_data.toml",
            &format!("data = \"team\"\nitems = \"members\"\nslug = \"{slug}\"\n"),
        )]);
        assert_eq!(pages(&build(dir.path()))[1..], expected);
    }
}

/// CSV rows, a list as the whole file, and a table of items.
#[test]
fn other_shapes_of_data() {
    let dir = site(&[
        (
            "data/shop.csv",
            "id,what,new,order\n7,Book,true,2\n8,Pen,,1\n",
        ),
        (
            "content/shop/_from_data.toml",
            "data = \"shop\"\nslug = \"id\"\ndraft = \"new\"\n[fields]\ntitle = \"what\"\n\
             weight = \"order\"\n",
        ),
        (
            "content/shop/_item.typ",
            "#import \"@typeset/web:0.1.0\": item\n#item().what",
        ),
        ("data/city.yaml", "muş:\n  size: 1\nvan:\n  size: 2\n"),
        (
            "content/city/_from_data.toml",
            "data = \"city\"\ntemplate = \"/templates/city.typ\"\n",
        ),
        (
            "templates/city.typ",
            "#import \"@typeset/web:0.1.0\": item\n#item().slug #item().size",
        ),
    ]);
    let build = build(dir.path());
    assert_eq!(
        pages(&build),
        [
            "city/mus/",
            "city/van/",
            "",
            "shop/8/",
            "team/ali/",
            "team/ayse/"
        ]
    );
    assert!(file(&build, "city/mus/index.html").contains("muş 1"));
}

#[test]
fn several_languages() {
    let toml = TOML.replace("[build]", "languages = [\"en\", \"tr\"]\n[build]");
    let item =
        "#import \"@typeset/web:0.1.0\": item, page\n#item().name #page().translations.len()";
    // A file per language.
    let dir = site(&[
        ("site.toml", &toml),
        (
            "data/people.en.toml",
            "[ayse]\nname = \"Ms A\"\n[bob]\nname = \"B\"\n",
        ),
        ("data/people.tr.toml", "[ayse]\nname = \"A Hanım\"\n"),
        (
            "content/people/_from_data.toml",
            "data = \"people.{lang}\"\n",
        ),
        ("content/people/_item.typ", item),
    ]);
    let made = build(dir.path());
    assert!(file(&made, "people/ayse/index.html").contains("Ms A 1"));
    assert!(file(&made, "tr/people/ayse/index.html").contains("A Hanım 1"));
    assert!(file(&made, "people/bob/index.html").contains("B 0"));
    assert!(file(&made, "tr/people/ayse/index.html").contains("lang=\"tr\""));

    // The item says, and a key links the pages.
    let dir = site(&[
        ("site.toml", &toml),
        (
            "data/people.json",
            "[{\"slug\": \"a\", \"name\": \"A\", \"id\": \"1\"},\
              {\"slug\": \"a-tr\", \"name\": \"A\", \"id\": \"1\", \"l\": \"tr\"}]",
        ),
        (
            "content/people/_from_data.toml",
            "data = \"people\"\nlang = \"l\"\n[fields]\ntranslation_key = \"id\"\n",
        ),
        ("content/people/_item.typ", item),
        // A language folder is for its language.
        (
            "content/tr/ekip/_from_data.toml",
            "data = \"team\"\nitems = \"members\"\ntemplate = \"../../team/_item.typ\"",
        ),
    ]);
    let made = build(dir.path());
    assert!(file(&made, "people/a/index.html").contains("A 1"));
    assert!(file(&made, "tr/people/a-tr/index.html").contains("A 1"));
    assert!(file(&made, "tr/ekip/ali/index.html").contains("Ali"));

    write(
        dir.path(),
        &[
            ("data/people.json", "[\n{\"slug\": \"a\", \"l\": \"de\"}]"),
            (
                "content/tr/ekip/_from_data.toml",
                "data = \"team.{lang}\"\ntemplate = \"../../team/_item.typ\"\n",
            ),
        ],
    );
    assert_eq!(
        load_errors(dir.path()),
        [
            "data/people.json:2:20: \"de\" is not one of the site's languages: en, tr (from \
             `content/people/_from_data.toml`)",
            "content/tr/ekip/_from_data.toml:1:1: `data`: this is a language folder, whose pages \
             are all in its language; put the file outside of it",
        ]
    );
}

#[test]
fn mistakes_in_items_have_their_lines() {
    let from = "content/team/_from_data.toml";
    let dir = site(&[
        ("content/team/can.typ", "Can"),
        (
            "data/team.toml",
            "[[members]]\nslug = \"a\"\nname = 3\n[[members]]\nname = \"x\"\n[[members]]\n\
             slug = \"b\"\njoined = \"soon\"\n[[members]]\nslug = \"B\"\njoined = 2026-01-01\n\
             name = \"B\"\n[[members]]\nslug = \"b\"\njoined = 2026-01-01\nname = \"B\"\n\
             [[members]]\nslug = \"can\"\njoined = 2026-01-01\nname = \"C\"\n\
             [[members]]\nslug = \"!\"\n",
        ),
        (
            from,
            "data = \"team\"\nitems = \"members\"\n[fields]\ntitle = \"name\"\ndate = \"joined\"\n",
        ),
    ]);
    let errors = load_errors(dir.path());
    let expected = [
        "data/team.toml:3:1: frontmatter field `title`: expected a text, found `3`",
        "data/team.toml:4:1: the item has no `slug`, the last part of its page's address",
        "data/team.toml:8:1: frontmatter field `date`: expected a date like `2026-12-01`, found \
         `\"soon\"`",
        "data/team.toml:13:1: this item and the one at data/team.toml:9:1 would both be the page \
         `content/team/b.typ`; give them different slugs",
        "data/team.toml:17:1: this item would be the page `content/team/can.typ`, which is a file",
        "data/team.toml:21:1: `!` has no letters or digits to make a URL from",
    ];
    let expected: Vec<String> = expected
        .iter()
        .map(|message| format!("{message} (from `{from}`)"))
        .collect();
    assert_eq!(errors, expected);
}

#[test]
fn mistakes_in_the_settings() {
    let error = |from: &str| {
        let dir = site(&[
            ("content/team/_from_data.toml", from),
            ("content/team/page.typ", "x"),
        ]);
        load_errors(dir.path()).join("\n")
    };
    let at = "content/team/_from_data.toml";
    for (from, expected) in [
        ("x = 1", "1:1: unknown field `x`"),
        ("items = \"a\"", "1:1: missing field `data`"),
        (
            "data = \"taem\"",
            "1:1: `data`: there is no data file `taem`; did you mean `team`?",
        ),
        (
            "data = \"team\"",
            "1:1: `data`: this is a table, not a list of items; name the list in it with \
             `items`: `members` (`data/team.toml`)",
        ),
        (
            "data = \"team\"\nitems = \"member\"",
            "2:1: `items`: there is no `member` in `data/team.toml`; did you mean `members`?",
        ),
        (
            "data = \"team\"\nitems = \"members\"\ntemplate = \"_x.typ\"",
            "3:1: `template`: there is no Typst file `content/team/_x.typ`",
        ),
        (
            "data = \"team\"\nitems = \"members\"\ntemplate = \"page.typ\"",
            "3:1: `template`: `content/team/page.typ` is a page itself; start its name with `_`",
        ),
        (
            "data = \"team\"\nitems = \"members\"\ntemplate = \"../../../_x.typ\"",
            "3:1: `template`: `../../../_x.typ` is outside the site",
        ),
        (
            "data = \"team\"\nitems = \"members\"\nslug = \"{slug\"",
            "3:1: `slug`: `{slug`: write a field of the item as `{name}`",
        ),
        (
            "data = \"team\"\nitems = \"members\"\n[fields]\nslug = \"name\"",
            "4:1: `fields.slug`: the page's `slug` is set by `slug` at the top of this file",
        ),
    ] {
        let found = error(from);
        assert!(
            found.starts_with(&format!("{at}:{expected}")),
            "{from}\n{found}"
        );
    }
}

#[test]
fn names_no_item_has_are_warnings() {
    let dir = site(&[(
        "content/team/_from_data.toml",
        "data = \"team\"\nitems = \"members\"\ndraft = \"later\"\n[fields]\ntitle = \"nme\"\n",
    )]);
    let at = "content/team/_from_data.toml";
    assert_eq!(
        shown(&build(dir.path()).warnings),
        [format!(
            "{at}:5:1: `fields.title`: no item has the field `nme`; did you mean `name`?"
        )]
    );
    write(dir.path(), &[("data/team.toml", "members = []\n")]);
    let made = build(dir.path());
    assert_eq!(
        shown(&made.warnings),
        [format!(
            "{at}:1:1: the data has no items, so no pages are made from it"
        )]
    );
    assert!(made.succeeded());
}

/// A mistake in the template is the same on every page.
#[test]
fn problems_of_the_template_are_shown_once() {
    let dir = site(&[
        (
            "content/team/_item.typ",
            "#import \"@typeset/web:0.1.0\": item\n#item().role",
        ),
        (
            "content/other.typ",
            "#import \"@typeset/web:0.1.0\": item\n#item()",
        ),
    ]);
    let errors = build(dir.path()).errors;
    let found = shown(&errors);
    assert_eq!(found.len(), 2, "{errors:#?}");
    assert!(
        found[0].contains("item: this page is not made from data"),
        "{found:?}"
    );
    assert!(
        found[1].starts_with("content/team/_item.typ:2:")
            && found[1].contains("does not contain key \"role\""),
        "{found:?}"
    );
    assert_eq!(
        errors[1].hints.last().unwrap(),
        "the page `content/team/ali.typ` is made from data/team.toml:8:1"
    );
    write(dir.path(), &[("content/team/_item.typ", "#let x =")]);
    let errors = build(dir.path()).errors;
    assert_eq!(
        errors.last().unwrap().hints.last().unwrap(),
        "the page `content/team/ali.typ` is made from data/team.toml:8:1; 1 more pages have the \
         same problem"
    );
}

#[test]
fn the_collections_schema_is_for_these_pages_too() {
    let dir = site(&[(
        "content/team/_collection.toml",
        "[schema]\ntitle = { type = \"string\", max = 3 }\nkind = { type = \"enum\", values = \
         [\"animal\"] }\nphoto = { type = \"image\", required = true }\n",
    )]);
    let errors = shown(&build(dir.path()).errors);
    for expected in [
        "data/team.toml:3:1: frontmatter field `title`: must be at most 3 characters long",
        "content/team/_item.typ:2:40: frontmatter field `kind`: expected one of `animal`, found `\"person\"`",
        "content/team/_item.typ:2:2: frontmatter field `photo`: is required",
    ] {
        assert!(
            errors
                .iter()
                .any(|error| error.starts_with(expected) || expected.starts_with(error.as_str())),
            "{expected}\n{errors:#?}"
        );
    }
}

#[test]
fn an_address_taken_by_another_page() {
    let dir = site(&[(
        "content/team/x.typ",
        "#metadata((slug: \"ali\"))<frontmatter>",
    )]);
    assert_eq!(
        shown(&build(dir.path()).errors)[..1],
        [
            "several pages have the URL `/team/ali/`: content/team/ali.typ (from data/team.toml) \
             content/team/x.typ"
        ]
    );
}

/// The template and the item are what PDFs and preview images are made from.
#[test]
fn pdf_and_preview_images() {
    let dir = site(&[
        (
            "site.toml",
            &TOML.replace(
                "minify = false",
                "minify = false\npdf = true\nog_images = true",
            ),
        ),
        (
            "templates/og.typ",
            "#import \"@typeset/web:0.1.0\": item, page as this\n#set page(width: 100pt, height: 50pt)\n\
             #if this().url.contains(\"team\") [#item().name]",
        ),
    ]);
    let names = |build: &Build| -> Vec<String> {
        assert!(build.succeeded(), "{:#?}", build.errors);
        build
            .output
            .as_ref()
            .unwrap()
            .files
            .keys()
            .cloned()
            .collect()
    };
    let first = names(&build(dir.path()));
    assert!(first.contains(&"team/ali/ali.pdf".to_owned()), "{first:#?}");
    let og = |names: &[String]| {
        names
            .iter()
            .find(|name| name.starts_with("og/team/ali."))
            .unwrap()
            .clone()
    };
    // `role` is in no frontmatter: only the item has it.
    write(
        dir.path(),
        &[(
            "templates/og.typ",
            "#import \"@typeset/web:0.1.0\": item, page as this\n#set page(width: 100pt, height: 50pt)\n#if this().url.contains(\"team\") [#item().at(\"role\", default: \"-\")]",
        )],
    );
    let before = og(&names(&build(dir.path())));
    write(
        dir.path(),
        &[("data/team.toml", &(TEAM.to_owned() + "role = \"Boss\"\n"))],
    );
    assert_ne!(before, og(&names(&build(dir.path()))));
}
