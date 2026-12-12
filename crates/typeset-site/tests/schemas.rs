//! Schemas of collections and data files.

use std::fs;
use std::path::Path;

use typeset_site::build::Build;
use typeset_site::output::OutputFile;
use typeset_site::{LoadOptions, Site, SiteOptions};
use typeset_typst::Diagnostic;

const TOML: &str = "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/\"\n\
                    default_lang = \"en\"\n[build]\nminify = false\nsearch = false\n";

const TEAM: &str = "[[members]]\nslug = \"ayse\"\nname = \"Ayşe\"\njoined = 2024-03-01\n\
                    [[members]]\nslug = \"ali\"\nname = \"Ali\"\njoined = 2025-01-15\n";

const SCHEMA: &str = r#"sort_by = "date"
[schema]
strict = true
title = { type = "string", required = true, max = 20 }
date = { type = "date", required = true }
rating = { type = "int", min = 1, max = 5 }
level = { type = "enum", values = ["basic", "expert"], default = "basic" }
editor = { type = "ref", to = "data:team.members" }
see = { type = "list", items = { type = "ref", to = "collection:blog" } }
"#;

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
            ("content/blog/_collection.toml", SCHEMA),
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

fn html(build: &Build, path: &str) -> String {
    assert!(build.succeeded(), "{:#?}", build.errors);
    match &build.output.as_ref().unwrap().files[path] {
        OutputFile::Page { html, .. } => html.to_string(),
        _ => panic!("not a page"),
    }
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

fn post(fields: &str) -> String {
    format!(
        "#metadata((\n  title: \"Post\",\n  date: datetime(year: 2026, month: 1, day: 2),\n{fields}))<frontmatter>\n"
    )
}

/// Every problem of every page at once, each at its field.
#[test]
fn every_problem_is_shown_at_its_field() {
    let dir = site(&[
        (
            "content/blog/a.typ",
            "#metadata((\n  title: \"A title that is much too long\",\n  rating: 9,\n  \
             level: \"expret\",\n  raiting: 1,\n))<frontmatter>\n",
        ),
        ("content/blog/b.typ", "No frontmatter"),
        // Not a page of the collection, but its list.
        ("content/blog/index.typ", "List"),
    ]);
    let build = build(dir.path());
    let mut found = shown(&build.errors);
    found.sort();
    assert_eq!(
        found,
        [
            "content/blog/a.typ:1:2: frontmatter field `date`: is required",
            "content/blog/a.typ:2:3: frontmatter field `title`: must be at most 20 characters long",
            "content/blog/a.typ:3:3: frontmatter field `rating`: must be at most 5",
            "content/blog/a.typ:4:3: frontmatter field `level`: expected one of `basic`, \
             `expert`, found `\"expret\"`; did you mean `expert`?",
            "content/blog/a.typ:5:3: frontmatter field `raiting`: unknown field; did you mean \
             `rating`?; known: date, editor, level, rating, see, title",
            "content/blog/b.typ: frontmatter field `date`: is required",
            "content/blog/b.typ: frontmatter field `title`: is required",
        ]
    );
    assert_eq!(
        build.errors[0].hints,
        ["the fields of these pages are in `content/blog/_collection.toml`"]
    );
}

/// Fields typeset reads need not be in a strict schema.
#[test]
fn defaults_are_there_for_pages_and_templates() {
    let dir = site(&[
        (
            "content/blog/a.typ",
            &post("  tags: \"x\",\n  summary: \"S\",\n"),
        ),
        (
            "content/index.typ",
            "#import \"@typeset/web:0.1.0\": collection\n\
             #for p in collection(\"blog\") [#repr((p.frontmatter.level, p.frontmatter.rating))]\n",
        ),
        (
            "templates/page.html",
            "{{ page.frontmatter.level | default('-') }} {{ page.frontmatter.rating is none }} {{ page.content }}",
        ),
    ]);
    let build = build(dir.path());
    assert!(html(&build, "blog/a/index.html").starts_with("basic True"));
    let index = html(&build, "index.html");
    assert!(index.contains("(\"basic\", none)"), "{index}");
}

#[test]
fn a_changed_schema_needs_no_clean_build() {
    let dir = site(&[
        ("content/blog/a.typ", &post("")),
        (
            "content/index.typ",
            "#import \"@typeset/web:0.1.0\": collection\n\
             #collection(\"blog\").first().frontmatter.level\n",
        ),
    ]);
    assert!(html(&build(dir.path()), "index.html").contains("basic"));
    let changed = SCHEMA.replace("default = \"basic\"", "default = \"expert\"");
    write(dir.path(), &[("content/blog/_collection.toml", &changed)]);
    assert!(html(&build(dir.path()), "index.html").contains("expert"));
}

#[test]
fn references_are_checked() {
    let dir = site(&[
        (
            "content/blog/a.typ",
            &post(
                "  editor: \"ayse\",\n  see: (\"b\", \"/content/blog/b.typ\", \"deep/c\", \"c\"),\n",
            ),
        ),
        ("content/blog/b.typ", &post("")),
        ("content/blog/deep/c.typ", &post("")),
        ("content/blog/hidden.typ", &post("  draft: true,\n")),
    ]);
    let root = dir.path();
    assert!(build(root).succeeded(), "{:#?}", build(root).errors);
    write(
        root,
        &[(
            "content/blog/a.typ",
            &post("  editor: \"ayşe\",\n  see: (\"b\", \"hidden\", \"x\"),\n"),
        )],
    );
    assert_eq!(
        shown(&build(root).errors),
        [
            "content/blog/a.typ:4:3: frontmatter field `editor`: there is no item with the `slug` \
             `ayşe` in the data `team.members`; did you mean `ayse`?",
            "content/blog/a.typ:5:14: frontmatter field `see.1`: there is no page `hidden` in the \
             collection `blog`; `content/blog/hidden.typ` is left out of the site: it is a draft",
            "content/blog/a.typ:5:24: frontmatter field `see.2`: there is no page `x` in the \
             collection `blog`",
        ]
    );
}

#[test]
fn a_schema_keeps_the_types_of_known_fields() {
    let dir = site(&[(
        "content/blog/_collection.toml",
        "[schema]\ntitle = \"int\"\ndate = \"string\"\nauthor = \"string\"\ntags = { type = \
         \"list\", items = \"int\" }\nx = \"strng\"\n",
    )]);
    let errors = try_load(dir.path()).err().unwrap();
    assert_eq!(shown(&errors).len(), 1, "{errors:#?}");
    assert!(
        shown(&errors)[0].starts_with(
            "content/blog/_collection.toml:6:1: `schema.x.type`: `strng` is not a type"
        ),
        "{errors:#?}"
    );

    write(
        dir.path(),
        &[(
            "content/blog/_collection.toml",
            "[schema]\ntitle = \"int\"\ndate = \"string\"\nauthor = \"string\"\ntags = { type = \
             \"list\", items = \"int\" }\n",
        )],
    );
    let errors = shown(&try_load(dir.path()).err().unwrap());
    assert_eq!(
        errors,
        [
            "content/blog/_collection.toml:3:1: `schema.date`: typeset reads this field itself; \
             its type can be `date` or `datetime`",
            "content/blog/_collection.toml:5:1: `schema.tags`: typeset reads this field itself; \
             its type can be a `list` of `string`s, or `string` for a single one",
            "content/blog/_collection.toml:2:1: `schema.title`: typeset reads this field itself; \
             its type can be `string`, or another kind of text",
        ]
    );
}

/// `("a")` in Typst is `"a"`, not a list.
#[test]
fn one_value_is_a_list_of_it() {
    let dir = site(&[
        (
            "content/blog/_collection.toml",
            "[schema]\nn = { type = \"list\", items = \"int\" }\n",
        ),
        ("content/blog/a.typ", "#metadata((n: (3)))<frontmatter>"),
        (
            "templates/page.html",
            "{{ page.frontmatter.n | default('-') }}",
        ),
    ]);
    let built = build(dir.path());
    assert_eq!(html(&built, "blog/a/index.html").trim(), "[3]");
    write(
        dir.path(),
        &[("content/blog/a.typ", "#metadata((n: (\"x\")))<frontmatter>")],
    );
    assert_eq!(
        shown(&build(dir.path()).errors),
        [
            "content/blog/a.typ:1:12: frontmatter field `n.0`: expected a whole number, found `\"x\"`"
        ]
    );
}

/// One author, from the data; typeset still sees a list.
#[test]
fn an_author_can_be_a_reference() {
    let schema =
        "[schema]\nauthor = { type = \"ref\", to = \"data:team.members\", default = \"ali\" }\n";
    let dir = site(&[
        ("content/blog/_collection.toml", schema),
        ("content/blog/a.typ", "A"),
        (
            "content/blog/b.typ",
            "#metadata((author: \"ayse\"))<frontmatter>",
        ),
        (
            "templates/page.html",
            "{{ page.authors | safe }} {{ page.frontmatter.author | default('-') | safe }}",
        ),
    ]);
    let built = build(dir.path());
    assert_eq!(html(&built, "blog/a/index.html").trim(), "['ali'] ['ali']");
    assert_eq!(
        html(&built, "blog/b/index.html").trim(),
        "['ayse'] ['ayse']"
    );
    write(
        dir.path(),
        &[(
            "content/blog/b.typ",
            "#metadata((author: (\"ayse\", \"ali\")))<frontmatter>",
        )],
    );
    assert_eq!(
        shown(&build(dir.path()).errors),
        ["content/blog/b.typ:1:12: frontmatter field `author`: must have at most 1 items"]
    );
}

#[test]
fn a_language_can_have_its_own_schema() {
    let dir = site(&[
        (
            "site.toml",
            &TOML.replace("[build]", "languages = [\"en\", \"tr\"]\n[build]"),
        ),
        (
            "content/blog/_collection.toml",
            "[schema]\nx = { type = \"int\", required = true }\n",
        ),
        (
            "content/tr/blog/_collection.toml",
            "[schema]\ny = { type = \"int\", default = 7 }\n",
        ),
        ("content/blog/a.typ", "#metadata((x: 1))<frontmatter>"),
        ("content/tr/blog/a.typ", "A"),
        (
            "templates/page.html",
            "{{ page.frontmatter.y | default('-') }}",
        ),
    ]);
    let built = build(dir.path());
    assert_eq!(html(&built, "tr/blog/a/index.html").trim(), "7");
    assert_eq!(html(&built, "blog/a/index.html").trim(), "-");
}

const MEMBERS: &str = r#"[members]
type = "list"
required = true
[members.items]
type = "object"
[members.items.fields]
slug = { type = "string", required = true }
name = { type = "string", required = true }
role = { type = "string", default = "Writer" }
bio = "markup"
joined = "date"
boss = { type = "ref", to = "data:team.members" }
page = "page"
"#;

#[test]
fn data_gets_its_defaults_everywhere() {
    let dir = site(&[
        ("data/team.schema.toml", MEMBERS),
        (
            "data/prices.csv",
            "item,price,stock,new\nBook,12.5,3,true\nPen,2,,false\n",
        ),
        (
            "data/prices.schema.toml",
            "price = \"float\"\nstock = { type = \"int\", default = 0 }\nnew = \"bool\"\n",
        ),
        (
            "data/events.json",
            "[{\"on\": \"2026-12-01\", \"at\": \"2026-12-01T09:30:00+03:00\", \"days\": [\"2026-12-02\"]}]",
        ),
        (
            "data/events.schema.toml",
            "on = \"date\"\nat = \"datetime\"\ndays = { type = \"list\", items = \"date\" }\n",
        ),
        (
            "content/index.typ",
            "#import \"@typeset/web:0.1.0\": data-file\n\
             #for m in data-file(\"team\").members [#repr((m.role, m.joined.year(), m.boss))]\n\
             #data-file(\"prices\").map(p => p.price * p.stock).sum()\n\
             #let e = data-file(\"events\").first()\n\
             #(e.on, e.at, ..e.days).map(d => d.display()).join(\"; \")\n",
        ),
        (
            "templates/page.html",
            "{{ data.team.members[1].role }} {{ data.prices[1].stock + 1 }} \
             {{ data.team.members[0].joined }} {{ page.content }}",
        ),
    ]);
    let page = html(&build(dir.path()), "index.html").replace("&quot;", "\"");
    for part in [
        "Writer 1 2024-03-01",
        "(\"Writer\", 2024, none)",
        "37.5",
        "2026-12-01; 2026-12-01 09:30:00; 2026-12-02",
    ] {
        assert!(page.contains(part), "{part}\n{page}");
    }
}

/// Dates the schema does not mention stay dates.
#[test]
fn a_schema_does_not_take_dates_away() {
    let dir = site(&[
        (
            "data/team.schema.toml",
            "x = { type = \"int\", default = 1 }\n",
        ),
        (
            "content/index.typ",
            "#import \"@typeset/web:0.1.0\": data-file\n\
             #data-file(\"team\").members.map(m => m.joined.year()).sum()\n",
        ),
    ]);
    assert!(html(&build(dir.path()), "index.html").contains("4049"));
}

#[test]
fn problems_of_data_have_their_lines() {
    let items = "a = { type = \"int\", required = true }\nstrict = true\n";
    let dir = site(&[
        (
            "data/team.toml",
            "[[members]]\nslug = \"a\"\nname = \"A\"\n\n[[members]]\nslug = \"b\"\nbio = \"*x\"\n\
             name = 3\n[[members]]\n",
        ),
        ("data/team.schema.toml", MEMBERS),
        ("data/c.csv", "a,b\n1,\nx,2\n\"\",3\n"),
        (
            "data/c.schema.toml",
            "a = { type = \"int\", required = true }\n",
        ),
        (
            "data/j.json",
            "[\n  {\"a\": 1},\n  {\n    \"a\":\n      \"x\",\n    \"b\": 2\n  },\n  {}\n]\n",
        ),
        ("data/j.schema.toml", items),
        ("data/y.yaml", "- a: 1\n- b: 2\n  a: x\n-\n  c: {d: 1}\n"),
        ("data/y.schema.toml", items),
        ("data/z.schema.toml", items),
    ]);
    let errors = shown(&try_load(dir.path()).err().unwrap());
    assert_eq!(
        errors,
        [
            "`data/z.schema.toml`: there is no data file `z` for this schema",
            "data/c.csv:3:1: `1.a`: expected a whole number, found `\"x\"`",
            "data/c.csv:4:1: `2.a`: is required",
            "data/j.json:5:7: `1.a`: expected a whole number, found `\"x\"`",
            "data/j.json:6:10: `1.b`: unknown field; known: a",
            "data/j.json:8:3: `2.a`: is required",
            "data/team.toml:7:1: `members.1.bio`: is not valid Typst markup: unclosed delimiter",
            "data/team.toml:8:1: `members.1.name`: expected text, found `3`",
            "data/team.toml:9:1: `members.2.name`: is required",
            "data/team.toml:9:1: `members.2.slug`: is required",
            "data/y.yaml:2:6: `1.b`: unknown field; known: a",
            "data/y.yaml:3:6: `1.a`: expected a whole number, found `\"x\"`",
            "data/y.yaml:5:6: `2.c`: unknown field; known: a",
            "data/y.yaml:5:3: `2.a`: is required",
        ]
    );
}

#[test]
fn references_in_data_are_checked() {
    let team = |boss: &str, page: &str| format!("{TEAM}boss = \"{boss}\"\npage = \"{page}\"\n");
    let dir = site(&[
        ("data/team.schema.toml", MEMBERS),
        ("data/team.toml", &team("ayse", "/blog/")),
    ]);
    assert!(build(dir.path()).succeeded());
    for page in ["/blog", "/", "/content/index.typ"] {
        write(dir.path(), &[("data/team.toml", &team("ali", page))]);
        assert!(build(dir.path()).succeeded(), "{page}");
    }
    write(dir.path(), &[("data/team.toml", &team("alı", "/blogg/"))]);
    assert_eq!(
        shown(&build(dir.path()).errors),
        [
            "data/team.toml:9:1: `members.1.boss`: there is no item with the `slug` `alı` in the \
             data `team.members`; did you mean `ali`?",
            "data/team.toml:10:1: `members.1.page`: there is no page `/blogg/`; did you mean \
             `/blog/`?",
        ]
    );
}

/// A theme's schema is for the site's file; the site can replace it.
#[test]
fn a_theme_can_bring_the_schema() {
    let dir = site(&[
        (
            "site.toml",
            &TOML.replace("[build]", "theme = \"t\"\n[build]"),
        ),
        (
            "themes/t/theme.toml",
            "schema_version = 1\nname = \"t\"\nversion = \"1.0.0\"\n",
        ),
        (
            "themes/t/data/shop.schema.toml",
            "open = { type = \"bool\", required = true }\n",
        ),
    ]);
    let root = dir.path();
    // The site has no `shop` yet.
    assert!(build(root).succeeded());
    write(root, &[("data/shop.yaml", "city: Muş\n")]);
    assert_eq!(
        shown(&try_load(root).err().unwrap()),
        ["data/shop.yaml:1:1: `open`: is required"]
    );
    write(root, &[("data/shop.schema.toml", "city = \"string\"\n")]);
    assert!(build(root).succeeded());
}

#[test]
fn old_fields_are_warnings_at_their_place() {
    let dir = site(&[
        (
            "content/blog/_collection.toml",
            "[schema]\nstars = { type = \"int\", renamed_from = \"rating\" }\n",
        ),
        ("content/blog/a.typ", "#metadata((rating: 3))<frontmatter>"),
        ("data/a.json", "{\n\"ş\": 0, \"x\": 1}"),
        (
            "data/a.schema.toml",
            "x = { type = \"int\", deprecated = \"use y\" }\n",
        ),
        (
            "templates/page.html",
            "{{ page.frontmatter.stars | default('-') }}",
        ),
    ]);
    let build = build(dir.path());
    assert_eq!(html(&build, "blog/a/index.html").trim(), "3");
    let warnings = shown(&build.warnings);
    for expected in [
        "content/blog/a.typ:1:12: frontmatter field `rating`: has been renamed to `stars`",
        "data/a.json:2:14: `x`: is deprecated: use y",
    ] {
        assert!(warnings.contains(&expected.to_owned()), "{warnings:#?}");
    }
}

#[test]
fn scripts_know_the_fields() {
    let script = |code: &str| {
        format!(
            "import {{ data, type CollectionPage }} from \"typeset\";\n\
             import team from \"typeset/data/team\";\n\
             const posts = data<readonly CollectionPage<\"blog\">[]>(\"posts\");\n{code}\n"
        )
    };
    let dir = site(&[
        ("data/team.schema.toml", MEMBERS),
        ("content/blog/a.typ", &post("")),
        ("templates/page.html", "{{ script('js/main.ts') }}"),
        (
            "assets/js/main.ts",
            &script(
                "const level: \"basic\" | \"expert\" = posts[0]!.frontmatter.level;\n\
                 const rating: number | null = posts[0]!.frontmatter.rating;\n\
                 const role: string | null = team.members[0]!.role;\n\
                 console.log(posts[0]!.title, level, rating, role, posts[0]!.terms.tags);",
            ),
        ),
    ]);
    let root = dir.path();
    assert!(build(root).succeeded(), "{:#?}", build(root).errors);
    for (code, message) in [
        ("console.log(posts[0]!.frontmatter.raiting);", "raiting"),
        ("posts[0]!.frontmatter.rating.toFixed();", "null"),
        ("console.log(team.members[0]!.nmae);", "nmae"),
        ("data<CollectionPage<\"blgo\">>(\"x\");", "blgo"),
    ] {
        write(root, &[("assets/js/main.ts", &script(code))]);
        let errors = build(root).errors;
        assert!(format!("{errors:?}").contains(message), "{errors:#?}");
    }
}

#[test]
fn images_are_looked_for() {
    let schema = "[schema]\ncover = \"image\"\n";
    let cover = |path: &str| format!("#metadata((cover: \"{path}\"))<frontmatter>");
    let dir = site(&[
        ("content/blog/_collection.toml", schema),
        (
            "assets/img/a.svg",
            "<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
        ),
        (
            "content/blog/b.svg",
            "<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
        ),
        (
            "static/c.svg",
            "<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
        ),
    ]);
    for good in [
        "img/a.svg",
        "b.svg",
        "/blog/b.svg",
        "/c.svg",
        "https://x.org/y.png",
    ] {
        write(dir.path(), &[("content/blog/a.typ", &cover(good))]);
        assert!(build(dir.path()).succeeded(), "{good}");
    }
    write(dir.path(), &[("content/blog/a.typ", &cover("x.svg"))]);
    assert_eq!(
        shown(&build(dir.path()).errors),
        ["content/blog/a.typ:1:12: frontmatter field `cover`: the image `x.svg` does not exist"]
    );
}

#[test]
fn a_new_page_has_the_required_fields() {
    let schema = r#"[schema]
title = { type = "string", required = true }
level = { type = "enum", values = ["basic", "expert"], required = true }
rating = { type = "int", min = 1, max = 5, required = true }
editor = { type = "ref", to = "data:team.members", required = true }
on = { type = "date", required = true }
"my field" = { type = "list", items = "string", min = 1, required = true }
place = { type = "object", required = true, fields = { city = { type = "string", required = true }, x = "int" } }
mood = "string"
"#;
    let dir = site(&[("content/blog/_collection.toml", schema)]);
    let today = "datetime(year: 2026, month: 12, day: 12)";
    let fields =
        |page: &str| typeset_site::new_page::fields(dir.path(), Path::new(page), today).unwrap();
    assert_eq!(fields("about"), "");
    assert_eq!(fields("blog/index"), "");
    let text = fields("blog/deep/new");
    assert_eq!(
        text,
        "  editor: \"ali\", // one of: ali, ayse\n  \
           level: \"basic\", // one of: basic, expert\n  \
           \"my field\": (\"TODO\",),\n  \
           on: datetime(year: 2026, month: 12, day: 12),\n  \
           place: (city: \"TODO\"),\n  \
           rating: 1, // 1–5\n"
    );
    // It fits the schema.
    write(
        dir.path(),
        &[(
            "content/blog/new.typ",
            &format!("#metadata((\n  title: \"New\",\n{text}))<frontmatter>\n"),
        )],
    );
    let build = build(dir.path());
    assert!(build.succeeded(), "{:#?}", build.errors);
}

/// A schema that points to nothing says so where a page uses the field.
#[test]
fn wrong_targets_are_shown_where_they_are_used() {
    let dir = site(&[
        (
            "content/blog/_collection.toml",
            "[schema]\na = { type = \"ref\", to = \"collection:blgo\" }\n\
             b = { type = \"ref\", to = \"data:team.member\" }\n\
             c = { type = \"ref\", to = \"data:teams\" }\n",
        ),
        (
            "content/blog/a.typ",
            "#metadata((a: \"x\", b: \"x\", c: \"x\"))<frontmatter>",
        ),
    ]);
    let errors = shown(&build(dir.path()).errors);
    assert_eq!(errors.len(), 3, "{errors:#?}");
    assert!(
        errors[0].contains("there is no collection `blgo`; did you mean `blog`?"),
        "{errors:#?}"
    );
    assert!(errors[1].contains("team.member"), "{errors:#?}");
    assert!(errors[2].contains("teams"), "{errors:#?}");
}

/// The time of a `datetime` may be left out; a `date` has none.
#[test]
fn a_datetime_may_be_a_date() {
    for (kind, time, errors) in [
        ("datetime", "", 0),
        ("datetime", ", hour: 9, minute: 30, second: 0", 0),
        ("date", "", 0),
        ("date", ", hour: 9, minute: 30, second: 0", 1),
    ] {
        let dir = site(&[
            (
                "content/news/_collection.toml",
                &format!("[schema]\ndate = \"{kind}\"\n"),
            ),
            (
                "content/news/a.typ",
                &format!(
                    "#metadata((title: \"A\", date: datetime(year: 2026, month: 1, day: 2{time})))<frontmatter>\n"
                ),
            ),
        ]);
        let found = build(dir.path()).errors;
        assert_eq!(found.len(), errors, "{kind}{time}: {found:?}");
    }
}
