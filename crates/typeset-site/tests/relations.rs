//! Queries (`pages(…)`, `group-by(…)`) in Typst and templates, and the pages
//! that belong with a page: related, series, previous and next, backlinks;
//! word count and reading time.

use std::fs;
use std::path::Path;

use typeset_site::{Compilation, LoadOptions, Rendering, Site, SiteOptions};

const IMPORT: &str = "#import \"@typeset/web:0.1.0\": page, pages, group-by, page-link\n";

/// A site with `files`; `config` is put before `[build]`, `build` into it.
fn site_with(config: &str, build: &str, files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("site.toml"),
        format!(
            "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/base/\"\n{config}\n\
             [build]\nminify = false\nsearch = false\nnot_found = false\n{build}\n"
        ),
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("content")).unwrap();
    for (path, source) in files {
        let path = dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, source).unwrap();
    }
    dir
}

fn site(files: &[(&str, &str)]) -> tempfile::TempDir {
    site_with("[taxonomies]\ntags = {}\nseries = {}", "", files)
}

fn try_build(root: &Path) -> (Compilation, Rendering) {
    let options = SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        offline: true,
        // 2027-01-01: after every date in these tests.
        now: Some(1_798_761_600),
        ..SiteOptions::default()
    };
    let site = Site::load(root, &options).unwrap_or_else(|err| panic!("{err}"));
    let compilation = site.compile();
    let rendering = site.render(&compilation);
    (compilation, rendering)
}

fn build(root: &Path) -> Rendering {
    let (compilation, rendering) = try_build(root);
    assert!(compilation.errors.is_empty(), "{:?}", compilation.errors);
    assert!(rendering.errors.is_empty(), "{:?}", rendering.errors);
    rendering
}

fn errors(root: &Path) -> String {
    let (compilation, rendering) = try_build(root);
    compilation
        .errors
        .iter()
        .chain(&rendering.errors)
        .map(|error| error.message.clone())
        .collect::<Vec<_>>()
        .join("\n")
}

fn html<'a>(rendering: &'a Rendering, url: &str) -> &'a str {
    rendering
        .pages
        .iter()
        .find(|page| page.url == url)
        .unwrap_or_else(|| panic!("no page at {url}"))
        .html
        .as_ref()
}

/// The text of the paragraphs `key: value` of a page.
fn shown(html: &str) -> Vec<String> {
    html.split("<p>")
        .skip(1)
        .map(|rest| rest.split("</p>").next().unwrap().trim().to_owned())
        .collect()
}

fn post(title: &str, date: &str, more: &str) -> String {
    let date: Vec<&str> = date.split('-').collect();
    format!(
        "#metadata((title: \"{title}\", date: datetime(year: {}, month: {}, day: {}), {more}))\
         <frontmatter>\n{title}",
        date[0], date[1], date[2]
    )
}

/// A blog with posts of two years, and two pages outside of it.
fn blog(more: &[(&str, &str)]) -> tempfile::TempDir {
    let posts = [
        post("Ada", "2025-03-01", "tags: (\"Rust\", \"web\"), level: 2"),
        post("berk", "2026-01-05", "tags: \"rust\", level: 1"),
        post("Can", "2026-01-20", "tags: (\"web\",), level: 2"),
        post("Deniz", "2026-07-01", "tags: ()"),
    ];
    let mut files = vec![
        ("content/blog/_collection.toml", "title = \"Blog\"\n"),
        ("content/blog/a.typ", posts[0].as_str()),
        ("content/blog/b.typ", &posts[1]),
        ("content/blog/c.typ", &posts[2]),
        ("content/blog/d.typ", &posts[3]),
        (
            "content/about.typ",
            "#metadata((title: \"About\"))<frontmatter>\nUs",
        ),
    ];
    files.extend_from_slice(more);
    site(&files)
}

/// What each query gives, as `query → titles`, in Typst.
fn in_typst(queries: &[&str]) -> Vec<String> {
    let mut source = format!(
        "#metadata((title: \"Query\"))<frontmatter>\n{IMPORT}#let all(ps) = ps.map(p => p.title).join(\" \")\n"
    );
    for query in queries {
        source += &format!("\n#all(pages({query}))\n");
    }
    let dir = blog(&[("content/query.typ", &source)]);
    let rendering = build(dir.path());
    shown(html(&rendering, "/query/"))
}

