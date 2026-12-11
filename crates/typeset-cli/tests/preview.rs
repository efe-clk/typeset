//! `typeset preview` end to end: the built site served as Caddy serves it.

mod common;

use std::fs;
use std::process::Command;

use common::Server;

fn typeset(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_typeset"))
        .args(args)
        .env("NO_COLOR", "1")
        .env_remove("TYPESET_ENV")
        .env_remove("TYPESET_ENV")
        .output()
        .unwrap()
}

#[test]
fn serves_the_built_site_like_caddy() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("site.toml"),
        "schema_version = 1\ntitle = \"T\"\nbase_url = \"https://example.com/\"\n\
         default_lang = \"tr\"\nlanguages = [\"tr\", \"en\"]\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("content/en")).unwrap();
    fs::write(root.join("content/index.typ"), "Ana sayfa").unwrap();
    fs::write(
        root.join("content/a.typ"),
        "#metadata((title: \"A\", aliases: \"/old/\"))<frontmatter>\nSayfa A",
    )
    .unwrap();
    fs::write(root.join("content/404.typ"), "Sayfa yok").unwrap();
    fs::write(root.join("content/en/index.typ"), "Home").unwrap();
    fs::write(root.join("content/en/404.typ"), "No such page").unwrap();
    let built = typeset(&["build", "--offline", "--root", root.to_str().unwrap()]);
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );

    let server = Server::preview(root);
    let (status, home) = server.get("/");
    assert_eq!(status, 200);
    assert!(home.contains("<p>Ana sayfa</p>"), "{home}");
    // No live reload script: the files as they are deployed.
    assert!(!home.contains("EventSource"), "{home}");
    assert!(server.get("/a/").1.contains("<p>Sayfa A</p>"));

    // A folder without `/` and an alias redirect.
    let (status, head, _) = server.request("/a");
    assert_eq!(status, 308);
    assert!(head.contains("location: /a/"), "{head}");
    let (status, head, _) = server.request("/old/");
    assert_eq!(status, 301);
    assert!(head.contains("location: /a/"), "{head}");

    // 404 pages by language folder; the redirects file is not published.
    let (status, page) = server.get("/missing/");
    assert_eq!(status, 404);
    assert!(page.contains("Sayfa yok"), "{page}");
    let (status, page) = server.get("/en/missing/");
    assert_eq!(status, 404);
    assert!(page.contains("No such page"), "{page}");
    assert_eq!(server.get("/_redirects.caddy").0, 404);
    assert_eq!(server.get("/../site.toml").0, 404);
}

#[test]
fn without_a_build_it_says_to_build_first() {
    let dir = tempfile::tempdir().unwrap();
    let out = typeset(&["preview", "--root", dir.path().to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("run `typeset build` first"), "{stderr}");
}
