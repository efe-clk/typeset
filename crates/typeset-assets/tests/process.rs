//! Processing asset folders.

use std::fs;
use std::path::{Path, PathBuf};

use typeset_assets::{Assets, Options, process};

fn write(root: &Path, files: &[(&str, &str)]) {
    for (path, text) in files {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
}

fn run(root: &Path, minify: bool) -> (Assets, Vec<String>) {
    let (assets, errors) = process(
        root,
        &[PathBuf::from("themes/t/assets"), PathBuf::from("assets")],
        &Options {
            minify,
            ..Options::default()
        },
    );
    (assets, errors.iter().map(ToString::to_string).collect())
}

fn text(assets: &Assets, logical: &str) -> String {
    String::from_utf8(assets.files[logical].data.to_vec()).unwrap()
}

#[test]
fn bundles_rewrites_and_fingerprints() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        &[
            (
                "assets/css/main.css",
                "@import url(\"https://fonts.example/a.css\");\n@import \"_vars.css\";\n\
                 .card { color: var(--accent); & h2 { margin: 0 } }\n\
                 @font-face { font-family: X; src: url(../fonts/x.woff2) format(\"woff2\"); }\n\
                 .logo { background: url(\"../img/logo.svg#part\"), url(data:image/gif;base64,R0) }\n\
                 .user-select { user-select: none }",
            ),
            ("assets/css/_vars.css", ":root { --accent: #ff0000 }"),
            ("assets/fonts/x.woff2", "font"),
            ("assets/img/logo.svg", "<svg/>"),
            ("assets/js/app.js", "console.log(1)"),
            ("assets/.hidden", "x"),
        ],
    );
    let (assets, errors) = run(root, true);
    assert_eq!(errors, Vec::<String>::new());
    let logical: Vec<&str> = assets.files.keys().map(String::as_str).collect();
    assert_eq!(
        logical,
        ["css/main.css", "fonts/x.woff2", "img/logo.svg", "js/app.js"]
    );
    let font = assets.path("fonts/x.woff2").unwrap();
    assert!(font.starts_with("assets/fonts/x.") && font.ends_with(".woff2"));
    let css = text(&assets, "css/main.css");
    let font_name = font.rsplit('/').next().unwrap();
    let logo_name = assets
        .path("img/logo.svg")
        .unwrap()
        .rsplit('/')
        .next()
        .unwrap();
    for expected in [
        "@import \"https://fonts.example/a.css\"".to_owned(),
        ":root{--accent:red}".to_owned(),
        ".card h2{margin:0}".to_owned(),
        format!("url(\"../fonts/{font_name}\")"),
        format!("url(\"../img/{logo_name}#part\")"),
        "url(\"data:image/gif;base64,R0\")".to_owned(),
        "-webkit-user-select:none".to_owned(),
    ] {
        assert!(css.contains(&expected), "{expected}\n{css}");
    }
    assert!(!css.contains('\n'), "{css}");

    // The name follows the content.
    let before = assets.path("css/main.css").unwrap().to_owned();
    fs::write(
        root.join("assets/css/_vars.css"),
        ":root { --accent: blue }",
    )
    .unwrap();
    let (assets, _) = run(root, true);
    assert_ne!(assets.path("css/main.css").unwrap(), before);

    // Not minified: readable.
    let (assets, _) = run(root, false);
    assert!(text(&assets, "css/main.css").contains('\n'));
}

#[test]
fn the_site_replaces_files_of_its_theme() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        &[
            (
                "themes/t/assets/css/theme.css",
                "@import \"_colors.css\"; a { color: var(--c) }",
            ),
            ("themes/t/assets/css/_colors.css", ":root { --c: blue }"),
            ("themes/t/assets/img/a.png", "theme"),
            ("assets/css/_colors.css", ":root { --c: green }"),
            ("assets/img/a.png", "site"),
        ],
    );
    let (assets, errors) = run(root, true);
    assert_eq!(errors, Vec::<String>::new());
    assert!(text(&assets, "css/theme.css").contains("--c:green"));
    assert_eq!(&*assets.files["img/a.png"].data, b"site");
}

#[test]
fn problems_name_the_file_and_place() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        &[
            ("assets/a.css", "@import \"missing.css\";"),
            ("assets/b.css", "p {\n  background: url(img/none.png);\n}"),
            ("assets/c.css", "@import \"../../outside.css\";"),
            ("assets/d.css", "p { color: red; }\n}}} @media ( {"),
            (
                "assets/e.css",
                "@import \"x.css\";\n@import \"https://a.org/b.css\";",
            ),
            ("assets/x.css", ""),
        ],
    );
    let (_, errors) = run(root, true);
    assert_eq!(errors.len(), 5, "{errors:#?}");
    assert!(
        errors[0].starts_with("assets/a.css")
            && errors[0].contains("no such stylesheet in the assets: `missing.css`"),
        "{}",
        errors[0]
    );
    assert_eq!(
        errors[1],
        "assets/b.css:2:19: `url(img/none.png)`: no such file in the assets: `img/none.png`"
    );
    assert!(
        errors[2].contains("leads out of the assets folder"),
        "{}",
        errors[2]
    );
    assert!(errors[3].starts_with("assets/d.css:"), "{}", errors[3]);
    assert!(
        errors[4].starts_with("assets/e.css:2:1: An external `@import`"),
        "{}",
        errors[4]
    );
}

/// Of two missing imports, always the first is told, though the bundler
/// reads them in parallel (found by the random tests, 11.2).
#[test]
fn the_first_missing_import_is_told() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let mut imports = String::new();
    for i in 0..8 {
        write(
            root,
            &[(&format!("assets/css/_{i}.css") as &str, "p { margin: 1px }")],
        );
        imports += &format!("@import \"_{i}.css\";\n");
    }
    write(
        root,
        &[(
            "assets/css/main.css",
            &format!(
                "{imports}@import \"_first-missing.css\";\n{imports}@import \"_second-missing.css\";\n"
            ),
        )],
    );
    for _ in 0..20 {
        let (_, errors) = run(root, true);
        assert_eq!(errors.len(), 1, "{errors:#?}");
        assert!(errors[0].contains("_first-missing.css"), "{}", errors[0]);
    }
}
