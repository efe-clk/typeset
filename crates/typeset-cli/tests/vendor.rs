//! `typeset vendor` end to end. The user's package folders are faked with
//! `XDG_DATA_HOME` and `XDG_CACHE_HOME`, which only Linux reads.
#![cfg(target_os = "linux")]

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn typeset(dir: &Path, home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_typeset"))
        .args(args)
        .current_dir(dir)
        .env("NO_COLOR", "1")
        .env_remove("TYPESET_ENV")
        .env_remove("TYPESET_ENV")
        .env("XDG_DATA_HOME", home.join("data"))
        .env("XDG_CACHE_HOME", home.join("cache"))
        .output()
        .unwrap()
}

/// A package with a `lib.typ` in `base/<namespace>/<name>/<version>/`.
fn package(base: &Path, namespace: &str, name: &str, version: &str, lib: &str) {
    let dir = base.join(namespace).join(name).join(version);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(
        dir.join("typst.toml"),
        format!(
            "[package]\nname = \"{name}\"\nversion = \"{version}\"\nentrypoint = \"lib.typ\"\n"
        ),
    )
    .unwrap();
    fs::write(dir.join("lib.typ"), lib).unwrap();
    fs::write(dir.join("src/part.typ"), "#let part = \"part\"").unwrap();
}

fn stderr(out: &Output) -> String {
    String::from_utf8(out.stderr.clone()).unwrap()
}

#[test]
fn copies_used_packages_and_builds_offline_with_them() {
    let site = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let root = site.path();
    fs::write(
        root.join("site.toml"),
        "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com\"\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("content")).unwrap();
    // The home page uses a @local package, which uses a downloaded one; a
    // draft uses another downloaded one.
    fs::write(
        root.join("content/index.typ"),
        "#import \"@local/helper:0.1.0\": greet\n#greet",
    )
    .unwrap();
    fs::write(
        root.join("content/draft.typ"),
        "#metadata((draft: true))<frontmatter>\n#import \"@preview/extra:0.2.0\": x\n#x",
    )
    .unwrap();
    let data = home.path().join("data/typst/packages");
    let cache = home.path().join("cache/typst/packages");
    package(
        &data,
        "local",
        "helper",
        "0.1.0",
        "#import \"@preview/dep:1.0.0\": name\n#import \"src/part.typ\": part\n\
         #let greet = [Hello #name #part]",
    );
    package(&cache, "preview", "dep", "1.0.0", "#let name = \"dep\"");
    package(&cache, "preview", "extra", "0.2.0", "#let x = \"extra\"");
    package(&cache, "preview", "unused", "9.0.0", "#let y = 1");
    // An old vendored package no page uses.
    package(
        &root.join("vendor/packages"),
        "preview",
        "old",
        "0.1.0",
        "#let z = 1",
    );

    let out = typeset(root, home.path(), &["vendor", "--offline"]);
    let text = stderr(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert_eq!(
        text,
        "copied 3 packages into vendor/packages: @local/helper:0.1.0, \
         @preview/dep:1.0.0, @preview/extra:0.2.0\n\
         not used by any page (remove them by hand if they are not needed): \
         @preview/old:0.1.0\n"
    );
    let vendor = root.join("vendor/packages");
    assert!(vendor.join("local/helper/0.1.0/src/part.typ").is_file());
    assert!(vendor.join("preview/dep/1.0.0/typst.toml").is_file());
    assert!(vendor.join("preview/extra/0.2.0/lib.typ").is_file());
    assert!(!vendor.join("preview/unused").exists());
    // No temporary folders are left behind.
    assert!(
        fs::read_dir(vendor.join("preview/dep"))
            .unwrap()
            .all(|entry| !entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with('.'))
    );

    // Without the user's packages, the site still builds.
    let empty = tempfile::tempdir().unwrap();
    let out = typeset(root, empty.path(), &["build", "--offline", "--drafts"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let html = fs::read_to_string(root.join("dist/index.html")).unwrap();
    assert!(html.contains("Hello dep part"), "{html}");

    // A second run has nothing to copy.
    let out = typeset(root, home.path(), &["vendor", "--offline"]);
    let text = stderr(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(
        text.starts_with(
            "nothing to copy into vendor/packages; already there: @local/helper:0.1.0, \
             @preview/dep:1.0.0, @preview/extra:0.2.0\n"
        ),
        "{text}"
    );
}

#[test]
fn missing_packages_are_errors() {
    let site = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let root = site.path();
    fs::write(
        root.join("site.toml"),
        "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com\"\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("content")).unwrap();
    fs::write(
        root.join("content/index.typ"),
        "#import \"@preview/nowhere:0.1.0\": x\n#x",
    )
    .unwrap();
    let out = typeset(root, home.path(), &["vendor", "--offline"]);
    let text = stderr(&out);
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(text.contains("@preview/nowhere:0.1.0"), "{text}");
    assert!(
        text.contains("nothing to copy into vendor/packages"),
        "{text}"
    );
}
