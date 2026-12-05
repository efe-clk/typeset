//! TypeScript in the assets (KR-13), through TypeScript's own `tsc` and
//! rolldown. The first run downloads TypeScript into the user's cache.

use std::fs;
use std::path::{Path, PathBuf};

use tfw_assets::{Assets, Options, process};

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
            scripts_dir: PathBuf::from(".tfw/scripts"),
            online: true,
        },
    );
    (assets, errors.iter().map(ToString::to_string).collect())
}

fn text(assets: &Assets, logical: &str) -> String {
    String::from_utf8(assets.files[logical].data.to_vec()).unwrap()
}

#[test]
fn compiles_bundles_and_fingerprints() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let root = dir.path();
    write(
        root,
        &[
            (
                "assets/js/main.ts",
                "import { Colour, Maths, add, Counter } from \"./_util\";\n\
                 import type { Point } from \"./types\";\n\
                 const p: Point = { x: add(1, 2), y: Maths.pi };\n\
                 document.title = `${Colour.Blue} ${p.x} ${new Counter().next()}`;\n",
            ),
            (
                "assets/js/_util.ts",
                "export enum Colour { Red = \"red\", Blue = \"blue\" }\n\
                 export namespace Maths { export const pi = 3.14; }\n\
                 export function add(a: number, b: number): number { return a + b; }\n\
                 export function unused(): string { return \"never in the bundle\"; }\n\
                 function logged<T extends abstract new (...a: any[]) => any>(c: T, _: ClassDecoratorContext) { return c; }\n\
                 @logged export class Counter { #n = 0; next() { return ++this.#n; } }\n",
            ),
            (
                "assets/js/types.d.ts",
                "export interface Point { x: number; y: number }\n",
            ),
            ("assets/js/plain.js", "console.log('as it is')"),
        ],
    );
    let (assets, errors) = run(root, false);
    assert_eq!(errors, Vec::<String>::new());
    let logical: Vec<&str> = assets.files.keys().map(String::as_str).collect();
    // Only the entry is published; `.js` stays as it is.
    assert_eq!(logical, ["js/main.ts", "js/plain.js"]);
    let path = assets.path("js/main.ts").unwrap();
    assert!(
        path.starts_with("assets/js/main.") && path.ends_with(".js"),
        "{path}"
    );
    let code = text(&assets, "js/main.ts");
    assert!(!code.contains("import "), "bundled: {code}");
    assert!(code.contains("\"blue\""), "the enum: {code}");
    assert!(!code.contains("never in the bundle"), "tree-shaken: {code}");
    assert!(!code.contains(": number"), "no types left: {code}");
    assert_eq!(text(&assets, "js/plain.js"), "console.log('as it is')");

    // Minified, and the same input gives the same file.
    let (minified, errors) = run(root, true);
    assert_eq!(errors, Vec::<String>::new());
    let small = text(&minified, "js/main.ts");
    assert!(small.len() < code.len(), "{small}");
    let (again, _) = run(root, true);
    assert_eq!(again.path("js/main.ts"), minified.path("js/main.ts"));
}

#[test]
fn type_errors_name_the_file_and_line() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let root = dir.path();
    write(
        root,
        &[
            (
                "assets/js/main.ts",
                "import { f } from \"./_lib\";\nf(1);\n",
            ),
            (
                "themes/t/assets/js/_lib.ts",
                "export function f(s: string) {}\nconst n: number = \"x\";\n",
            ),
        ],
    );
    let (assets, mut errors) = run(root, false);
    assert!(assets.path("js/main.ts").is_none());
    errors.sort();
    assert_eq!(errors.len(), 2, "{errors:#?}");
    assert!(
        errors[0].starts_with("assets/js/main.ts:2:3: Argument of type 'number'")
            && errors[0].ends_with("(TS2345)"),
        "{errors:#?}"
    );
    // A theme's file is named where it is.
    assert!(
        errors[1].starts_with("themes/t/assets/js/_lib.ts:2:7: Type 'string'"),
        "{errors:#?}"
    );
}

#[test]
fn site_replaces_a_theme_script() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let root = dir.path();
    write(
        root,
        &[
            (
                "themes/t/assets/js/main.ts",
                "import { name } from \"./_name\";\nconsole.log(name);\n",
            ),
            (
                "themes/t/assets/js/_name.ts",
                "export const name = \"theme\";\n",
            ),
            ("assets/js/_name.ts", "export const name = \"site\";\n"),
        ],
    );
    let (assets, errors) = run(root, false);
    assert_eq!(errors, Vec::<String>::new());
    let code = text(&assets, "js/main.ts");
    assert!(
        code.contains("\"site\"") && !code.contains("\"theme\""),
        "{code}"
    );
}

#[test]
fn unresolved_import_is_an_error() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let root = dir.path();
    write(root, &[("assets/js/main.ts", "import \"./missing\";\n")]);
    let (_, errors) = run(root, false);
    assert_eq!(errors.len(), 1, "{errors:#?}");
    assert!(
        errors[0].starts_with("assets/js/main.ts:1:8: Cannot find module")
            && errors[0].contains("'./missing'"),
        "{errors:#?}"
    );
}

#[test]
fn without_typescript_nothing_runs() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let root = dir.path();
    write(root, &[("assets/js/_only-a-part.ts", "export {};\n")]);
    let (assets, errors) = run(root, false);
    assert_eq!(errors, Vec::<String>::new());
    assert!(assets.files.is_empty());
    assert!(!root.join(".tfw").exists());
}
