//! `island()` in pages and templates: the HTML, the files and the errors.

use std::fs;
use std::path::Path;

use typeset_site::build::Build;
use typeset_site::output::OutputFile;
use typeset_site::{LoadOptions, Site, SiteOptions};

const SCRIPT: &str = "import { shared } from \"../_shared\";\n\
    import type { Island } from \"typeset\";\n\
    const init: Island<{ start: number }> = (el, props, ctx) => {\n\
      el.textContent = shared(props.start) + ctx.lang;\n};\nexport default init;\n";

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
            "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/docs/\"\n\
             default_lang = \"en\"\n{config}"
        ),
    );
    write("assets/islands/counter.ts", SCRIPT);
    let optional = SCRIPT
        .replace("start: number", "start?: number")
        .replace("props.start", "props.start ?? 0");
    write("assets/islands/other.ts", &optional);
    write(
        "assets/_shared.ts",
        "export const shared = (n: number): string => `shared ${n}`;\n",
    );
    write("content/index.typ", "Hello");
    for (path, text) in files {
        write(path, text);
    }
    dir
}

fn build(root: &Path) -> Build {
    load(root).build()
}

fn load(root: &Path) -> Site {
    // TypeScript may have to be downloaded on the first run.
    let options = SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        now: Some(1_798_761_600),
        cache: true,
        ..SiteOptions::default()
    };
    Site::load(root, &options).unwrap()
}

/// The page's `<body>`, with the hashes of file names taken out.
fn body(build: &Build, path: &str) -> String {
    let OutputFile::Page { html, .. } = &build.output.as_ref().unwrap().files[path] else {
        panic!()
    };
    let start = html.find("<main").unwrap_or(0);
    let mut out = html[start..].to_string();
    for file in build.output.as_ref().unwrap().files.keys() {
        if let Some(stem) = file.strip_suffix(".js") {
            let name = stem.rsplit_once('.').map_or(stem, |(name, _)| name);
            out = out.replace(file, &format!("{name}.js"));
        }
    }
    out
}

#[test]
fn islands_load_their_script_when_they_say() {
    let dir = site(
        "[build]\nminify = false\n",
        &[(
            "content/index.typ",
            "#import \"@typeset/web:0.1.0\": island\n\
             #metadata((islands_load: \"idle\"))<frontmatter>\n\
             #island(\"islands/counter.ts\", props: (start: 3), load: \"load\", id: \"c\")[Three]\n\
             #island(\"islands/other.ts\", props: (start: 3), load: \"visible\", margin: \"200px\")\n\
             #island(\"islands/other.ts\", timeout: 500, class: \"x\")\n",
        )],
    );
    let build = build(dir.path());
    assert!(build.succeeded(), "{:#?}", build.errors);
    let body = body(&build, "index.html");
    // What two islands share (the props, the runtime) is there once; only
    // `"load"` fetches its script ahead.
    let props = "<script type=\"application/json\" id=\"typeset-props-";
    assert_eq!(body.matches(props).count(), 1, "{body}");
    let id = &body[body.find(props).unwrap() + props.len()..][..10];
    for part in [
        format!("{props}{id}\">{{\"start\":3}}</script>"),
        "<link rel=\"modulepreload\" href=\"/docs/assets/chunks/".into(),
        "<link rel=\"modulepreload\" href=\"/docs/assets/islands/counter.js\">".into(),
        format!(
            "<div id=\"c\" data-island=\"/docs/assets/islands/counter.js\" data-load=\"load\" \
             data-props=\"{id}\">\n<p>Three</p>\n</div>\
             <script type=\"module\" src=\"/docs/assets/typeset/islands.js\"></script>"
        ),
        format!(
            "<div data-island=\"/docs/assets/islands/other.js\" data-load=\"visible\" \
             data-margin=\"200px\" data-props=\"{id}\"></div>"
        ),
        "<div class=\"x\" data-island=\"/docs/assets/islands/other.js\" data-load=\"idle\" \
         data-timeout=\"500\"></div>"
            .into(),
    ] {
        assert!(body.contains(&part), "{part}\n\nin\n\n{body}");
    }
    assert_eq!(body.matches("typeset/islands.js").count(), 1, "{body}");
    assert_eq!(body.matches("modulepreload").count(), 2, "{body}");
}

