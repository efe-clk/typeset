//! Menus: the items of `site.toml` together with the pages that put
//! themselves into a menu, in templates and in Typst.

use std::fs;
use std::path::Path;

use typeset_site::{Compilation, LoadOptions, Rendering, Site, SiteOptions};

/// A menu as `Title(url)`, with `*` for `current`, `+` for `active`, and its
/// children in brackets.
const TEMPLATE: &str = "{% macro show(items) %}{% for i in items %}{{ i.title }}({{ i.url }})\
     {% if i.current %}*{% endif %}{% if i.active %}+{% endif %}\
     {% if i.children %}[{{ show(i.children) }}]{% endif %}{% if not loop.last %} {% endif %}\
     {% endfor %}{% endmacro %}\
     <p>{{ show(site.menus.main) }}</p>{{ page.content }}";

/// The same in Typst.
const TYPST: &str = r#"#import "@typeset/web:0.1.0": menu
#let show-menu(items) = items.map(i => {
  i.title + "(" + i.url + ")" + if i.current { "*" } + if i.active { "+" }
  if i.children.len() > 0 { "[" + show-menu(i.children) + "]" }
}).join(" ")
#show-menu(menu("main"))
"#;

/// A site whose `site.toml` has `config`; every page shows the menu `main`.
fn site(config: &str, files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let write = |path: &str, text: &str| {
        let path = dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    write(
        "site.toml",
        &format!(
            "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/base/\"\n{config}\n\
             [build]\nminify = false\nsearch = false\nnot_found = false\n"
        ),
    );
    for name in ["page", "collection"] {
        write(&format!("templates/{name}.html"), TEMPLATE);
    }
    for (path, text) in files {
        write(path, text);
    }
    dir
}

/// A page with `fields` in its frontmatter that shows the menu itself.
fn page(title: &str, fields: &str) -> String {
    format!("#metadata((title: \"{title}\", {fields})) <frontmatter>\n{TYPST}")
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

fn html<'a>(rendering: &'a Rendering, url: &str) -> &'a str {
    rendering
        .pages
        .iter()
        .find(|page| page.url == url)
        .unwrap_or_else(|| panic!("no page at {url}"))
        .html
        .as_ref()
}

/// The menu on the page at `url`, which templates and Typst agree on.
fn menu(rendering: &Rendering, url: &str) -> String {
    let shown: Vec<&str> = html(rendering, url)
        .split("<p>")
        .skip(1)
        .map(|rest| rest.split("</p>").next().unwrap().trim())
        .collect();
    assert_eq!(shown.len(), 2, "{shown:?}");
    assert_eq!(shown[0], shown[1], "the template and Typst differ at {url}");
    shown[0].to_owned()
}

const MAIN: &str = "[menu]\nmain = [\n\
    { title = \"Home\", url = \"/\" },\n\
    { title = \"Code\", url = \"https://example.org/code\", weight = 20 },\n\
    { title = \"Guide\", url = \"/guide/\", children = [{ title = \"Start\", url = \"/guide/start/\" }] },\n\
    ]\n";

#[test]
fn pages_join_the_menu_in_order() {
    let dir = site(
        MAIN,
        &[
            ("content/index.typ", &page("Index", "")),
            ("content/b.typ", &page("Beta", "menu: \"main\"")),
            (
                "content/a.typ",
                &page("alpha", "menu: (\"main\", \"footer\")"),
            ),
            (
                "content/first.typ",
                &page(
                    "First",
                    "menu: (name: \"main\", weight: -1, title: \"1st\")",
                ),
            ),
            (
                "content/last.typ",
                &page("Last", "menu: ((name: \"main\", weight: 30),)"),
            ),
        ],
    );
    let rendering = build(dir.path());
    assert_eq!(
        menu(&rendering, "/"),
        "1st(/first/) Home(/)*+ Guide(/guide/)[Start(/guide/start/)] alpha(/a/) Beta(/b/) \
         Code(https://example.org/code) Last(/last/)"
    );
    assert!(
        menu(&rendering, "/b/").contains("Home(/) Guide"),
        "home is active only on itself"
    );
    assert!(menu(&rendering, "/b/").contains("Beta(/b/)*+"));
}

