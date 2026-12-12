//! End-to-end tests of the compile pipeline through the public API.

use std::fs;
use std::path::Path;

use typeset_html::Node;
use typeset_typst::{Compiled, Environment, EnvironmentOptions, PackageOptions, Severity};

/// Compiles `source` as `main.typ` in a fresh project.
fn compile(source: &str) -> Compiled {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("main.typ"), source).unwrap();
    let mut options = EnvironmentOptions::new(dir.path());
    options.packages = PackageOptions {
        dirs: vec![],
        cache: None,
        online: false,
    };
    options.now = Some(0);
    Environment::new(&options)
        .unwrap()
        .compile_page(Path::new("main.typ"))
}

/// Compiles and serializes the body, asserting there are no errors.
fn html(source: &str) -> String {
    let compiled = compile(source);
    match compiled.output {
        Ok(page) => typeset_html::serialize(&page.body),
        Err(errors) => panic!("compilation failed: {errors:#?}"),
    }
}

#[test]
fn plain_paragraph() {
    assert_eq!(html("Hello world"), "<p>Hello world</p>");
}

#[test]
fn paragraphs_are_separated_by_blank_lines() {
    assert_eq!(html("One\n\nTwo"), "<p>One</p>\n<p>Two</p>");
}

#[test]
fn inline_semantics_do_not_split_paragraphs() {
    assert_eq!(
        html("a *b* c _d_ e"),
        "<p>a <strong>b</strong> c <em>d</em> e</p>"
    );
}

#[test]
fn nested_inline_semantics() {
    assert_eq!(
        html("*bold _both_*"),
        "<p><strong>bold <em>both</em></strong></p>"
    );
}

#[test]
fn user_show_rules_are_applied() {
    assert_eq!(
        html("#show strong: it => [!#it.body!]\na *b* c"),
        "<p>a !b! c</p>"
    );
}

#[test]
fn introspection_converges() {
    let source =
        "#set heading(numbering: \"1.\")\n= A\n= B\n#context counter(heading).final().first()";
    let compiled = compile(source);
    let html = typeset_html::serialize(&compiled.output.unwrap().body);
    assert!(html.ends_with("<p>2</p>"), "{html}");
}

#[test]
fn errors_have_source_locations() {
    let compiled = compile("ok\n#let x = ");
    let errors = compiled.output.unwrap_err();
    let location = errors[0].location.as_ref().unwrap();
    assert_eq!(errors[0].severity, Severity::Error);
    assert_eq!((location.file.as_str(), location.line), ("main.typ", 2));
}

#[test]
fn unsupported_elements_become_svg_with_a_warning() {
    let compiled = compile("#figure.caption[x]");
    let page = compiled.output.unwrap();
    assert!(matches!(&page.body[0], Node::Element(div) if div.get_attr("class") == Some("frame")));
    assert!(
        compiled
            .warnings
            .iter()
            .any(|w| w.message.contains("caption")),
        "{:#?}",
        compiled.warnings
    );
}

#[test]
fn drawings_become_svg_without_a_warning() {
    let compiled = compile("#rect()");
    assert!(compiled.output.is_ok());
    assert!(compiled.warnings.is_empty(), "{:#?}", compiled.warnings);
}

#[test]
fn page_outside_root_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let env = Environment::new(&EnvironmentOptions::new(dir.path())).unwrap();
    assert!(env.compile_page(Path::new("/etc/hostname")).output.is_err());
}

#[test]
fn images_are_returned_as_assets_once() {
    let dir = tempfile::tempdir().unwrap();
    let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"4\" height=\"2\"/>";
    fs::create_dir(dir.path().join("img")).unwrap();
    fs::write(dir.path().join("img/a.svg"), svg).unwrap();
    fs::write(
        dir.path().join("main.typ"),
        "#image(\"img/a.svg\", alt: \"a\")\n#image(\"/img/a.svg\", alt: \"b\")",
    )
    .unwrap();
    let mut options = EnvironmentOptions::new(dir.path());
    options.packages = PackageOptions {
        dirs: vec![],
        cache: None,
        online: false,
    };
    let page = Environment::new(&options)
        .unwrap()
        .compile_page(Path::new("main.typ"))
        .output
        .unwrap();
    assert_eq!(page.assets.len(), 1);
    assert_eq!(page.assets[0].src, "/img/a.svg");
    assert_eq!(&*page.assets[0].data, svg.as_bytes());
}