#[test]
fn only_pages_with_islands_get_the_runtime() {
    let dir = site("", &[]);
    let build = build(dir.path());
    assert!(build.succeeded(), "{:#?}", build.errors);
    let output = build.output.as_ref().unwrap();
    assert!(
        !output
            .files
            .keys()
            .any(|path| path.contains("typeset/islands")),
        "{:?}",
        output.files.keys()
    );
    assert!(!body(&build, "index.html").contains("island"));
}

#[test]
fn templates_make_the_same_islands() {
    let dir = site(
        "[build]\nminify = false\n[scripts]\nintegrity = true\n",
        &[
            (
                "templates/page.html",
                "{% extends \"base.html\" %}{% block main %}<main>\
                 {% set body %}<b>Three</b>{% endset %}\
                 {{ island(\"islands/counter.ts\", props={\"start\": 3}, load=\"load\", \
                 class=\"a\", body=body) }}\
                 {{ island(\"islands/other.ts\", tag=\"span\", load=\"manual\", body=\"<i>\") }}\
                 {{ page.content }}</main>{% endblock %}",
            ),
            (
                "content/index.typ",
                "#import \"@typeset/web:0.1.0\": island\n\
                 #island(\"islands/counter.ts\", props: (start: 3), class: \"a\")[Typst]\n",
            ),
        ],
    );
    let build = build(dir.path());
    assert!(build.succeeded(), "{:#?}", build.errors);
    let body = body(&build, "index.html");
    let element = "<div class=\"a\" data-island=\"/docs/assets/islands/counter.js\" \
                   data-load=\"load\" data-props=\"";
    assert_eq!(body.matches(element).count(), 2, "{body}");
    assert!(body.contains("\"><b>Three</b></div>"), "{body}");
    assert!(
        body.contains(
            "<span data-island=\"/docs/assets/islands/other.js\" data-load=\"manual\">&lt;i&gt;</span>"
        ),
        "{body}"
    );
    for once in [
        "{\"start\":3}",
        "src=\"/docs/assets/typeset/islands.js\" integrity=\"sha384-",
        "href=\"/docs/assets/islands/counter.js\" integrity=\"sha384-",
    ] {
        assert_eq!(body.matches(once).count(), 1, "{once}\n{body}");
    }
}

#[test]
fn mistakes_are_shown_where_they_are() {
    let dir = site(
        "",
        &[(
            "content/index.typ",
            "#import \"@typeset/web:0.1.0\": island\n\nText\n\n#island(\"islands/missing.ts\")\n",
        )],
    );
    let errors = build(dir.path()).errors;
    assert_eq!(errors.len(), 1, "{errors:#?}");
    assert!(
        errors[0]
            .message
            .contains("island: there is no `assets/islands/missing.ts`"),
        "{errors:#?}"
    );
    let at = errors[0].location.as_ref().unwrap();
    assert_eq!((at.file.as_str(), at.line), ("content/index.typ", 5));

    for (call, message) in [
        (
            "island('islands/none.ts')",
            "there is no `assets/islands/none.ts`",
        ),
        ("island('a.js')", "`a.js` is not a script of an island"),
        (
            "island('islands/other.ts', load='soon')",
            "unknown `load` \"soon\"",
        ),
        (
            "island('islands/other.ts', props=[1])",
            "`props` must be a map",
        ),
        ("island('islands/other.ts', prop=1)", "prop"),
    ] {
        let template = format!("<main>{{{{ {call} }}}}{{{{ page.content }}}}</main>");
        let dir = site("", &[("templates/page.html", &template)]);
        let errors = build(dir.path()).errors;
        assert!(
            errors.iter().any(|error| error.message.contains(message)),
            "{call}: {errors:#?}"
        );
    }

    let dir = site(
        "",
        &[(
            "content/index.typ",
            "#metadata((islands_load: \"soon\"))<frontmatter>\nText",
        )],
    );
    let errors = format!("{:?}", build(dir.path()).errors);
    assert!(
        errors.contains("`islands_load`: unknown `load`"),
        "{errors}"
    );
}

