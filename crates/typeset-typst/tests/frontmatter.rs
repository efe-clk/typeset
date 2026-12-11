//! Reading and validating `#metadata((..))<frontmatter>`.

use std::fs;
use std::path::Path;

use serde_json::{Map, Value, json};
use typeset_typst::{Diagnostic, Environment, EnvironmentOptions, PackageOptions, Page};

/// Compiles `source` as `main.typ`, next to a `header.typ` with a frontmatter.
fn compile(source: &str) -> Result<Page, Vec<Diagnostic>> {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("main.typ"), source).unwrap();
    fs::write(
        dir.path().join("header.typ"),
        "#metadata((title: \"Included\"))<frontmatter>",
    )
    .unwrap();
    let mut options = EnvironmentOptions::new(dir.path());
    options.packages = PackageOptions {
        dirs: vec![],
        cache: None,
        online: false,
    };
    options.now = Some(0);
    let compiled = Environment::new(&options)
        .unwrap()
        .compile_page(Path::new("main.typ"));
    compiled.output
}

/// The frontmatter of `source`, or the errors.
fn frontmatter(source: &str) -> Result<Map<String, Value>, Vec<Diagnostic>> {
    compile(source).map(|page| page.frontmatter)
}

/// The single error message of a failed compilation.
fn error(source: &str) -> String {
    let errors = frontmatter(source).expect_err("compilation should fail");
    assert_eq!(errors.len(), 1, "{errors:#?}");
    errors[0].message.clone()
}

#[test]
fn page_without_frontmatter() {
    assert_eq!(frontmatter("Hello").unwrap(), Map::new());
}

#[test]
fn known_and_free_fields() {
    let map = frontmatter(
        r#"#metadata((
  title: [The *first* post],
  date: datetime(year: 2026, month: 12, day: 1),
  updated: datetime(year: 2026, month: 12, day: 2, hour: 9, minute: 30, second: 0),
  summary: "Short",
  draft: false,
  weight: 3,
  tags: ("news", "typst"),
  categories: "notes",
  summary2: none,
  rating: 4.5,
  extra: (colors: ("red", 1), when: datetime(hour: 8, minute: 0, second: 5)),
  slug: none,
))<frontmatter>
Body"#,
    )
    .unwrap();
    assert_eq!(
        Value::Object(map.clone()),
        json!({
            "title": "The first post",
            "date": "2026-12-01",
            "updated": "2026-12-02T09:30:00",
            "summary": "Short",
            "draft": false,
            "weight": 3,
            "tags": ["news", "typst"],
            "categories": ["notes"],
            "summary2": null,
            "rating": 4.5,
            "extra": {"colors": ["red", 1], "when": "08:00:05"},
        })
    );
    // Written order is kept.
    let keys: Vec<&str> = map.keys().map(String::as_str).collect();
    assert_eq!(keys[..3], ["title", "date", "updated"]);
}

#[test]
fn frontmatter_does_not_render() {
    let page = compile("#metadata((title: \"x\"))<frontmatter>\nBody").unwrap();
    assert_eq!(typeset_html::serialize(&page.body), "<p>Body</p>");
}

#[test]
fn frontmatter_from_an_included_file() {
    let map = frontmatter("#include \"header.typ\"\nBody").unwrap();
    assert_eq!(map["title"], "Included");
}

#[test]
fn wrong_type_of_a_known_field() {
    assert_eq!(
        error("#metadata((draft: \"yes\"))<frontmatter>"),
        "frontmatter field `draft` must be `true` or `false`, not str"
    );
    assert!(
        error("#metadata((date: \"2026-12-01\"))<frontmatter>")
            .starts_with("frontmatter field `date` must be a datetime")
    );
    assert!(
        error("#metadata((date: datetime(hour: 1, minute: 0, second: 0)))<frontmatter>")
            .contains("has a time but no date")
    );
    assert_eq!(
        error("#metadata((tags: (\"a\", 1)))<frontmatter>"),
        "frontmatter field `tags.1` must be a string, not int"
    );
}

#[test]
fn unsupported_value_in_a_free_field() {
    assert!(
        error("#metadata((extra: (size: 2pt)))<frontmatter>")
            .starts_with("frontmatter field `extra.size` is length, which has no JSON form")
    );
}

#[test]
fn frontmatter_must_be_a_dictionary() {
    assert!(
        error("#metadata(\"x\")<frontmatter>").starts_with("the frontmatter must be a dictionary")
    );
    assert_eq!(
        error("= Heading <frontmatter>"),
        "the frontmatter must be a metadata element"
    );
}

#[test]
fn only_one_frontmatter() {
    let errors = frontmatter(
        "#metadata((title: \"a\"))<frontmatter>\n#metadata((title: \"b\"))<frontmatter>",
    )
    .unwrap_err();
    assert_eq!(errors[0].message, "a page can only have one frontmatter");
    assert_eq!(errors[0].location.as_ref().unwrap().line, 2);
}

#[test]
fn errors_point_at_the_frontmatter() {
    let errors = frontmatter("Text\n\n#metadata((weight: 1.5))<frontmatter>").unwrap_err();
    assert_eq!(errors[0].location.as_ref().unwrap().line, 3);
}
