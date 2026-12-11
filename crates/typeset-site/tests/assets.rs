//! `assets/`: processed, fingerprinted, published and found by `asset()`.

use std::fs;
use std::path::Path;

use typeset_site::build::Build;
use typeset_site::output::OutputFile;
use typeset_site::{LoadOptions, Site, SiteOptions};

fn site(config: &str, files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("site.toml"),
        format!("schema_version = 1\ntitle = \"T\"\n{config}"),
    )
    .unwrap();
    for (path, text) in files {
        let path = dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    dir
}

fn build(root: &Path) -> Build {
    let options = SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        offline: true,
        now: Some(0),
        ..SiteOptions::default()
    };
    Site::load(root, &options).unwrap().build()
}

const BASE: &str = "{% extends \"base.html\" %}{% block head %}\
    <link rel=\"stylesheet\" href=\"{{ asset('css/style.css') }}\">{% endblock %}";

#[test]
fn templates_link_fingerprinted_assets() {
    let dir = site(
        "base_url = \"https://example.com/blog/\"\n",
        &[
            ("content/index.typ", "Hello"),
            (
                "templates/page.html",
                &format!("{BASE}{{% block main %}}{{{{ page.content }}}}{{% endblock %}}"),
            ),
            (
                "assets/css/style.css",
                "@import \"_base.css\";\nbody { background: url(../img/bg.svg) }",
            ),
            ("assets/css/_base.css", "p { margin: 0 }"),
            (
                "assets/img/bg.svg",
                "<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
            ),
        ],
    );
    let build = build(dir.path());
    assert!(build.succeeded(), "{:#?}", build.errors);
    let output = build.output.unwrap();
    let paths: Vec<&String> = output.files.keys().collect();
    let css = paths
        .iter()
        .find(|path| path.starts_with("assets/css/style."))
        .expect("the stylesheet is published");
    assert!(paths.iter().any(|path| path.starts_with("assets/img/bg.")));
    assert!(!paths.iter().any(|path| path.contains("_base")));
    let OutputFile::Page { html, .. } = &output.files["index.html"] else {
        panic!()
    };
    assert!(
        html.contains(&format!("<link rel=\"stylesheet\" href=\"/blog/{css}\">")),
        "{html}"
    );
    let OutputFile::Data(data) = &output.files[css.as_str()] else {
        panic!()
    };
    let text = std::str::from_utf8(data).unwrap();
    assert!(
        text.starts_with("p{margin:0}body{background:url(\"../img/bg."),
        "{text}"
    );
}

#[test]
fn problems_are_build_errors() {
    let dir = site(
        "base_url = \"https://example.com\"\n[build]\nnot_found = false\n",
        &[
            ("content/index.typ", "Hello"),
            (
                "templates/page.html",
                &format!("{BASE}{{% block main %}}{{% endblock %}}"),
            ),
            (
                "assets/css/style.css",
                "body {\n  background: url(missing.png);\n}",
            ),
        ],
    );
    let build = build(dir.path());
    let messages: Vec<String> = build.errors.iter().map(|e| e.message.clone()).collect();
    assert_eq!(build.errors.len(), 2, "{messages:#?}");
    let location = build.errors[0].location.as_ref().unwrap();
    assert_eq!(
        (
            location.file.as_str(),
            location.line,
            location.line_text.as_str()
        ),
        ("assets/css/style.css", 2, "  background: url(missing.png);")
    );
    assert!(messages[0].contains("no such file in the assets: `css/missing.png`"));
    // The stylesheet failed, so the template cannot find it either.
    assert!(
        messages[1].contains("asset(\"css/style.css\"): there is no `assets/css/style.css`"),
        "{}",
        messages[1]
    );
}