/// The same in a template.
fn in_template(queries: &[&str]) -> Vec<String> {
    let mut template = String::new();
    for query in queries {
        template +=
            &format!("<p>{{{{ pages({query}) | map(attribute=\"title\") | join(\" \") }}}}</p>\n");
    }
    let dir = blog(&[
        (
            "content/query.typ",
            "#metadata((title: \"Query\", template: \"query.html\"))<frontmatter>",
        ),
        ("templates/query.html", &template),
    ]);
    let rendering = build(dir.path());
    shown(html(&rendering, "/query/"))
}

#[test]
fn queries_give_the_same_in_typst_and_templates() {
    let typst = in_typst(&[
        "",
        "collection: \"blog\"",
        "collection: \"blog\", limit: 2, offset: 1",
        "taxonomy: \"tags\", term: \"rust\"",
        "taxonomy: \"tags\", term: \"Rust\"",
        "taxonomy: \"tags\"",
        "collection: \"blog\", taxonomy: \"tags\", term: \"web\"",
        "sort: \"title\"",
        "sort: \"-date\", lang: \"en\"",
        "collection: \"blog\", sort: (\"level\", \"-title\")",
        "collection: \"blog\", sort: \"-level\"",
        "where: p => p.frontmatter.at(\"level\", default: 0) == 2",
        "sort: \"title\", offset: 99",
        "collection: \"blog\", lang: none",
    ]);
    let template = in_template(&[
        "",
        "collection=\"blog\"",
        "collection=\"blog\", limit=2, offset=1",
        "taxonomy=\"tags\", term=\"rust\"",
        "taxonomy=\"tags\", term=\"Rust\"",
        "taxonomy=\"tags\"",
        "collection=\"blog\", taxonomy=\"tags\", term=\"web\"",
        "sort=\"title\"",
        "sort=\"-date\", lang=\"en\"",
        "collection=\"blog\", sort=[\"level\", \"-title\"]",
        "collection=\"blog\", sort=\"-level\"",
        "where={\"level\": 2}",
        "sort=\"title\", offset=99",
        "collection=\"blog\", lang=none",
    ]);
    let expected = [
        "About Ada berk Can Deniz Query",
        "Deniz Can berk Ada",
        "Can berk",
        "berk Ada",
        "berk Ada",
        "Ada berk Can",
        "Can Ada",
        "About Ada berk Can Deniz Query",
        "Deniz Can berk Ada About Query",
        "berk Can Ada Deniz",
        "Ada Can berk Deniz",
        "Ada Can",
        "Deniz Can berk Ada",
    ];
    // A query without pages makes no paragraph in Typst.
    assert_eq!(typst, expected);
    let template: Vec<String> = template.into_iter().filter(|t| !t.is_empty()).collect();
    assert_eq!(template, expected);
}

#[test]
fn pages_is_still_a_list_in_templates() {
    let dir = blog(&[(
        "templates/page.html",
        "<p>{{ pages | length }} {{ pages[0].title }} {{ pages[:2] | length }} \
         {% for p in pages %}{{ p.title }}{% if not loop.last %},{% endif %}{% endfor %}</p>",
    )]);
    let rendering = build(dir.path());
    assert_eq!(
        shown(html(&rendering, "/about/")),
        ["5 About 2 About,Ada,berk,Can,Deniz"]
    );
}

