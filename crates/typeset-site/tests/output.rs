//! The output folder: planning, link checks and writing.

use std::fs;
use std::path::Path;

use typeset_site::output::Output;
use typeset_site::problems::Problem;
use typeset_site::{LoadOptions, Site, SiteOptions};
use typeset_typst::Severity;

fn site(config: &str, files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let base = if config.contains("base_url") {
        ""
    } else {
        "base_url = \"https://example.com\"\n"
    };
    fs::write(
        dir.path().join("site.toml"),
        format!("schema_version = 1\ntitle = \"T\"\n{base}{config}"),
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

fn load(root: &Path) -> Site {
    let options = SiteOptions {
        config: LoadOptions {
            default_profile: "production".into(),
            ..LoadOptions::default()
        },
        offline: true,
        now: Some(0),
        ..SiteOptions::default()
    };
    Site::load(root, &options).unwrap_or_else(|err| panic!("{err}"))
}

/// Plans the output and checks its links; returns the output or all errors.
fn plan(site: &Site) -> Result<Output, Vec<String>> {
    let compilation = site.compile();
    let rendering = site.render(&compilation);
    let mut errors: Vec<String> = compilation
        .errors
        .iter()
        .chain(&rendering.errors)
        .map(|e| e.message.clone())
        .collect();
    match Output::plan(site, &compilation, &rendering) {
        Ok(output) => {
            let problems = output.check(site, &compilation).problems;
            errors.extend(
                problems
                    .into_iter()
                    .map(|found| found.diagnostic)
                    .filter(|found| found.severity == Severity::Error)
                    .map(|e| e.message),
            );
            if errors.is_empty() {
                Ok(output)
            } else {
                Err(errors)
            }
        }
        Err(problems) => {
            errors.extend(problems.into_iter().map(|e| e.message));
            Err(errors)
        }
    }
}

const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"></svg>"#;

#[test]
fn writes_pages_files_and_static() {
    let dir = site(
        "",
        &[
            ("content/index.typ", "Home #link(\"/news/a/\")[A]"),
            ("content/news/a.typ", "#image(\"dot.svg\", alt: \"Dot\")"),
            ("content/news/dot.svg", SVG),
            ("static/robots.txt", "User-agent: *"),
            ("static/.well-known/security.txt", "Contact: x"),
        ],
    );
    let site = load(dir.path());
    let output = plan(&site).unwrap();
    // The search index has its own tests.
    let paths: Vec<&str> = output
        .files
        .keys()
        .map(String::as_str)
        .filter(|path| !path.starts_with("pagefind/"))
        .collect();
    assert_eq!(
        paths,
        [
            ".well-known/security.txt",
            "404.html",
            "index.html",
            "news/a/index.html",
            "news/dot.svg",
            "robots.txt",
            "sitemap.xml"
        ]
    );

    output.write(&site, Path::new("dist")).unwrap();
    let dist = dir.path().join("dist");
    assert!(
        fs::read_to_string(dist.join("index.html"))
            .unwrap()
            .contains("<a href=\"/news/a/\">A</a>")
    );
    assert_eq!(fs::read_to_string(dist.join("news/dot.svg")).unwrap(), SVG);
    assert_eq!(
        fs::read_to_string(dist.join("robots.txt")).unwrap(),
        "User-agent: *"
    );
    assert!(dist.join(".well-known/security.txt").is_file());

    // A second build replaces the folder: files of the old build are gone.
    fs::write(dist.join("stale.html"), "old").unwrap();
    output.write(&site, Path::new("dist")).unwrap();
    assert!(!dist.join("stale.html").exists());
    assert!(dist.join("index.html").is_file());
    let leftovers: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with(".dist"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}

#[test]
fn broken_links_are_reported_once_per_target() {
    let dir = site(
        "base_url = \"https://example.com/blog/\"\n[build]\nnot_found = false\n",
        &[
            (
                "content/a.typ",
                "= Part\n#link(\"#part\")[ok] #link(\"#nope\")[x] #link(\"/b/#top\")[y]",
            ),
            (
                "content/b.typ",
                "#link(\"../a/#part\")[ok] #link(\"https://other.org/x\")[ext]",
            ),
            ("content/日本.typ", "U"),
            (
                "content/c.typ",
                "#link(\"/%E6%97%A5%E6%9C%AC/\")[encoded] #link(\"/日本/index.html\")[file]",
            ),
            (
                "templates/base.html",
                "<a href=\"{{ url('/missing/') }}\">x</a><a href=\"/outside/\">o</a>\
                 {% block main %}{% endblock %}",
            ),
        ],
    );
    let site = load(dir.path());
    let errors = plan(&site).unwrap_err();
    assert_eq!(
        errors,
        [
            "broken link `#nope` (no element with id `nope` there), on /a/",
            "broken link `/blog/b/#top` (no element with id `top` there), on /a/",
            "broken link `/blog/missing/` (no such page or file), on /a/, /b/, /c/ and 1 more",
        ]
    );
}

#[test]
fn links_to_a_page_that_does_not_compile_are_not_broken() {
    let dir = site(
        "",
        &[
            (
                "content/a.typ",
                "#import \"@typeset/web:0.1.0\": page-link\n\
                 #link(\"/new/#part\")[x] #page-link(\"bad.typ\")[y] #link(\"/none/\")[z]",
            ),
            (
                "content/bad.typ",
                "#metadata((title: \"Bad\", slug: \"new\"))<frontmatter>\n#nothing",
            ),
            ("content/index.typ", "Home"),
        ],
    );
    let build = load(dir.path()).build();
    let errors: Vec<&str> = build.errors.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(
        errors,
        [
            "unknown variable: nothing",
            "broken link `/none/` (no such page or file), on /a/",
        ]
    );
    let failed = &build.failed[0];
    assert_eq!(failed.source.path, Path::new("content/bad.typ"));
    assert_eq!(failed.title.as_deref(), Some("Bad"));
    assert_eq!(failed.url, "/new/");
    assert_eq!(failed.errors[0], build.errors[0]);
    // The same, for programs.
    let [problem] = build.page_problems.as_slice() else {
        panic!("{:#?}", build.page_problems);
    };
    let target = "/none/".to_owned();
    let why = "no such page or file".to_owned();
    assert_eq!(problem.problem, Problem::BrokenLink { target, why });
    assert_eq!(problem.pages, ["/a/"]);
    assert_eq!(problem.diagnostic, build.errors[1]);
}

#[test]
fn outputs_at_one_path_are_an_error() {
    let dir = site(
        "",
        &[
            ("content/about.typ", "About"),
            ("static/about/index.html", "static"),
        ],
    );
    let errors = plan(&load(dir.path())).unwrap_err();
    assert_eq!(
        errors,
        [
            "several outputs would be written to `about/index.html`: content/about.typ, static/about/index.html"
        ]
    );
}

#[test]
fn dangerous_output_folders_are_refused() {
    let dir = site("", &[("content/index.typ", "Hi")]);
    let site = load(dir.path());
    let output = plan(&site).unwrap();
    for out in [".", "..", "content", "static", "templates/x"] {
        let err = output.write(&site, Path::new(out)).unwrap_err();
        assert!(
            err.starts_with("refusing to write the site into"),
            "{out}: {err}"
        );
    }
    assert!(dir.path().join("content/index.typ").is_file());

    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("keep.txt"), "mine").unwrap();
    let err = output.write(&site, outside.path()).unwrap_err();
    assert!(
        err.ends_with("it is outside the site and not empty"),
        "{err}"
    );
    assert!(outside.path().join("keep.txt").is_file());

    let empty = tempfile::tempdir().unwrap();
    output.write(&site, &empty.path().join("www")).unwrap();
    assert!(empty.path().join("www/index.html").is_file());
}

/// The site reached through a symbolic link, like temporary folders on
/// macOS (`/var` → `/private/var`): a source folder that does not exist
/// yet is still refused.
#[cfg(unix)]
#[test]
fn dangerous_output_folders_are_refused_through_symbolic_links() {
    let dir = site("", &[("content/index.typ", "Hi")]);
    let links = tempfile::tempdir().unwrap();
    let link = links.path().join("site");
    std::os::unix::fs::symlink(dir.path(), &link).unwrap();
    let site = load(&link);
    let output = plan(&site).unwrap();
    for out in [".", "..", "content", "data", "templates/x", "assets/a/b"] {
        let err = output.write(&site, Path::new(out)).unwrap_err();
        assert!(
            err.starts_with("refusing to write the site into"),
            "{out}: {err}"
        );
    }
}

#[test]
fn accessibility_problems_are_warnings_once_per_problem() {
    let dir = site(
        "",
        &[
            // Typst images without `alt` are reported while compiling.
            ("content/a.typ", "== Deep\n#image(\"dot.svg\")"),
            ("content/dot.svg", SVG),
            (
                "content/b.typ",
                "== Deep\n#link(\"https://example.org/x#part\")[]",
            ),
            (
                "content/c.typ",
                "= Fine\n#link(\"mailto:a@example.com\")[Mail]",
            ),
            ("content/index.typ", "Home"),
            ("static/logo.png", "png"),
            (
                "templates/page.html",
                "{% extends \"base.html\" %}{% block main %}<h1>T</h1><img src=\"{{ url('/logo.png') }}\">\
                 {{ page.content }}{% endblock %}",
            ),
        ],
    );
    let site = load(dir.path());
    let build = site.build();
    assert!(build.errors.is_empty(), "{:#?}", build.errors);
    let warnings: Vec<&str> = build.warnings.iter().map(|w| w.message.as_str()).collect();
    assert_eq!(
        warnings,
        [
            "image has no alternative text",
            "accessibility: heading levels skip from 1 to 3 at \"Deep\", on /a/, /b/",
            "accessibility: the image `/logo.png` has no alternative text (`alt`), \
             on /a/, /b/, /c/ and 1 more",
            "accessibility: the link to `https://example.org/x#part` has no text for screen readers, on /b/",
        ]
    );
    assert!(build.warnings[1..].iter().all(|w| w.location.is_none()));
    // External links, without fragment; `mailto:` is not one.
    assert_eq!(
        build.external_links.into_iter().collect::<Vec<_>>(),
        [("https://example.org/x".to_owned(), vec!["/b/".to_owned()])]
    );
}