#[test]
fn typescript_is_compiled_and_linked() {
    let dir = site(
        "base_url = \"https://example.com/\"\n",
        &[
            ("content/index.typ", "Hello"),
            (
                "templates/page.html",
                "{% extends \"base.html\" %}{% block head %}\
                 <script type=\"module\" src=\"{{ asset('js/main.ts') }}\"></script>\
                 {% endblock %}{% block main %}{{ page.content }}{% endblock %}",
            ),
            (
                "assets/js/main.ts",
                "import { greet } from \"./_greet\";\ndocument.title = greet(\"typeset\");\n",
            ),
            (
                "assets/js/_greet.ts",
                "export const greet = (name: string): string => `Hello, ${name}`;\n",
            ),
        ],
    );
    // TypeScript may have to be downloaded on the first run.
    let options = SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        now: Some(0),
        ..SiteOptions::default()
    };
    let build = Site::load(dir.path(), &options).unwrap().build();
    assert!(build.succeeded(), "{:#?}", build.errors);
    let output = build.output.unwrap();
    let script = output
        .files
        .keys()
        .find(|path| path.starts_with("assets/js/main.") && path.ends_with(".js"))
        .expect("the script is published");
    assert!(!output.files.keys().any(|path| path.ends_with(".ts")));
    let OutputFile::Page { html, .. } = &output.files["index.html"] else {
        panic!()
    };
    assert!(
        html.contains(&format!(
            "<script type=\"module\" src=\"/{script}\"></script>"
        )),
        "{html}"
    );
    let OutputFile::Data(data) = &output.files[script.as_str()] else {
        panic!()
    };
    let code = std::str::from_utf8(data).unwrap();
    assert!(
        code.contains("Hello, ") && !code.contains("import"),
        "{code}"
    );

    // A type error fails the build, at its place.
    fs::write(
        dir.path().join("assets/js/main.ts"),
        "import { greet } from \"./_greet\";\ndocument.title = greet(42);\n",
    )
    .unwrap();
    let build = Site::load(dir.path(), &options).unwrap().build();
    assert!(!build.succeeded());
    let error = format!("{:?}", build.errors);
    assert!(
        error.contains("assets/js/main.ts") && error.contains("TS2345"),
        "{error}"
    );
}

#[test]
fn script_preloads_the_parts_it_imports() {
    let dir = site(
        "base_url = \"https://example.com/docs/\"\n",
        &[
            ("content/index.typ", "Hello"),
            (
                "templates/page.html",
                "{% extends \"base.html\" %}{% block head %}{{ script('js/main.ts') }}\
                 {% endblock %}{% block main %}{{ page.content }}{% endblock %}",
            ),
            (
                "assets/js/main.ts",
                "import { shared } from \"./_shared\";\ndocument.title = shared();\n",
            ),
            (
                "assets/js/other.ts",
                "import { shared } from \"./_shared\";\nconsole.log(shared());\n",
            ),
            (
                "assets/js/_shared.ts",
                "export const shared = (): string => \"shared\";\n",
            ),
        ],
    );
    let options = SiteOptions {
        now: Some(0),
        ..SiteOptions::default()
    };
    let build = Site::load(dir.path(), &options).unwrap().build();
    assert!(build.succeeded(), "{:#?}", build.errors);
    let output = build.output.unwrap();
    let find = |prefix: &str| {
        output
            .files
            .keys()
            .find(|path| path.starts_with(prefix) && path.ends_with(".js"))
            .unwrap_or_else(|| panic!("{prefix}: {:#?}", output.files.keys()))
            .clone()
    };
    let main = find("assets/js/main.");
    let part = find("assets/chunks/");
    let OutputFile::Page { html, .. } = &output.files["index.html"] else {
        panic!()
    };
    assert!(
        html.contains(&format!(
            "<link rel=\"modulepreload\" href=\"/docs/{part}\">\
             <script type=\"module\" src=\"/docs/{main}\"></script>"
        )),
        "{html}"
    );
}

#[test]
fn script_is_only_for_typescript() {
    let dir = site(
        "base_url = \"https://example.com/\"\n",
        &[
            ("content/index.typ", "Hello"),
            (
                "templates/page.html",
                "{{ script('js/plain.js') }}{{ page.content }}",
            ),
            ("assets/js/plain.js", "console.log(1)"),
        ],
    );
    let build = Site::load(dir.path(), &SiteOptions::default())
        .unwrap()
        .build();
    assert!(!build.succeeded());
    let errors = format!("{:?}", build.errors);
    assert!(errors.contains("only TypeScript files"), "{errors}");
}