#[test]
fn groups_are_the_same_in_typst_and_templates() {
    let source = format!(
        "#metadata((title: \"Query\", template: \"query.html\"))<frontmatter>\n{IMPORT}\
         #let all(groups) = groups.map(g => {{
           let name = if g.name == none {{ \"none\" }} else {{ str(g.name) }}
           let date = if g.date == none {{ \"-\" }} else {{ g.date.display() }}
           let url = if g.url == none {{ \"-\" }} else {{ g.url }}
           name + \" \" + date + \" \" + url + \" \" + g.pages.map(p => p.title).join(\"+\")
         }}).join(\"; \")
         #let posts = pages(sort: \"-date\")\n\
         #all(group-by(posts, \"year\"))\n\n\
         #all(group-by(posts, \"month\"))\n\n\
         #all(group-by(posts, \"tags\"))\n\n\
         #all(group-by(posts, \"level\"))\n"
    );
    let template = "{{ page.content }}\n{% for by in [\"year\", \"month\", \"tags\", \"level\"] %}<p>\
         {% for g in pages(sort=\"-date\") | group_by(by) %}{{ g.name if g.name is not none else \"none\" }} \
         {{ g.date or \"-\" }} {{ g.url or \"-\" }} {{ g.pages | map(attribute=\"title\") | join(\"+\") }}\
         {% if not loop.last %}; {% endif %}{% endfor %}</p>{% endfor %}";
    let dir = blog(&[
        ("content/query.typ", &source),
        ("templates/query.html", template),
    ]);
    let rendering = build(dir.path());
    let expected = [
        "2026 2026-01-01 - Deniz+Can+berk; 2025 2025-01-01 - Ada; none - - About+Query",
        "2026-07 2026-07-01 - Deniz; 2026-01 2026-01-01 - Can+berk; \
         2025-03 2025-03-01 - Ada; none - - About+Query",
        "rust - /base/tags/rust/ berk+Ada; web - /base/tags/web/ Can+Ada; \
         none - - Deniz+About+Query",
        "2 - - Can+Ada; 1 - - berk; none - - Deniz+About+Query",
    ];
    let shown = shown(html(&rendering, "/query/"));
    // In Typst a URL is the path on the site; `link` adds that of `base_url`.
    let in_typst = expected.map(|line| line.replace("/base/", "/"));
    assert_eq!(shown[..4], in_typst, "Typst");
    assert_eq!(shown[4..], expected, "templates");
}

#[test]
fn mistakes_in_queries_are_errors() {
    for (query, message) in [
        (
            "collection: \"blgo\"",
            "pages: there is no collection `blgo`; collections: blog",
        ),
        (
            "taxonomy: \"tag\"",
            "pages: there is no taxonomy `tag`; taxonomies: series, tags",
        ),
        ("term: \"rust\"", "pages: `term` needs its `taxonomy`"),
        (
            "sort: \"-levle\"",
            "pages: no page has a field `levle` to sort by",
        ),
        ("where: true", "pages: `where` must be a function"),
        ("limit: -1", "must be whole numbers"),
        ("lang: \"xx\"", "pages: there is no language"),
    ] {
        let source = format!("{IMPORT}#pages({query}).len()");
        let dir = blog(&[("content/query.typ", &source)]);
        let errors = errors(dir.path());
        assert!(errors.contains(message), "{query}: {errors}");
    }
    for (query, message) in [
        (
            "pages(collection=\"blgo\")",
            "pages(): there is no collection `blgo`; collections: blog",
        ),
        (
            "pages(taxonomy=\"tag\")",
            "pages(): there is no taxonomy `tag`; taxonomies: series, tags",
        ),
        (
            "pages(term=\"rust\")",
            "pages(): `term` needs its `taxonomy`",
        ),
        (
            "pages(sort=\"-levle\")",
            "pages(): no page has a field `levle`",
        ),
        (
            "pages(where={\"levle\": 1})",
            "pages(): no page has a field `levle`",
        ),
        ("pages(where=1)", "pages(): `where` must be a map"),
        (
            "pages(lang=\"xx\")",
            "pages(): there is no language `xx`; languages: en",
        ),
        ("pages(\"blog\")", "pages(): expected named arguments only"),
        ("pages(colection=\"blog\")", "colection"),
        (
            "pages | group_by(\"levle\")",
            "group_by: no page has a field `levle`",
        ),
    ] {
        let template = format!("{{{{ {query} }}}}");
        let dir = blog(&[("templates/page.html", &template)]);
        let errors = errors(dir.path());
        assert!(errors.contains(message), "{query}: {errors}");
    }
}

#[test]
fn queries_are_about_the_pages_language() {
    let files = [
        ("content/blog/_collection.toml", ""),
        (
            "content/blog/a.typ",
            "#metadata((title: \"En\", tags: \"x\"))<frontmatter>",
        ),
        (
            "content/tr/blog/a.typ",
            "#metadata((title: \"Tr\", tags: \"x\"))<frontmatter>",
        ),
        (
            "templates/page.html",
            "<p>{{ pages(collection=\"blog\") | map(attribute=\"title\") | join(\" \") }}\
             {{ pages(taxonomy=\"tags\") | map(attribute=\"title\") | join(\" \") }}\
             {{ pages(taxonomy=\"tags\", lang=none) | map(attribute=\"title\") | join(\" \") }}\
             {{ pages() | map(attribute=\"title\") | join(\" \") }}</p>",
        ),
    ];
    let dir = site_with("languages = [\"en\", \"tr\"]", "", &files);
    let rendering = build(dir.path());
    assert_eq!(shown(html(&rendering, "/blog/a/")), ["EnEnEn TrEn Tr"]);
    assert_eq!(shown(html(&rendering, "/tr/blog/a/")), ["TrTrEn TrEn Tr"]);
}

/// Writes every relation of a page, in a template and in Typst.
const RELATIONS: &str = "<p>related {{ page.related | map(attribute=\"title\") | join(\" \") }}</p>\
    <p>around {{ page.previous.title if page.previous else \"-\" }} {{ page.next.title if page.next else \"-\" }}</p>\
    <p>backlinks {{ page.backlinks | map(attribute=\"title\") | join(\" \") }}</p>\
    <p>series {% if page.series %}{{ page.series.name }} {{ page.series.url }} {{ page.series.position }}/{{ page.series.total }} \
    {{ page.series.pages | map(attribute=\"title\") | join(\" \") }} \
    {{ page.series.previous.title if page.series.previous else \"-\" }} \
    {{ page.series.next.title if page.series.next else \"-\" }}{% endif %}</p>";

const RELATIONS_TYPST: &str = r#"
#let data = page()
#let titles(ps) = ps.map(p => p.title).join(" ")
#let one(p) = if p == none { "-" } else { p.title }

related #titles(data.related)

around #one(data.previous) #one(data.next)

backlinks #titles(data.backlinks)

series #if data.series != none {
  let s = data.series
  [#s.name #s.url #s.position/#s.total #titles(s.pages) #one(s.previous) #one(s.next)]
}
"#;

#[test]
fn pages_know_the_pages_that_belong_with_them() {
    let a = post(
        "A",
        "2026-01-01",
        "tags: (\"x\", \"y\"), series: \"Learn Rust\"",
    );
    let b = post(
        "B",
        "2026-01-02",
        "tags: (\"x\", \"y\"), series: \"Learn Rust\", series_order: 2",
    );
    // `page()` in the page itself.
    let c = post(
        "C",
        "2026-01-03",
        "tags: (\"Y\", \"x\"), series: \"learn rust\", series_order: 1",
    ) + "\n"
        + IMPORT
        + "#page-link(\"b.typ\")[B]\n"
        + RELATIONS_TYPST;
    let d = post("D", "2026-01-04", "tags: \"x\"")
        + "\n"
        + IMPORT
        + "#page-link(\"c.typ#top\")[C] #page-link(\"d.typ\")[me] #link(\"/blog/a/\")[A] \
           #link(\"https://example.com/\")[else]";
    let e = post("E", "2025-01-04", "tags: (\"y\", \"x\", \"x\")")
        + "\n#link(\"/blog/c/#top\")[C]#link(\"/blog/c/\")[C]";
    let dir = site(&[
        ("content/blog/_collection.toml", ""),
        ("content/blog/a.typ", &a),
        ("content/blog/b.typ", &b),
        ("content/blog/c.typ", &c),
        ("content/blog/d.typ", &d),
        ("content/blog/e.typ", &e),
        (
            "templates/page.html",
            &format!("{{{{ page.content }}}}{RELATIONS}"),
        ),
    ]);
    let rendering = build(dir.path());
    let c = shown(html(&rendering, "/blog/c/"));
    let expected = [
        "related B A E",
        "around D B",
        "backlinks D E",
        "series Learn Rust /base/series/learn-rust/ 1/3 C B A - B",
    ];
    assert_eq!(c[c.len() - 4..], expected, "templates");
    let in_typst = expected.map(|line| line.replace("/base/", "/"));
    assert_eq!(c[c.len() - 8..c.len() - 4], in_typst, "Typst");
    let last = |url: &str| {
        let shown = shown(html(&rendering, url));
        shown[shown.len() - 4..].join("|")
    };
    // The link of C does not count: C reads the site data.
    assert_eq!(
        last("/blog/b/"),
        "related C A E|around C A|backlinks|series Learn Rust /base/series/learn-rust/ 2/3 C B A C A"
    );
    // All have `x` in common: newest first.
    assert_eq!(
        last("/blog/d/"),
        "related C B A|around - C|backlinks|series"
    );
    assert_eq!(
        last("/blog/e/"),
        "related C B A|around A -|backlinks|series"
    );
}

#[test]
fn related_pages_have_settings() {
    let a = post("A", "2026-01-01", "tags: \"x\", topics: \"t\"");
    let b = post("B", "2026-01-02", "tags: \"x\"");
    let c = post("C", "2026-01-03", "topics: \"t\"");
    let files = [
        ("content/a.typ", a.as_str()),
        ("content/b.typ", &b),
        ("content/c.typ", &c),
        (
            "templates/page.html",
            "<p>{{ page.related | map(attribute=\"title\") | join(\" \") }}</p>",
        ),
    ];
    let taxonomies = "[taxonomies]\ntags = {}\ntopics = {}\nseries = {}";
    for (setting, expected) in [
        ("", "C B"),
        ("related = { by = [\"tags\"] }", "B"),
        ("related = { limit = 1 }", "C"),
        ("related = { limit = 0 }", ""),
    ] {
        let dir = site_with(taxonomies, setting, &files);
        let rendering = build(dir.path());
        assert_eq!(shown(html(&rendering, "/a/")), [expected], "{setting}");
    }
}

#[test]
fn words_are_counted() {
    let words = "word ".repeat(401);
    let long = format!("#metadata((title: \"Long\"))<frontmatter>\n{words}");
    let list = format!(
        "#metadata((title: \"List\"))<frontmatter>\n{IMPORT}\
         #pages().map(p => p.title + \" \" + repr(p.reading_time)).join(\", \")"
    );
    let files = [
        ("content/long.typ", long.as_str()),
        ("content/list.typ", &list),
        (
            "content/empty.typ",
            "#metadata((title: \"Empty\"))<frontmatter>",
        ),
        (
            "templates/page.html",
            "{{ page.content }}<p>{{ page.word_count }} {{ page.reading_time }}: \
             {{ pages | map(attribute=\"reading_time\") | join(\" \") }}</p>",
        ),
    ];
    let dir = site(&files);
    let rendering = build(dir.path());
    let last = |url: &str| shown(html(&rendering, url)).pop().unwrap();
    assert_eq!(last("/long/"), "401 3: 0 1 3");
    assert_eq!(last("/empty/"), "0 0: 0 1 3");
    // A list's own text is not final while pages are compiled.
    assert_eq!(
        shown(html(&rendering, "/list/")),
        ["Empty 0, List none, Long 3", "6 1: 0 1 3"]
    );

    for setting in ["reading_speed = 401", "reading_speed = { en = 401 }"] {
        let dir = site_with("", setting, &files);
        let rendering = build(dir.path());
        let shown = shown(html(&rendering, "/long/")).pop().unwrap();
        assert!(shown.starts_with("401 1:"), "{setting}: {shown}");
    }
}

#[test]
fn generated_pages_have_the_same_fields() {
    let dir = blog(&[
        (
            "templates/collection.html",
            &format!("{{{{ page.word_count }}}}{{{{ page.reading_time }}}}{RELATIONS}"),
        ),
        (
            "templates/term.html",
            &format!("{{{{ page.word_count }}}}{{{{ page.reading_time }}}}{RELATIONS}"),
        ),
    ]);
    let rendering = build(dir.path());
    for url in ["/blog/", "/tags/rust/"] {
        assert_eq!(
            shown(html(&rendering, url)),
            ["related", "around - -", "backlinks", "series"]
        );
    }
}

#[test]
fn wrong_settings_are_errors() {
    for (setting, message) in [
        (
            "related = { by = [\"tag\"] }",
            "build: `related.by` has `tag`, which is not a taxonomy; taxonomies: categories, tags",
        ),
        ("related = { limt = 1 }", "limt"),
        (
            "reading_speed = 0",
            "build: `reading_speed` must be at least 1",
        ),
        (
            "reading_speed = { tr = 100 }",
            "build: `reading_speed` has `tr`, which is not in `languages`",
        ),
    ] {
        let dir = site_with("", setting, &[]);
        let error = match Site::load(dir.path(), &SiteOptions::default()) {
            Ok(_) => panic!("{setting} was accepted"),
            Err(error) => error.to_string(),
        };
        assert!(error.contains(message), "{setting}: {error}");
    }
}

#[test]
fn pages_left_out_belong_with_nobody() {
    let published = post("A", "2026-01-01", "tags: \"x\", series: \"S\"");
    let draft = post("B", "2026-01-02", "tags: \"x\", series: \"S\", draft: true")
        + "\n#link(\"/blog/a/\")[A]";
    let dir = site(&[
        ("content/blog/_collection.toml", ""),
        ("content/blog/a.typ", &published),
        ("content/blog/b.typ", &draft),
        ("templates/page.html", RELATIONS),
    ]);
    let rendering = build(dir.path());
    assert_eq!(
        shown(html(&rendering, "/blog/a/")),
        [
            "related",
            "around - -",
            "backlinks",
            "series S /base/series/s/ 1/1 A - -"
        ]
    );
}

/// What a page says about itself is there without asking for it first, also
/// what it does not have while the other pages are not known.
#[test]
fn a_page_uses_its_own_fields_directly() {
    let text = format!(
        "{IMPORT}#let tag = \"x\"\n#metadata((title: \"Own\", series: \"S\", tags: tag, \
         date: datetime(year: 2026, month: 5, day: 4)))<frontmatter>\n\
         #let me = page()\n\
         #me.date.display(\"[day].[month]\") #me.series.name #me.series.position #me.title.len() #me.terms.tags.first()"
    );
    let other = format!(
        "{IMPORT}#metadata((title: \"Other\"))<frontmatter>\n\
         #pages().find(p => p.title == \"Own\").date.display(\"[year]\")"
    );
    let dir = site(&[("content/own.typ", &text), ("content/other.typ", &other)]);
    let rendering = build(dir.path());
    assert!(html(&rendering, "/own/").contains("04.05 S 1 3 x"));
    assert!(html(&rendering, "/other/").contains("2026"));

    // A real mistake is still one, and shown as such.
    let dir = site(&[(
        "content/own.typ",
        &text.replace("#me.series.name", "#me.sereis"),
    )]);
    assert!(errors(dir.path()).contains("sereis"));
}

/// What the built-in themes show of data, menus, series and related pages.
#[test]
fn themes_show_what_belongs_with_a_page() {
    fn copy(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let to = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy(&entry.path(), &to);
            } else {
                fs::copy(entry.path(), to).unwrap();
            }
        }
    }
    let themes = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/showcase/themes");
    for theme in ["default", "docs"] {
        let dir = site_with(
            &format!(
                "theme = \"{theme}\"\n[taxonomies]\ntags = {{}}\nseries = {{}}\n[menu]\n\
                 main = [{{ title = \"Team\", url = \"/team/\" }}, {{ title = \"About\", url = \"/about/\" }}]\n"
            ),
            "",
            &[
                (
                    "data/team.toml",
                    "[[people]]\ncode = \"ada\"\nname = \"Ada\"\ntags = [\"x\"]\npart = \"Intro\"\n\
                     [[people]]\ncode = \"bo\"\nname = \"Bo\"\ntags = [\"x\"]\npart = \"Intro\"\n",
                ),
                (
                    "content/team/_collection.toml",
                    "title = \"Team\"\nsort_by = \"title\"\n",
                ),
                (
                    "content/team/_from_data.toml",
                    "data = \"team\"\nitems = \"people\"\nslug = \"code\"\n[fields]\n\
                     title = \"name\"\ntags = \"tags\"\nseries = \"part\"\n",
                ),
                (
                    "content/team/_item.typ",
                    "#import \"@typeset/web:0.1.0\": item\n#metadata((menu: (name: \"main\", \
                     parent: \"/team/\")))<frontmatter>\nThis is #item().name.\n",
                ),
            ],
        );
        copy(&themes.join(theme), &dir.path().join("themes").join(theme));
        let rendering = build(dir.path());
        let page = html(&rendering, "/team/ada/");
        let part = |tag: &str| {
            let start = page.find(&format!("<{tag}")).unwrap();
            let end = page.find(&format!("</{tag}>")).unwrap();
            &page[start..end]
        };
        insta::assert_snapshot!(
            format!("{theme}_page_from_data"),
            format!("{}\n\n{}", part("nav"), part("main"))
        );
    }
}