#[test]
fn a_crash_leaves_the_environment_usable() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("main.typ"), "= Hi").unwrap();
    let env = Environment::new(&EnvironmentOptions::new(dir.path())).unwrap();
    let crashed = typeset_typst::catch_panic("while testing", || {
        assert!(env.compile_page(Path::new("main.typ")).output.is_ok());
        panic!("after compiling")
    });
    assert!(crashed.unwrap_err().message.contains("after compiling"));
    assert!(env.compile_page(Path::new("main.typ")).output.is_ok());
}

#[test]
fn pdf_and_pixel_images_become_web_images() {
    let page = compile(
        "#image(bytes((0, 128, 128)), format: (encoding: \"rgb8\", width: 1, height: 1), alt: \"a\")",
    )
    .output
    .unwrap();
    assert!(
        page.assets[0].src.ends_with(".png"),
        "{}",
        page.assets[0].src
    );
    assert!(page.assets[0].data.starts_with(b"\x89PNG"));

    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/elements");
    let pdf = fs::read(dir.join("assets/shape.pdf")).unwrap();
    let page = compile(&format!(
        "#image(bytes(({})), alt: \"a\")",
        pdf.iter().map(u8::to_string).collect::<Vec<_>>().join(", ")
    ))
    .output
    .unwrap();
    assert!(
        page.assets[0].src.ends_with(".svg"),
        "{}",
        page.assets[0].src
    );
    let svg = std::str::from_utf8(&page.assets[0].data).unwrap();
    assert!(svg.starts_with("<svg") && svg.contains("<path"), "{svg}");
}

#[test]
fn class_name_must_not_be_empty() {
    let compiled = compile("#import \"@typeset/web:0.1.0\": class\n#class(\" \")[x]");
    let errors = compiled.output.unwrap_err();
    assert!(
        errors[0]
            .message
            .contains("the class name must be a non-empty string"),
        "{errors:#?}"
    );
}

#[test]
fn marks_have_no_effect_on_svg_output() {
    // A class inside a forced SVG only affects HTML; the SVG still renders.
    let out = html("#import \"@typeset/web:0.1.0\": class, as-svg\n#as-svg[#class(\"x\")[Hi]]");
    assert!(out.starts_with("<div class=\"frame\"><svg"), "{out}");
}

#[test]
fn only_pages_using_site_data_need_a_second_pass() {
    let marks =
        compile("#import \"@typeset/web:0.1.0\": class, site, page-link\n#class(\"x\")[Hi]");
    assert!(marks.output.is_ok() && !marks.read_index);
    let data = compile("#import \"@typeset/web:0.1.0\": pages\n#pages().len()");
    assert!(data.read_index);
    assert_eq!(
        data.output
            .map(|page| typeset_html::serialize(&page.body))
            .unwrap(),
        "<p>0</p>"
    );
}

#[test]
fn svg_definitions_are_not_repeated_on_a_page() {
    let out = html("$x$ and $x + x$\n\n#rect[$x$]");
    let ids: Vec<&str> = out
        .split("id=\"")
        .skip(1)
        .map(|rest| &rest[..rest.find('"').unwrap()])
        .collect();
    let unique: std::collections::HashSet<&&str> = ids.iter().collect();
    assert_eq!(ids.len(), unique.len(), "repeated ids in {out}");
    // Every reference still has its definition somewhere on the page.
    for reference in out.split("xlink:href=\"#").skip(1) {
        let id = &reference[..reference.find('"').unwrap()];
        assert!(unique.contains(&id), "missing definition {id}");
    }
}

#[test]
fn dependencies_are_recorded() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("main.typ"),
        "#import \"lib.typ\": x\n#x #image(\"dot.svg\", alt: \"Dot\")",
    )
    .unwrap();
    fs::write(dir.path().join("lib.typ"), "#let x = [Hi]").unwrap();
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"></svg>"#;
    fs::write(dir.path().join("dot.svg"), svg).unwrap();
    fs::write(dir.path().join("unused.typ"), "").unwrap();
    let mut options = EnvironmentOptions::new(dir.path());
    options.packages = PackageOptions {
        dirs: vec![],
        cache: None,
        online: false,
    };
    let env = Environment::new(&options).unwrap();
    let compiled = env.compile_page(Path::new("main.typ"));
    assert!(compiled.output.is_ok());
    let root = fs::canonicalize(dir.path()).unwrap();
    let paths: Vec<_> = compiled
        .dependencies
        .iter()
        .map(|dep| dep.path.strip_prefix(&root).unwrap().to_owned())
        .collect();
    assert_eq!(
        paths,
        [
            Path::new("dot.svg"),
            Path::new("lib.typ"),
            Path::new("main.typ")
        ]
    );
    assert_eq!(
        compiled.dependencies[0].hash,
        typeset_typst::content_hash(svg.as_bytes())
    );
    assert!(!compiled.used_today && !compiled.read_site && !compiled.read_index);
    assert!(!env.fingerprint().is_empty());

    fs::write(
        dir.path().join("main.typ"),
        "#import \"@typeset/web:0.1.0\": site\n#datetime.today().year()",
    )
    .unwrap();
    let env = Environment::new(&options).unwrap();
    let compiled = env.compile_page(Path::new("main.typ"));
    assert!(compiled.used_today && compiled.read_site);
    // The built-in package is part of typeset, not a dependency.
    assert_eq!(compiled.dependencies.len(), 1);
}

