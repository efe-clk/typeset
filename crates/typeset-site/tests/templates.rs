//! Rendering pages with templates.

use std::fs;
use std::path::Path;

use typeset_site::{LoadOptions, Site, SiteOptions};

/// A site with `site.toml` (plus `config`) and the given files, relative to
/// the site root.
fn site(config: &str, files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let base = if config.contains("base_url") {
        ""
    } else {
        "base_url = \"https://example.com\"\n"
    };
    fs::write(
        dir.path().join("site.toml"),
        format!(
            "schema_version = 1\ntitle = \"Site & Co\"\n{base}{config}\n[build]\nminify = false\nnot_found = false\n"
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

fn options() -> SiteOptions {
    SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        offline: true,
        // 2027-01-01: after every date in these tests.
        now: Some(1_798_761_600),
        ..SiteOptions::default()
    }
}

/// Renders the site; returns the HTML of each page by URL, or the errors.
fn render(root: &Path) -> Result<Vec<(String, String)>, Vec<String>> {
    let site = Site::load(root, &options()).map_err(|err| vec![err.to_string()])?;
    let compilation = site.compile();
    assert!(compilation.succeeded(), "{:#?}", compilation.errors);
    let rendering = site.render(&compilation);
    if rendering.errors.is_empty() {
        Ok(rendering
            .pages
            .into_iter()
            .map(|page| (page.url, page.html.to_string()))
            .collect())
    } else {
        Err(rendering.errors.into_iter().map(|e| e.message).collect())
    }
}

fn only_page(root: &Path) -> String {
    let pages = render(root).unwrap();
    assert_eq!(pages.len(), 1);
    pages.into_iter().next().unwrap().1
}

#[test]
fn built_in_templates_make_a_complete_page() {
    let dir = site(
        "default_lang = \"tr\"\n[menu]\nmain = [{ title = \"Hakkında\", url = \"/about/\" }]",
        &[(
            "content/about.typ",
            "#metadata((title: \"Hakkında <biz>\", summary: \"Kısa\", \
             date: datetime(year: 2026, month: 12, day: 1)))<frontmatter>\nMetin *kalın*.",
        )],
    );
    let html = only_page(dir.path());
    assert_eq!(
        html,
        r#"<!doctype html>
<html lang="tr">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Hakkında &lt;biz&gt; · Site &amp; Co</title>
<meta name="description" content="Kısa">
<link rel="canonical" href="https://example.com/about/">
<meta property="og:type" content="article">
<meta property="og:title" content="Hakkında &lt;biz&gt;">
<meta property="og:url" content="https://example.com/about/">
<meta property="og:site_name" content="Site &amp; Co">
<meta property="og:description" content="Kısa">
<meta property="article:published_time" content="2026-12-01T00:00:00Z">
<meta property="article:modified_time" content="2026-12-01T00:00:00Z">
<meta name="twitter:card" content="summary">
<script type="application/ld+json">{"@context":"https://schema.org","@graph":[{"@type":"Article","headline":"Hakkında \u003cbiz\u003e","url":"https://example.com/about/","mainEntityOfPage":"https://example.com/about/","inLanguage":"tr","datePublished":"2026-12-01T00:00:00Z","dateModified":"2026-12-01T00:00:00Z","author":[{"@type":"Organization","name":"Site \u0026 Co"}],"publisher":{"@type":"Organization","name":"Site \u0026 Co"},"description":"Kısa"},{"@type":"BreadcrumbList","itemListElement":[{"@type":"ListItem","position":1,"name":"Site \u0026 Co","item":"https://example.com/"},{"@type":"ListItem","position":2,"name":"Hakkında \u003cbiz\u003e","item":"https://example.com/about/"}]}]}</script>

</head>
<body>
<header>
<a href="/">Site &amp; Co</a>
<nav>
<ul>
<li><a href="/about/" aria-current="page">Hakkında</a></li>
</ul>
</nav>
<link rel="stylesheet" href="/pagefind/pagefind-component-ui.css">
<script src="/pagefind/pagefind-component-ui.js" type="module"></script>
<pagefind-searchbox></pagefind-searchbox>
</header>
<main id="main" data-pagefind-body>

<article>
<h1>Hakkında &lt;biz&gt;</h1>
<p><time datetime="2026-12-01">2026-12-01</time></p>
<p>Metin <strong>kalın</strong>.</p>
</article>

</main>
</body>
</html>"#
    );
}

#[test]
fn site_templates_override_the_theme_and_the_theme_overrides_built_ins() {
    let dir = site(
        "theme = \"plain\"",
        &[
            ("content/a.typ", "A"),
            (
                "content/b.typ",
                "#metadata((template: \"post.html\", title: \"B\"))<frontmatter>\nB",
            ),
            (
                "themes/plain/templates/base.html",
                "THEME BASE {% block main %}{% endblock %}",
            ),
            (
                "themes/plain/templates/post.html",
                "THEME POST {{ page.title }}",
            ),
            (
                "templates/page.html",
                "{% extends \"base.html\" %}{% block main %}SITE PAGE {{ page.content }}{% endblock %}",
            ),
            ("templates/partials/x.html", "partial"),
        ],
    );
    let pages = render(dir.path()).unwrap();
    assert_eq!(
        pages,
        [
            ("/a/".to_owned(), "THEME BASE SITE PAGE <p>A</p>".to_owned()),
            ("/b/".to_owned(), "THEME POST B".to_owned()),
        ]
    );
}

#[test]
fn templates_see_the_site_and_all_pages() {
    let dir = site(
        "base_url = \"https://example.com/blog\"\n[extra]\nauthor = \"Ada\"",
        &[
            (
                "content/index.typ",
                "#metadata((title: \"Home\"))<frontmatter>",
            ),
            (
                "content/news/first.typ",
                "#metadata((title: \"First\", date: datetime(year: 2026, month: 3, day: 9)))<frontmatter>",
            ),
            (
                "templates/page.html",
                "{{ site.extra.author }} {{ lang }} {{ page.url }} {{ page.permalink }} \
                 {{ url('/news/') }} {{ url('/news/', absolute=true) }}\n\
                 {% for p in pages %}[{{ p.url }} {{ p.title }}\
                 {% if p.date %} {{ p.date | date('[day].[month].[year]') }}{% endif %}]{% endfor %}",
            ),
        ],
    );
    let pages = render(dir.path()).unwrap();
    assert_eq!(
        pages[0].1,
        "Ada en /blog/ https://example.com/blog/ /blog/news/ https://example.com/blog/news/\n\
         [/blog/ Home][/blog/news/first/ First 09.03.2026]"
    );
}

#[test]
fn template_errors_name_the_page_and_template() {
    let dir = site(
        "",
        &[
            (
                "content/a.typ",
                "#metadata((template: \"missing.html\"))<frontmatter>",
            ),
            ("content/b.typ", "B"),
            ("templates/page.html", "{{ page.titel }}"),
        ],
    );
    let errors = render(dir.path()).unwrap_err();
    assert_eq!(errors.len(), 2, "{errors:#?}");
    assert!(
        errors[0].starts_with(
            "content/a.typ: template `missing.html`: the template `missing.html` does not exist"
        ),
        "{}",
        errors[0]
    );
    assert!(
        errors[1].starts_with("content/b.typ: template `page.html`: templates/page.html: "),
        "{}",
        errors[1]
    );
    assert!(errors[1].contains("undefined"), "{}", errors[1]);
}

#[test]
fn syntax_errors_are_reported_when_loading() {
    let dir = site(
        "",
        &[
            ("templates/page.html", "ok\n{% if %}"),
            ("templates/other.html", "{{ x }"),
        ],
    );
    let errors = render(dir.path()).unwrap_err();
    let message = &errors[0];
    assert!(
        message.contains("templates/other.html: syntax error"),
        "{message}"
    );
    assert!(
        message.contains("templates/page.html: syntax error"),
        "{message}"
    );
    assert!(message.contains("page.html:2"), "{message}");
}

#[test]
fn missing_theme_is_an_error() {
    let dir = site("theme = \"nope\"", &[]);
    let errors = render(dir.path()).unwrap_err();
    assert_eq!(
        errors,
        ["the theme `nope` does not exist; expected the folder `themes/nope`"]
    );
}

#[test]
fn a_site_extends_its_themes_template_and_keeps_built_in_parts() {
    let dir = site(
        "theme = \"plain\"",
        &[
            ("content/index.typ", "Hello."),
            (
                "themes/plain/templates/page.html",
                "{% extends \"base.html\" %}{% block main %}<article>{% block body %}{{ page.content }}{% endblock %}</article>{% endblock %}",
            ),
            (
                "templates/page.html",
                "{% extends \"@theme/page.html\" %}{% block body %}<p>Before</p>{{ super() }}{% endblock %}",
            ),
            (
                "templates/typeset/head.html",
                "{% include \"@typeset/typeset/head.html\" %}<meta name=\"mine\" content=\"1\">",
            ),
        ],
    );
    let html = only_page(dir.path());
    assert!(
        html.contains("<article><p>Before</p><p>Hello.</p>\n</article>")
            || html.contains("<article><p>Before</p><p>Hello.</p></article>"),
        "{html}"
    );
    assert!(
        html.contains("<meta name=\"mine\" content=\"1\">"),
        "{html}"
    );
    // The built-in part is still there.
    assert!(html.contains("<link rel=\"canonical\""), "{html}");
}

#[test]
fn template_names_starting_with_at_are_reserved() {
    let dir = site("", &[("templates/@theme/page.html", "x")]);
    let Err(err) = Site::load(dir.path(), &options()) else {
        panic!("loaded");
    };
    assert!(
        err.to_string()
            .contains("names starting with `@` are typeset's"),
        "{err}"
    );
}

#[test]
fn using_internal_values_is_a_warning() {
    let dir = site(
        "",
        &[
            ("content/index.typ", "Hello."),
            (
                "templates/page.html",
                "{% extends \"base.html\" %}{% block main %}{{ __typeset_preload | length }}<code>__init__</code>{% endblock %}",
            ),
        ],
    );
    let build = Site::load(dir.path(), &options()).unwrap().build();
    let warnings: Vec<&str> = build
        .warnings
        .iter()
        .map(|w| w.message.as_str())
        .filter(|m| m.contains("internal to typeset"))
        .collect();
    assert_eq!(
        warnings,
        [
            "templates/page.html: `__typeset_preload` is internal to typeset and may change in any release; use the documented values and functions (docs/reference/surface.md)"
        ]
    );
}

/// `sections`: the collections as a tree, by the weight of their list page,
/// then by title; a generated list page gives its `_collection.toml` title.
#[test]
fn sections_are_the_tree_of_collections() {
    let dir = site(
        "",
        &[
            ("content/index.typ", "Home"),
            (
                "content/api/_collection.toml",
                "title = \"Reference\"\nsort_by = \"title\"",
            ),
            (
                "content/api/b.typ",
                "#metadata((title: \"B\"))<frontmatter>",
            ),
            (
                "content/api/a.typ",
                "#metadata((title: \"A\"))<frontmatter>",
            ),
            ("content/api/deep/x/_collection.toml", "title = \"Deep\""),
            (
                "content/api/deep/x/c.typ",
                "#metadata((title: \"C\"))<frontmatter>",
            ),
            ("content/guide/_collection.toml", ""),
            (
                "content/guide/index.typ",
                "#metadata((title: \"Guide\", weight: -1))<frontmatter>",
            ),
            (
                "templates/page.html",
                "{% for s in sections recursive %}[{{ s.name }}|{{ s.title }}|{{ s.url }}|\
                 {{ s.pages | map(attribute=\"title\") | join(\",\") }}{{ loop(s.sections) }}]{% endfor %}",
            ),
        ],
    );
    let pages = render(dir.path()).unwrap();
    let home = &pages.iter().find(|(url, _)| url == "/").unwrap().1;
    assert_eq!(
        home,
        "[guide|Guide|/guide/|][api|Reference|/api/|A,B[api/deep/x|Deep|/api/deep/x/|C]]"
    );
}