/// Feeds carry the body only; a cached page gives the same site.
#[test]
fn feeds_have_no_islands_and_the_cache_keeps_them() {
    let dir = site(
        "",
        &[
            (
                "content/news/_collection.toml",
                "title = \"News\"\nfeed = true\n",
            ),
            (
                "content/news/a.typ",
                "#import \"@typeset/web:0.1.0\": island\n\
                 #metadata((title: \"A\", date: datetime(year: 2026, month: 1, day: 1)))<frontmatter>\n\
                 #island(\"islands/counter.ts\", props: (start: 3), load: \"visible\")[Three]\n",
            ),
        ],
    );
    let first = build(dir.path());
    assert!(first.succeeded(), "{:#?}", first.errors);
    let feed = first
        .output
        .as_ref()
        .unwrap()
        .files
        .iter()
        .find(|(path, _)| path.ends_with("atom.xml"))
        .map(|(_, file)| match file {
            OutputFile::Data(data) => String::from_utf8_lossy(data).into_owned(),
            _ => panic!(),
        })
        .unwrap();
    assert!(feed.contains("Three"), "{feed}");
    assert!(!feed.contains("data-"), "{feed}");
    assert!(!feed.contains("start"), "{feed}");

    let second = build(dir.path());
    assert!(second.cached > 0);
    assert_eq!(
        body(&first, "news/a/index.html"),
        body(&second, "news/a/index.html")
    );
}

/// Clean builds of the same site, in different folders: the same files.
#[test]
fn islands_are_the_same_in_every_build() {
    let files = || {
        let dir = site(
            "",
            &[(
                "content/index.typ",
                "#import \"@typeset/web:0.1.0\": island\n\
                 #island(\"islands/counter.ts\", props: (start: 3))[Three]\n\
                 #island(\"islands/other.ts\", props: (start: 4), load: \"visible\")\n\
                 #island(\"islands/other.ts\", load: \"interaction\")\n",
            )],
        );
        let site = load(dir.path());
        let build = site.build();
        assert!(build.succeeded(), "{:#?}", build.errors);
        let out = dir.path().join("dist");
        build.output.unwrap().write(&site, &out).unwrap();
        let mut files = std::collections::BTreeMap::new();
        read_all(&out, &out, &mut files);
        files
    };
    let first = files();
    assert!(
        first.keys().any(|path| path.contains("islands/counter.")),
        "{:?}",
        first.keys()
    );
    for _ in 0..2 {
        assert!(files() == first, "two builds differ");
    }
}

fn read_all(dir: &Path, root: &Path, files: &mut std::collections::BTreeMap<String, Vec<u8>>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            read_all(&path, root, files);
        } else {
            let name = path.strip_prefix(root).unwrap().display().to_string();
            files.insert(name, fs::read(&path).unwrap());
        }
    }
}

