//! PDF versions of pages.

use std::fs;
use std::path::Path;

use typeset_typst::{
    Environment, EnvironmentOptions, PackageOptions, PdfRequest, Rendered, SiteData,
};

fn env(dir: &Path) -> Environment {
    let mut options = EnvironmentOptions::new(dir);
    options.packages = PackageOptions {
        dirs: vec![],
        cache: None,
        online: false,
    };
    options.now = Some(0);
    Environment::new(&options).unwrap()
}

fn data() -> SiteData {
    SiteData {
        site: r#"{"title": "Örnek Site", "base_url": "https://example.com/"}"#.into(),
        page: r#"{"title": "İlk yazı", "date": "2026-11-10", "summary": "Kısa bir özet.",
                  "lang": "tr", "authors": ["Ada"], "terms": {"tags": ["typst"]}}"#
            .into(),
        lang: Some("tr".into()),
        ..SiteData::default()
    }
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn render(env: &Environment, template: Option<&str>, links: &[(String, String)]) -> Rendered {
    let data = data();
    env.render_pdf(&PdfRequest {
        page: Path::new("content/news/first.typ"),
        template: template.map(Path::new),
        data: &data,
        links,
        base_url: "https://example.com/",
        ident: "/news/first/",
    })
}

fn pdf(rendered: Rendered) -> Vec<u8> {
    rendered
        .output
        .unwrap_or_else(|errors| panic!("{errors:#?}"))
}

/// How many pages a PDF has.
fn pages(pdf: &[u8]) -> usize {
    let text = String::from_utf8_lossy(pdf);
    let at = text.find("/Type/Pages").expect("a page tree");
    let count = &text[at..];
    let count = &count[count.find("/Count ").unwrap() + 7..];
    count[..count.find(|c: char| !c.is_ascii_digit()).unwrap()]
        .parse()
        .unwrap()
}

const PAGE: &str = "#metadata((title: \"İlk yazı\"))<frontmatter>\n\
    #import \"@typeset/web:0.1.0\": page-link\n\
    = Giriş\n\
    Bir #page-link(\"second.typ\")[bağlantı], bir #link(\"/hakkinda/\")[kök bağlantı], \
    bir #page-link(\"gone.typ\")[yok] ve #image(\"dot.svg\", width: 1cm).\n";

const DOT: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\">\
    <circle cx=\"5\" cy=\"5\" r=\"5\"/></svg>";

#[test]
fn the_built_in_template_makes_a_pdf_of_the_page() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "content/news/first.typ", PAGE);
    write(dir.path(), "content/news/dot.svg", DOT);
    let links = [(
        "typeset-page:second.typ".to_owned(),
        "https://example.com/news/second/".to_owned(),
    )];
    let env = env(dir.path());
    let rendered = render(&env, None, &links);
    assert!(rendered.warnings.is_empty(), "{:#?}", rendered.warnings);
    // The page and its image; not the built-in template or the main file.
    let files: Vec<_> = rendered
        .dependencies
        .iter()
        .map(|dep| dep.path.file_name().unwrap().to_str().unwrap().to_owned())
        .collect();
    assert_eq!(files, ["dot.svg", "first.typ"]);
    assert!(!rendered.used_today);
    let pdf = pdf(rendered);
    if let Ok(out) = std::env::var("PDF_PREVIEW") {
        fs::write(out, &pdf).unwrap();
    }
    assert!(pdf.starts_with(b"%PDF-"));
    assert_eq!(pages(&pdf), 1);
    let text = String::from_utf8_lossy(&pdf);
    assert!(
        text.contains("https://example.com/news/second/"),
        "page-link"
    );
    assert!(
        text.contains("https://example.com/hakkinda/"),
        "root-relative link"
    );
    assert!(!text.contains("typeset-page:"), "unresolved page-link");
    if let Ok(out) = std::env::var("PDF_PREVIEW") {
        fs::write(out, &pdf).unwrap();
    }

    // The same page makes the same file.
    assert_eq!(pdf, self::pdf(render(&env, None, &links)));
}

#[test]
fn a_site_template_defines_template() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "content/news/first.typ", PAGE);
    write(dir.path(), "content/news/dot.svg", DOT);
    write(
        dir.path(),
        "templates/pdf.typ",
        "#import \"@typeset/web:0.1.0\" as typeset\n\
         #let template(body) = { set page(width: 10cm, height: 5cm); typeset.page().title; pagebreak(); body }",
    );
    let rendered = render(&env(dir.path()), Some("templates/pdf.typ"), &[]);
    let files: Vec<_> = rendered
        .dependencies
        .iter()
        .map(|dep| dep.path.file_name().unwrap().to_str().unwrap().to_owned())
        .collect();
    assert_eq!(files, ["dot.svg", "first.typ", "pdf.typ"]);
    assert_eq!(pages(&pdf(rendered)), 2);
}

#[test]
fn errors_point_at_the_page() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "content/news/first.typ", "#let x = (");
    let errors = render(&env(dir.path()), None, &[]).output.unwrap_err();
    let location = errors[0].location.as_ref().expect("a location");
    assert_eq!(location.file, "content/news/first.typ");
}

#[test]
fn a_template_without_template_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "content/news/first.typ", "Hi");
    write(dir.path(), "templates/pdf.typ", "#let layout(body) = body");
    let errors = render(&env(dir.path()), Some("templates/pdf.typ"), &[])
        .output
        .unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:#?}");
    assert_eq!(
        errors[0].message,
        "`templates/pdf.typ` must define `template(body)`, the function that lays out a page"
    );
    assert_eq!(errors[0].location, None);
}
