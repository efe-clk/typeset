//! A crash (a Rust panic) in any part of a build becomes the error of the
//! page or file it happened in; `typeset build` reports it like any other error
//! and does not stop with a panic. `TEST_TYPESET_CRASH` (debug builds only)
//! makes the guarded call whose description contains it crash.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn build(dir: &Path, crash: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_typeset"))
        .args(["build", "--no-cache"])
        .current_dir(dir)
        .env("NO_COLOR", "1")
        .env("TEST_TYPESET_CRASH", crash)
        .env_remove("TYPESET_ENV")
        .env_remove("TYPESET_ENV")
        .output()
        .unwrap()
}

/// A site with a page, a stylesheet, an image and a script entry.
fn site() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("site.toml"),
        "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com\"\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("content")).unwrap();
    fs::write(
        root.join("content/index.typ"),
        "Hello #image(\"photo.png\", alt: \"A pixel\")",
    )
    .unwrap();
    fs::write(
        root.join("content/photo.png"),
        include_bytes!("../../typeset-typst/tests/elements/assets/pixel.png"),
    )
    .unwrap();
    fs::write(root.join("content/about.typ"), "About").unwrap();
    fs::create_dir_all(root.join("assets/css")).unwrap();
    fs::write(root.join("assets/css/site.css"), "p { margin: 7px }").unwrap();
    fs::create_dir_all(root.join("assets/js")).unwrap();
    fs::write(root.join("assets/js/main.ts"), "console.log(1);\n").unwrap();
    dir
}

/// Builds with a crash in `crash`; checks that the build reports it as a
/// problem of `file`, with the request to report it, and no panic.
fn crashes(crash: &str, file: &str, code: i32) -> String {
    let dir = site();
    let out = build(dir.path(), crash);
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(code), "{crash}: {stderr}");
    assert!(!stderr.contains("panicked"), "{crash}: {stderr}");
    let line = stderr
        .lines()
        .find(|line| line.contains("typeset crashed"))
        .unwrap_or_else(|| panic!("{crash}: no crash reported: {stderr}"));
    assert!(line.contains(file), "{crash}: {line}");
    assert!(stderr.contains("please report it"), "{crash}: {stderr}");
    stderr
}

#[test]
fn without_a_crash_the_site_builds() {
    let dir = site();
    let out = build(dir.path(), "");
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(0), "{stderr}");
    assert!(stderr.contains("0 errors, 0 warnings"), "{stderr}");
}

#[test]
fn a_crash_in_a_page_is_its_error() {
    let stderr = crashes("compiling `content/about.typ`", "about.typ", 1);
    assert!(stderr.contains("1 error"), "{stderr}");
}

#[test]
fn a_crash_in_a_template_is_the_pages_error() {
    crashes("rendering `content/about.typ`", "content/about.typ", 1);
}

#[test]
fn a_crash_in_a_stylesheet_is_its_error() {
    crashes("processing `assets/css/site.css`", "assets/css/site.css", 1);
}

#[test]
fn a_crash_in_the_scripts_is_their_error() {
    crashes("compiling the scripts", "assets/js/main.ts", 1);
}

#[test]
fn a_crash_in_an_image_is_a_warning() {
    // The image is published as it is, without smaller versions.
    crashes("resizing", "photo.png", 0);
}

#[test]
fn a_crash_in_the_search_index_is_an_error() {
    crashes("building the search index", "search index", 1);
}