#[test]
fn pages_go_below_other_items() {
    let dir = site(
        MAIN,
        &[
            ("content/index.typ", &page("Index", "")),
            // Below a written item, below a written child, below a page.
            (
                "content/x.typ",
                &page(
                    "X",
                    "menu: (name: \"main\", parent: \"/guide\", weight: -1)",
                ),
            ),
            (
                "content/y.typ",
                &page("Y", "menu: (name: \"main\", parent: \"/guide/start/\")"),
            ),
            (
                "content/z.typ",
                &page("Z", "menu: (name: \"main\", parent: \"/x/\")"),
            ),
            ("content/guide/start/deep.typ", &page("Deep", "")),
        ],
    );
    let rendering = build(dir.path());
    assert_eq!(
        menu(&rendering, "/z/"),
        "Home(/) Guide(/guide/)+[X(/x/)+[Z(/z/)*+] Start(/guide/start/)[Y(/y/)]] \
         Code(https://example.org/code)"
    );
    // A page that is not in the menu, below two items that are.
    assert!(
        menu(&rendering, "/guide/start/deep/")
            .contains("Guide(/guide/)+[X(/x/)[Z(/z/)] Start(/guide/start/)+[")
    );
}

#[test]
fn list_pages_are_active_too() {
    let post = |n: u8| page(&format!("P{n}"), "");
    let dir = site(
        "[menu]\nmain = [{ title = \"News\", url = \"/news/\" }, { title = \"New\", url = \"/new/\" }]\n",
        &[
            (
                "content/news/_collection.toml",
                "title = \"News\"\npaginate = 1\n",
            ),
            ("content/news/a.typ", &post(1)),
            ("content/news/b.typ", &post(2)),
        ],
    );
    let rendering = build(dir.path());
    assert!(html(&rendering, "/news/").contains("<p>News(/news/)*+ New(/new/)</p>"));
    assert!(html(&rendering, "/news/page/2/").contains("<p>News(/news/)+ New(/new/)</p>"));
    assert_eq!(menu(&rendering, "/news/a/"), "News(/news/)+ New(/new/)");
}

#[test]
fn each_language_has_its_own_pages() {
    let dir = site(
        "default_lang = \"tr\"\nlanguages = [\"tr\", \"en\"]\n[menu]\nmain = [{ title = \"Ana\", url = \"/\" }]\n\
         [lang.en]\nmenu.main = [{ title = \"Home\", url = \"/en/\" }]\n",
        &[
            ("content/index.typ", &page("Ana", "")),
            ("content/a.typ", &page("Elma", "menu: \"main\"")),
            ("content/a.en.typ", &page("Apple", "menu: \"main\"")),
        ],
    );
    let rendering = build(dir.path());
    assert_eq!(menu(&rendering, "/a/"), "Ana(/) Elma(/a/)*+");
    assert_eq!(menu(&rendering, "/en/a/"), "Home(/en/) Apple(/en/a/)*+");
}

#[test]
fn a_written_item_wins_and_drafts_stay_out() {
    let dir = site(
        MAIN,
        &[
            (
                "content/index.typ",
                &page("Index", "menu: (name: \"main\", title: \"Twice\")"),
            ),
            (
                "content/d.typ",
                &page("Draft", "draft: true, menu: \"main\""),
            ),
        ],
    );
    let (compilation, rendering) = try_build(dir.path());
    assert!(compilation.errors.is_empty(), "{:?}", compilation.errors);
    let shown = menu(&rendering, "/");
    assert!(shown.starts_with("Home(/)*+ Guide"), "{shown}");
    assert!(
        !shown.contains("Twice") && !shown.contains("Draft"),
        "{shown}"
    );
    let warning = compilation
        .warnings
        .iter()
        .find(|warning| warning.message.contains("already has this page"))
        .expect("a warning");
    assert_eq!(warning.location.as_ref().unwrap().file, "content/index.typ");
}