#[test]
fn wrong_props_are_shown_at_the_call() {
    const CALLS: &str = "#import \"@typeset/web:0.1.0\": island\n\
         #island(\"islands/counter.ts\", props: (start: 3))\n\
         #island(\"islands/counter.ts\", props: (start: \"three\"))\n\
         #island(\"islands/counter.ts\", props: (start: 3, strat: 4))\n\
         #island(\"islands/counter.ts\")\n\
         #island(\"islands/none.ts\")\n\
         #island(\"islands/any.ts\", props: (a: 1))\n";
    let files = [
        ("content/index.typ", CALLS),
        ("assets/islands/none.ts", "export const a = 1;\n"),
        (
            "assets/islands/any.ts",
            "export default (el: HTMLElement) => { el.id = \"a\"; };\n",
        ),
        (
            "templates/page.html",
            "<main>{{ island(\"islands/counter.ts\", props={\"start\": true}, \
             load=\"media((width >= 1px))\") }}{{ page.content }}</main>",
        ),
    ];
    let dir = site("", &files);
    let found = || {
        let problems = build(dir.path()).errors;
        let mut problems: Vec<(usize, String)> = problems
            .into_iter()
            .map(|error| (error.location.map_or(0, |at| at.line), error.message))
            .collect();
        problems.sort();
        problems
    };
    let errors = found();
    let expected = [
        (
            0,
            "island `islands/counter.ts` in the template of `/`: prop `start`: Type 'boolean'",
        ),
        (
            3,
            "island `islands/counter.ts`: prop `start`: Type 'string'",
        ),
        (
            4,
            "island `islands/counter.ts`: prop `strat`: Object literal",
        ),
        (5, "Property 'start' is missing"),
        (6, "has no default export"),
    ];
    assert_eq!(errors.len(), expected.len(), "{errors:#?}");
    for ((line, message), (expected_line, part)) in errors.iter().zip(expected) {
        assert_eq!(*line, expected_line, "{errors:#?}");
        assert!(message.contains(part), "{part}\n{errors:#?}");
    }
    // Kept for the next build, until the props or the scripts change.
    let kept = dir.path().join(".typeset/cache/scripts/props.json");
    let text = fs::read_to_string(&kept).unwrap();
    assert_eq!(found(), errors);
    fs::write(&kept, text.replace("Type 'string'", "Kept")).unwrap();
    assert!(found()[1].1.contains("Kept"));
    let script = dir.path().join("assets/islands/counter.ts");
    fs::write(&script, SCRIPT.replace("start: number", "start: any")).unwrap();
    assert!(!found().iter().any(|(line, _)| *line == 3));

    let dir = site("[scripts]\ntypecheck = \"off\"\n", &files);
    let build = build(dir.path());
    assert!(build.succeeded(), "{:#?}", build.errors);
}

#[test]
fn pages_are_weighed_by_their_scripts() {
    let files = [
        (
            "content/index.typ",
            "#import \"@typeset/web:0.1.0\": island\n\
             #island(\"islands/counter.ts\", props: (start: 3))\n\
             #island(\"islands/other.ts\", load: \"visible\")\n\
             #island(\"islands/other.ts\", load: \"idle\")\n",
        ),
        ("content/plain.typ", "Plain"),
        (
            "content/now.typ",
            "#import \"@typeset/web:0.1.0\": island\n\
             #island(\"islands/other.ts\")\n",
        ),
    ];
    let dir = site(
        "[build]\nsearch = false\n[scripts]\nbudget_kb = 1\n",
        &files,
    );
    let options = SiteOptions {
        now: Some(1_798_761_600),
        ..SiteOptions::default()
    };
    let site = Site::load(dir.path(), &options).unwrap();
    let build = site.build();
    assert!(build.succeeded(), "{:#?}", build.errors);
    let pages = site.script_weights(&build);
    let names: Vec<&str> = pages.iter().map(|page| page.url.as_str()).collect();
    assert_eq!(names, ["/", "/now/"]);
    let home = &pages[0];
    assert_eq!(home.islands, 3);
    // The runtime, both scripts and what they share.
    assert_eq!(home.files.len(), 4, "{:#?}", home.files);
    assert!(home.files[0].0.contains("typeset/islands."));
    let other = home.files.iter().find(|(path, _)| path.contains("other"));
    assert_eq!(home.later, other.unwrap().1);
    assert_eq!(
        home.total,
        home.files.iter().map(|(_, size)| size).sum::<usize>()
    );
    assert_eq!((pages[1].files.len(), pages[1].later), (3, 0));

    let over: Vec<&str> = build
        .warnings
        .iter()
        .map(|warning| warning.message.as_str())
        .filter(|message| message.contains("budget_kb"))
        .collect();
    assert_eq!(over.len(), 2, "{over:?}");
    assert!(over[0].starts_with("`/` loads "), "{over:?}");
    assert!(over[0].contains("the largest is `assets/typeset/islands."));
}