/// A site that also has a theme with options, a lock file, a hook, an island,
/// a data file with schema, a collection with schema, and pages from data.
fn rich_site() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("site.toml"),
        "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com\"\n\n\
         [theme]\nname = \"custom\"\n[theme.options]\naccent = \"#112233\"\n\n\
         [hooks]\npre_build = [\"hooks/pre.sh\"]\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("themes/custom")).unwrap();
    fs::write(
        root.join("themes/custom/theme.toml"),
        "schema_version = 1\nname = \"custom\"\nversion = \"1.0.0\"\n\n\
         [options.accent]\ntype = \"color\"\ndefault = \"#000000\"\n",
    )
    .unwrap();
    let hash = typeset_site::lock::tree_hash(&root.join("themes/custom")).unwrap();
    fs::write(
        root.join("typeset.lock"),
        format!(
            "version = 1\n\n[[theme]]\nname = \"custom\"\nversion = \"1.0.0\"\n\
             source = \"./custom\"\nhash = \"{hash}\"\n"
        ),
    )
    .unwrap();
    fs::create_dir_all(root.join("hooks")).unwrap();
    let hook = root.join("hooks/pre.sh");
    fs::write(&hook, "#!/bin/sh\nexit 0\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    }
    fs::create_dir_all(root.join("data")).unwrap();
    fs::write(
        root.join("data/team.toml"),
        "[[members]]\nslug = \"ada\"\nname = \"Ada\"\n",
    )
    .unwrap();
    fs::write(
        root.join("data/team.schema.toml"),
        "[members]\ntype = \"list\"\n[members.items]\ntype = \"object\"\n\
         [members.items.fields]\nslug = { type = \"string\", required = true }\n\
         name = { type = \"string\", required = true }\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("content/posts")).unwrap();
    fs::write(
        root.join("content/posts/_collection.toml"),
        "[schema]\ntitle = { type = \"string\", required = true }\n",
    )
    .unwrap();
    fs::write(
        root.join("content/posts/one.typ"),
        "#metadata((title: \"One\"))<frontmatter>\nHello",
    )
    .unwrap();
    fs::create_dir_all(root.join("content/team")).unwrap();
    fs::write(
        root.join("content/team/_from_data.toml"),
        "data = \"team\"\nitems = \"members\"\nslug = \"slug\"\n[fields]\ntitle = \"name\"\n",
    )
    .unwrap();
    fs::write(
        root.join("content/team/_item.typ"),
        "#import \"@typeset/web:0.1.0\": item\n#item().name",
    )
    .unwrap();
    fs::create_dir_all(root.join("assets/islands")).unwrap();
    fs::write(
        root.join("assets/islands/box.ts"),
        "import type { Island } from \"typeset\";\n\
         const init: Island<{ n: number }> = (el, props) => { el.textContent = String(props.n); };\n\
         export default init;\n",
    )
    .unwrap();
    fs::write(
        root.join("content/index.typ"),
        "#import \"@typeset/web:0.1.0\": island\n\
         #island(\"islands/box.ts\", props: (n: 1))[1]",
    )
    .unwrap();
    dir
}

fn rich_crashes(crash: &str, what: &str, code: i32) {
    let dir = rich_site();
    let out = build(dir.path(), crash);
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(code), "{crash}: {stderr}");
    assert!(!stderr.contains("panicked"), "{crash}: {stderr}");
    let line = stderr
        .lines()
        .find(|line| line.contains("typeset crashed"))
        .unwrap_or_else(|| panic!("{crash}: no crash reported: {stderr}"));
    assert!(line.contains(what), "{crash}: {line}");
    assert!(stderr.contains("please report it"), "{crash}: {stderr}");
}

#[test]
fn a_crash_in_a_hook_is_an_error() {
    rich_crashes("running pre_build hook `hooks/pre.sh`", "hooks/pre.sh", 1);
}

#[test]
fn a_crash_in_theme_install_is_an_error() {
    let dir = site();
    let out = Command::new(env!("CARGO_BIN_EXE_typeset"))
        .args(["theme", "add", "default", "--yes"])
        .current_dir(dir.path())
        .env("NO_COLOR", "1")
        .env("TEST_TYPESET_CRASH", "installing theme `default`")
        .output()
        .unwrap();
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(!stderr.contains("panicked"), "{stderr}");
    assert!(
        stderr.contains("typeset crashed") && stderr.contains("default"),
        "{stderr}"
    );
    assert!(stderr.contains("please report it"), "{stderr}");
}

#[test]
fn a_crash_in_the_lock_file_is_an_error() {
    rich_crashes("reading `typeset.lock`", "typeset.lock", 1);
}

#[test]
fn a_crash_in_theme_toml_is_an_error() {
    rich_crashes("reading `themes/custom/theme.toml`", "theme.toml", 2);
}

#[test]
fn a_crash_in_theme_options_is_an_error() {
    rich_crashes("checking `[theme.options]` of `custom`", "theme.options", 2);
}

#[test]
fn a_crash_in_island_props_is_an_error() {
    rich_crashes("checking island props", "island props", 1);
}

#[test]
fn a_crash_in_a_data_file_is_an_error() {
    rich_crashes("reading data file `data/team.toml`", "data/team.toml", 2);
}

#[test]
fn a_crash_in_a_data_schema_is_an_error() {
    rich_crashes(
        "reading schema `data/team.schema.toml`",
        "data/team.schema.toml",
        2,
    );
}

#[test]
fn a_crash_in_a_collection_config_is_an_error() {
    rich_crashes(
        "reading `content/posts/_collection.toml`",
        "_collection.toml",
        2,
    );
}

#[test]
fn a_crash_in_collection_schema_checking_is_an_error() {
    rich_crashes(
        "checking schema of `content/posts/one.typ`",
        "content/posts/one.typ",
        1,
    );
}

#[test]
fn a_crash_in_from_data_is_an_error() {
    rich_crashes(
        "making pages from `content/team/_from_data.toml`",
        "_from_data.toml",
        2,
    );
}