/// The message of the only error compiling `source`.
fn error(source: &str) -> String {
    let errors = compile(source).output.unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:#?}");
    errors[0].message.clone()
}

#[test]
fn html_elements_must_be_well_formed() {
    assert!(error(r#"#html.elem("body")[x]"#).contains("page templates"));
    assert!(error(r#"#html.elem("br")[x]"#).contains("cannot have a body"));
    assert!(
        error(r#"#html.elem("script")[#"x </script> y"]"#).contains("cannot contain `</script`")
    );
    assert!(error(r#"#html.elem("style")[*bold*]"#).contains("must be text"));
}

#[test]
fn html_elements_are_written_as_given() {
    assert_eq!(
        html(r#"#html.elem("div", attrs: (id: "x"))[Text]"#),
        r#"<div id="x">Text</div>"#
    );
    assert_eq!(html("a #html.span[b] c"), "<p>a <span>b</span> c</p>");
}

#[test]
fn content_that_contains_itself_is_an_error() {
    // An outline in a heading would list itself, over and over.
    let errors = compile("= A #outline()\n\n= B #outline()")
        .output
        .unwrap_err();
    assert!(
        errors
            .iter()
            .all(|e| e.message == "an outline cannot contain an outline"),
        "{errors:#?}"
    );
    // The same through a query: Typst's own limit ends it.
    let source = "= A #context query(heading).map(h => h.body).join()";
    assert_eq!(error(source), "maximum show rule depth exceeded");
}

#[test]
fn page_scripts_and_data_are_checked() {
    let import = "#import \"@typeset/web:0.1.0\": script, data\n";
    assert!(
        error(&format!("{import}#script(\"js/chart.js\")"))
            .contains("expected the path of a TypeScript file")
    );
    assert!(error(&format!("{import}#data(\"a b\", 1)")).contains("the name must be letters"));
    assert_eq!(
        error(&format!("{import}#data(\"x\", 1)\n#data(\"x\", 2)")),
        "data(\"x\") is on this page twice; give each a name of its own"
    );
    assert!(
        error(&format!("{import}#data(\"x\", (sizes: (1pt,)))"))
            .starts_with("data(\"x\"): the value.sizes.0 is length, which has no JSON form")
    );
}

/// The mistakes in an `island()` call are shown at the call.
#[test]
fn island_errors_name_the_call() {
    for (call, message) in [
        ("island()", "missing the path of the script"),
        ("island(1)", "the first argument is the path of a script"),
        ("island(\"a.js\")", "`a.js` is not a script of an island"),
        ("island(\"a.ts\", propz: 1)", "unexpected argument `propz`"),
        (
            "island(\"a.ts\")[a][b]",
            "expected the script and at most one body",
        ),
        (
            "island(\"a.ts\", load: \"later\")",
            "unknown `load` \"later\"",
        ),
        ("island(\"a.ts\", load: 3)", "`load` must be a string"),
        ("island(\"a.ts\", margin: \"2em\")", "`margin` \"2em\""),
        ("island(\"a.ts\", timeout: -1)", "`timeout` must be"),
        ("island(\"a.ts\", props: 3)", "`props` must be a dictionary"),
        (
            "island(\"a.ts\", props: (a: (1, x => x)))",
            "`props.a.1` is function, which has no JSON form",
        ),
        ("island(\"a.ts\", tag: \"a b\")", "`tag`"),
    ] {
        let errors = compile(&format!(
            "#import \"@typeset/web:0.1.0\": island\n\nText #{call}\n"
        ))
        .output
        .unwrap_err();
        assert_eq!(errors.len(), 1, "{call}: {errors:#?}");
        assert!(errors[0].message.contains(message), "{call}: {errors:#?}");
        let at = errors[0].location.as_ref().unwrap();
        assert_eq!((at.file.as_str(), at.line), ("main.typ", 3), "{call}");
    }
}