#[test]
fn scripts_know_the_profile_and_base_url() {
    let dir = site(
        "base_url = \"https://example.com/docs/\"\n[scripts.env]\nGREETING = \"merhaba\"\n",
        &[
            ("content/index.typ", "Hello"),
            (
                "templates/page.html",
                "{{ script('js/main.tsx') }}{{ page.content }}",
            ),
            (
                "tsconfig.json",
                "{ \"compilerOptions\": { \"jsx\": \"react-jsx\", \"jsxImportSource\": \"x\", \
                 \"paths\": { \"x/jsx-runtime\": [\"./assets/js/_jsx.ts\"] } } }",
            ),
            (
                "assets/js/_jsx.ts",
                "export const jsx = (tag: string, props: { children?: unknown }): string => \
                 `${tag}:${props.children}`;\nexport namespace JSX { export type Element = string; \
                 export interface IntrinsicElements { [tag: string]: unknown } }\n",
            ),
            (
                "assets/js/main.tsx",
                "const base: string = import.meta.env.BASE_URL;\n\
                 document.title = <b>{import.meta.env.GREETING + import.meta.env.TYPESET_ENV + base}</b>;\n",
            ),
        ],
    );
    let options = SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        now: Some(0),
        ..SiteOptions::default()
    };
    let build = Site::load(dir.path(), &options).unwrap().build();
    assert!(build.succeeded(), "{:#?}", build.errors);
    let output = build.output.unwrap();
    let (_, OutputFile::Data(data)) = output
        .files
        .iter()
        .find(|(path, _)| path.starts_with("assets/js/main."))
        .unwrap()
    else {
        panic!()
    };
    let code = std::str::from_utf8(data).unwrap();
    assert!(
        code.contains("merhaba") && code.contains("production") && code.contains("/docs/"),
        "{code}"
    );
}

/// `[scripts] typecheck`: type errors stop the build, are warnings in
/// `typeset dev`, or are not looked for.
#[test]
fn type_errors_follow_typecheck() {
    let build = |typecheck: &str, dev: bool| {
        let dir = site(
            &format!(
                "base_url = \"https://example.com/\"\n[scripts]\ntypecheck = \"{typecheck}\"\n"
            ),
            &[
                ("content/index.typ", "Hello"),
                (
                    "templates/page.html",
                    "{{ script('js/main.ts') }}{{ page.content }}",
                ),
                (
                    "assets/js/main.ts",
                    "const n: number = \"x\";\nconsole.log(n);\n",
                ),
            ],
        );
        let options = SiteOptions {
            config: LoadOptions {
                default_profile: "production".into(),
                ..LoadOptions::default()
            },
            now: Some(0),
            dev,
            ..SiteOptions::default()
        };
        let build = Site::load(dir.path(), &options).unwrap().build();
        let found = |list: &Vec<_>| {
            list.iter()
                .filter(|d: &&typeset_typst::Diagnostic| d.message.contains("TS2322"))
                .count()
        };
        (found(&build.errors), found(&build.warnings))
    };
    assert_eq!(build("auto", false), (1, 0));
    assert_eq!(build("auto", true), (0, 1));
    assert_eq!(build("always", true), (1, 0));
    assert_eq!(build("off", false), (0, 0));
}