#[test]
fn places_that_cannot_be_are_errors() {
    for (fields, wanted) in [
        (
            "title: \"A\", menu: (name: \"main\", parent: \"/nope/\")",
            "the menu `main` has no item `/nope/` to be the parent; items: /, /guide/, /guide/start/, https://example.org/code",
        ),
        (
            "title: \"A\", menu: (name: \"main\", parent: \"/a/\")",
            "the page would be below itself",
        ),
        (
            "date: datetime(year: 2026, month: 1, day: 1), menu: \"main\"",
            "needs a text",
        ),
        (
            "title: \"A\", menu: (weight: 1)",
            "needs the `name` of the menu",
        ),
        (
            "title: \"A\", menu: (name: \"main\", wieght: 1)",
            "is not known; a menu has `name`",
        ),
        (
            "title: \"A\", menu: (name: \"main\", weight: \"1\")",
            "weight",
        ),
        (
            "title: \"A\", menu: 3",
            "must be the name of a menu or a dictionary",
        ),
        ("title: \"A\", menu: \"\"", "must not be empty"),
    ] {
        let text = format!("#metadata(({fields})) <frontmatter>\nText.\n");
        let dir = site(MAIN, &[("content/a.typ", &text)]);
        let (compilation, _) = try_build(dir.path());
        let found = compilation
            .errors
            .iter()
            .find(|error| error.message.contains(wanted))
            .unwrap_or_else(|| panic!("{fields}: {:?}", compilation.errors));
        let shown = format!("{found:?}");
        assert!(shown.contains("a.typ"), "{fields}: {shown}");
    }
}

#[test]
fn pages_below_each_other_are_an_error() {
    let dir = site(
        "",
        &[
            (
                "content/a.typ",
                &page("A", "menu: (name: \"main\", parent: \"/b/\")"),
            ),
            (
                "content/b.typ",
                &page("B", "menu: (name: \"main\", parent: \"/a/\")"),
            ),
        ],
    );
    let (compilation, _) = try_build(dir.path());
    assert_eq!(compilation.errors.len(), 1, "{:?}", compilation.errors);
    assert!(compilation.errors[0].message.contains("below itself"));
}

#[test]
fn an_unknown_menu_is_an_error_in_typst() {
    let dir = site(
        "[menu]\nfooter = []\n",
        &[("content/a.typ", &page("A", ""))],
    );
    let (compilation, _) = try_build(dir.path());
    let messages = format!("{:?}", compilation.errors);
    assert!(
        messages.contains("menu: there is no menu `main`; menus: footer"),
        "{messages}"
    );
}

#[test]
fn pages_from_data_can_be_in_a_menu() {
    let dir = site(
        MAIN,
        &[
            (
                "data/team.toml",
                "[[members]]\nname = \"Ada\"\nmenu = { name = \"main\", parent = \"/guide/\" }\n",
            ),
            (
                "content/team/_from_data.toml",
                "data = \"team\"\nitems = \"members\"\nslug = \"name\"\n[fields]\ntitle = \"name\"\nmenu = \"menu\"\n",
            ),
            ("content/team/_item.typ", TYPST),
        ],
    );
    let (compilation, rendering) = try_build(dir.path());
    assert!(compilation.errors.is_empty(), "{:?}", compilation.errors);
    assert!(menu(&rendering, "/team/ada/").contains("Ada(/team/ada/)*+"));
}

/// Addresses in a menu are ready for `link` in Typst on a site in a folder.
#[test]
fn links_to_items_get_the_path_of_the_site() {
    let text = "#import \"@typeset/web:0.1.0\": menu, pages\n#metadata((title: \"A\", menu: \"main\")) <frontmatter>\n\
                #menu(\"main\").map(i => link(i.url, i.title)).join()\n\n\
                #pages().map(p => link(p.url, p.title)).join()\n";
    let dir = site("", &[("content/a.typ", text)]);
    let rendering = build(dir.path());
    let page = html(&rendering, "/a/");
    assert_eq!(page.matches("href=\"/base/a/\"").count(), 2, "{page}");
}