/// A page's own scripts (`script()`, `scripts` in the frontmatter) and its
/// data for them (`data()`), read with `import { data } from "typeset"`.
#[test]
fn pages_add_their_own_scripts_and_data() {
    let dir = site(
        "base_url = \"https://example.com/docs/\"\n",
        &[
            (
                "content/index.typ",
                "#import \"@typeset/web:0.1.0\": script, data\n\
                 #metadata((title: \"Home\", scripts: \"js/extra.ts\"))<frontmatter>\n\
                 Hello\n\n\
                 #script(\"js/chart.ts\")\n\
                 #script(\"js/chart.ts\")\n\
                 #data(\"chart\", (points: (1, 2.5), label: [*Sales* </script>], when: datetime(year: 2026, month: 12, day: 1)))\n",
            ),
            ("content/other.typ", "No scripts here"),
            ("templates/page.html", "<main>{{ page.content }}</main>"),
            (
                "assets/js/chart.ts",
                "import { data } from \"typeset\";\nimport { shared } from \"./_shared.ts\";\n\
                 const chart = data<{ points: number[]; label: string }>(\"chart\");\n\
                 console.log(chart.points.length, chart.label, shared);\n",
            ),
            (
                "assets/js/extra.ts",
                "import { shared } from \"./_shared.ts\";\nconsole.log(\"extra\", shared);\n",
            ),
            (
                "assets/js/_shared.ts",
                "export const shared: string = \"shared\";\n",
            ),
        ],
    );
    let build = build_online(dir.path());
    assert!(build.succeeded(), "{:#?}", build.errors);
    let output = build.output.unwrap();
    let html = |url: &str| {
        let Some(OutputFile::Page { html, .. }) = output.files.get(url) else {
            panic!("no {url}")
        };
        html.to_string()
    };
    let page = html("index.html");
    // Once, where it was called; the frontmatter's at the end.
    assert_eq!(page.matches("/docs/assets/js/chart.").count(), 1, "{page}");
    let chart = page.find("src=\"/docs/assets/js/chart.").unwrap();
    let extra = page.find("src=\"/docs/assets/js/extra.").unwrap();
    assert!(chart < extra, "{page}");
    assert!(
        page.contains("<link rel=\"modulepreload\" href=\"/docs/assets/chunks/"),
        "{page}"
    );
    assert!(
        page.contains(
            "<script type=\"application/json\" id=\"typeset-data-chart\">\
             {\"points\":[1,2.5],\"label\":\"Sales \\u003c/script\\u003e\",\"when\":\"2026-12-01\"}</script>"
        ),
        "{page}"
    );
    assert!(!html("other/index.html").contains("<script"));
    let (_, OutputFile::Data(code)) = output
        .files
        .iter()
        .find(|(path, _)| path.starts_with("assets/js/chart."))
        .unwrap()
    else {
        panic!()
    };
    assert!(
        std::str::from_utf8(code).unwrap().contains("typeset-data-"),
        "the `typeset` module is bundled"
    );

    // A script that is not there.
    fs::write(
        dir.path().join("content/other.typ"),
        "#import \"@typeset/web:0.1.0\": script\n#script(\"js/nothing.ts\")",
    )
    .unwrap();
    let build = build_online(dir.path());
    let messages: Vec<&str> = build.errors.iter().map(|e| e.message.as_str()).collect();
    assert!(
        messages.contains(
            &"content/other.typ: script `js/nothing.ts`: there is no `assets/js/nothing.ts`, \
              or it could not be compiled"
        ),
        "{messages:#?}"
    );
}

/// Builds with downloads allowed (TypeScript).
fn build_online(root: &Path) -> Build {
    let options = SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        now: Some(0),
        ..SiteOptions::default()
    };
    Site::load(root, &options).unwrap().build()
}

/// `[scripts] integrity`: the template's `script()` and a page's scripts
/// carry the SRI value of the script and of each part they preload.
#[test]
fn scripts_carry_their_integrity() {
    let dir = site(
        "base_url = \"https://example.com/\"\n[scripts]\nintegrity = true\n",
        &[
            (
                "content/index.typ",
                "#import \"@typeset/web:0.1.0\": script\nHello\n#script(\"js/b.ts\")",
            ),
            (
                "templates/page.html",
                "{{ script('js/a.ts') }}{{ page.content }}",
            ),
            (
                "assets/js/a.ts",
                "import { s } from \"./_s.ts\";\nconsole.log(\"a\", s);\n",
            ),
            (
                "assets/js/b.ts",
                "import { s } from \"./_s.ts\";\nconsole.log(\"b\", s);\n",
            ),
            ("assets/js/_s.ts", "export const s: string = \"shared\";\n"),
        ],
    );
    let build = build_online(dir.path());
    assert!(build.succeeded(), "{:#?}", build.errors);
    let output = build.output.unwrap();
    let OutputFile::Page { html, .. } = &output.files["index.html"] else {
        panic!()
    };
    // Two scripts and the shared part, preloaded once for both.
    assert_eq!(html.matches(" integrity=\"sha384-").count(), 3, "{html}");
    assert_eq!(html.matches("rel=\"modulepreload\"").count(), 1, "{html}");
    assert!(
        html.contains("<script type=\"module\" src=\"/assets/js/a.")
            && html.contains("<script type=\"module\" src=\"/assets/js/b."),
        "{html}"
    );
}
