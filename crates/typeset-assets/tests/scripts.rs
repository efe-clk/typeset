//! TypeScript in the assets (KR-13), through TypeScript's own `tsc` and
//! rolldown. The first run downloads TypeScript into the user's cache.

use std::fs;
use std::path::{Path, PathBuf};

use typeset_assets::{Assets, Options, TypeCheck, process};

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
            scripts_dir: PathBuf::from(".typeset/scripts"),
            online: true,
            ..Options::default()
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
fn type_errors_can_be_warnings_or_unchecked() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let root = dir.path();
    write(
        root,
        &[(
            "assets/js/main.ts",
            "const n: number = \"x\";\nconsole.log(n);\n",
        )],
    );
    let with = |type_check| {
        let (assets, errors) = process(
            root,
            &[PathBuf::from("assets")],
            &Options {
                scripts_dir: PathBuf::from(".typeset/scripts"),
                online: true,
                type_check,
                ..Options::default()
            },
        );
        let warnings: Vec<String> = assets.warnings.iter().map(ToString::to_string).collect();
        let errors: Vec<String> = errors.iter().map(ToString::to_string).collect();
        (assets, errors, warnings)
    };

    let (assets, errors, warnings) = with(TypeCheck::Errors);
    assert!(assets.path("js/main.ts").is_none());
    assert_eq!(errors.len(), 1, "{errors:#?}");
    assert!(warnings.is_empty());

    // Still published; the type error is a warning, at its place.
    let (assets, errors, warnings) = with(TypeCheck::Warnings);
    assert!(errors.is_empty(), "{errors:#?}");
    assert!(text(&assets, "js/main.ts").contains("\"x\""));
    assert_eq!(warnings.len(), 1, "{warnings:#?}");
    assert!(
        warnings[0].starts_with("assets/js/main.ts:1:7: Type 'string'"),
        "{warnings:#?}"
    );

    let (assets, errors, warnings) = with(TypeCheck::Off);
    assert!(errors.is_empty() && warnings.is_empty(), "{errors:#?}");
    assert!(assets.path("js/main.ts").is_some());

    // A mistake `tsc` cannot compile past stays an error.
    write(root, &[("assets/js/main.ts", "const = ;\n")]);
    for type_check in [TypeCheck::Warnings, TypeCheck::Off] {
        let (assets, errors, warnings) = with(type_check);
        assert!(assets.path("js/main.ts").is_none());
        assert!(!errors.is_empty() && warnings.is_empty(), "{type_check:?}");
    }

    // Unchecked, a mistake only the bundler sees is told in words (found
    // by the random tests, 11.2: it was shown as a Rust structure).
    write(
        root,
        &[("assets/js/main.ts", "const a = 1;\nconst a = 2;\n")],
    );
    let (assets, errors, _) = with(TypeCheck::Off);
    assert!(assets.path("js/main.ts").is_none());
    assert_eq!(
        errors,
        ["assets/js/main.ts: Identifier `a` has already been declared"],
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
    assert!(!root.join(".typeset").exists());
}

fn part<'a>(assets: &'a Assets, prefix: &str) -> Vec<&'a str> {
    assets
        .parts
        .iter()
        .map(|part| part.path.as_str())
        .filter(|path| path.starts_with(prefix))
        .collect()
}

fn part_text(assets: &Assets, path: &str) -> String {
    let part = assets.parts.iter().find(|part| part.path == path).unwrap();
    String::from_utf8(part.data.to_vec()).unwrap()
}

#[test]
fn shared_code_lazy_imports_workers_json_and_wasm() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let root = dir.path();
    write(
        root,
        &[
            (
                "assets/js/main.ts",
                "import { shared } from \"./_shared.ts\";\n\
                 import settings from \"./_settings.json\";\n\
                 const worker = new Worker(new URL(\"./_worker.ts\", import.meta.url), { type: \"module\" });\n\
                 const wasm = new URL(\"../wasm/add.wasm\", import.meta.url);\n\
                 document.title = shared() + settings.name + worker + wasm;\n\
                 document.onclick = async () => (await import(\"./_heavy.ts\")).heavy();\n",
            ),
            (
                "assets/js/other.ts",
                "import { shared } from \"./_shared\";\nconsole.log(shared());\n",
            ),
            (
                "assets/js/_shared.ts",
                "export function shared(): string { return \"used by both\"; }\n",
            ),
            (
                "assets/js/_heavy.ts",
                "export function heavy(): string { return \"loaded on click\"; }\n",
            ),
            (
                "assets/js/_worker.ts",
                "postMessage(\"from the worker\");\n",
            ),
            ("assets/js/_settings.json", "{ \"name\": \"from json\" }\n"),
            ("assets/wasm/add.wasm", "\0asm\u{1}\0\0\0"),
        ],
    );
    let (assets, errors) = run(root, false);
    assert_eq!(errors, Vec::<String>::new());
    let main = text(&assets, "js/main.ts");
    let other = text(&assets, "js/other.ts");

    // Shared code is in one part both import, and preloaded.
    let shared: Vec<&str> = assets
        .parts
        .iter()
        .filter(|part| String::from_utf8_lossy(&part.data).contains("used by both"))
        .map(|part| part.path.as_str())
        .collect();
    assert_eq!(shared.len(), 1, "{:#?}", assets.parts);
    assert!(shared[0].starts_with("assets/chunks/"), "{shared:?}");
    assert!(!main.contains("used by both") && !other.contains("used by both"));
    let name = shared[0].rsplit('/').next().unwrap();
    assert!(main.contains(name) && other.contains(name), "{main}");
    assert_eq!(assets.preload["js/main.ts"], [shared[0]]);
    assert_eq!(assets.preload["js/other.ts"], [shared[0]]);

    // `import()`: a part of its own, not preloaded.
    let heavy = assets
        .parts
        .iter()
        .find(|part| String::from_utf8_lossy(&part.data).contains("loaded on click"))
        .unwrap();
    assert!(!main.contains("loaded on click"));
    assert!(main.contains("import(\"../chunks/"), "{main}");
    assert!(!assets.preload["js/main.ts"].contains(&heavy.path));

    // The worker is a script of its own, found by its published name.
    let worker = part(&assets, "assets/chunks/js/_worker.");
    assert_eq!(worker.len(), 1, "{:#?}", assets.parts);
    assert!(part_text(&assets, worker[0]).contains("from the worker"));
    let worker_name = worker[0].rsplit('/').next().unwrap();
    assert!(main.contains(worker_name), "{main}");
    assert!(!main.contains("_worker.ts"), "{main}");

    // JSON is put into the script; WebAssembly is published beside it.
    assert!(main.contains("from json"), "{main}");
    let wasm = part(&assets, "assets/chunks/add.");
    assert_eq!(wasm.len(), 1, "{:#?}", assets.parts);
    assert!(wasm[0].ends_with(".wasm"));
    assert!(main.contains(wasm[0].rsplit('/').next().unwrap()), "{main}");

    // Hashes as for every other asset: ten hexadecimal digits.
    let hash = assets
        .path("js/main.ts")
        .unwrap()
        .split('.')
        .nth(1)
        .unwrap();
    assert!(
        hash.len() == 10 && hash.chars().all(|c| c.is_ascii_hexdigit()),
        "{hash}"
    );
}

#[test]
fn missing_worker_is_an_error() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let root = dir.path();
    write(
        root,
        &[(
            "assets/js/main.ts",
            "new Worker(new URL(\"./_nowhere.ts\", import.meta.url));\n",
        )],
    );
    let (_, errors) = run(root, false);
    assert_eq!(errors.len(), 1, "{errors:#?}");
    assert!(errors[0].contains("./_nowhere.ts"), "{errors:#?}");
}

fn run_with(root: &Path, options: Options) -> (Assets, Vec<String>) {
    let (assets, errors) = process(
        root,
        &[PathBuf::from("themes/t/assets"), PathBuf::from("assets")],
        &Options {
            scripts_dir: PathBuf::from(".typeset/scripts"),
            online: true,
            ..options
        },
    );
    (assets, errors.iter().map(ToString::to_string).collect())
}

#[test]
fn the_sites_tsconfig_paths_and_tsx() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let root = dir.path();
    write(
        root,
        &[
            (
                "tsconfig.base.json",
                "{ \"compilerOptions\": { \"strict\": false } }\n",
            ),
            (
                "tsconfig.json",
                "{\n  // As an editor reads it: comments, trailing commas, extends.\n  \
                 \"extends\": \"./tsconfig.base.json\",\n  \"compilerOptions\": {\n    \
                 \"target\": \"es2015\",\n    \"jsx\": \"react-jsx\",\n    \
                 \"jsxImportSource\": \"@jsx\",\n    \"paths\": {\n      \
                 \"@/*\": [\"./assets/js/*\"],\n      \
                 \"@jsx/jsx-runtime\": [\"./themes/t/assets/js/_runtime.ts\"],\n    },\n    \
                 \"allowImportingTsExtensions\": true,\n    \"noEmit\": true,\n  },\n}\n",
            ),
            (
                "themes/t/assets/js/_runtime.ts",
                "export function jsx(tag: string, props: any): string { return `<${tag}>${props.children}</${tag}>`; }\n\
                 export const jsxs = jsx;\n\
                 export namespace JSX { export type Element = string; export interface IntrinsicElements { [tag: string]: any } }\n",
            ),
            (
                "assets/js/app.tsx",
                "import { power } from \"@/_maths\";\n\
                 function loose(x) { return x; }\n\
                 document.body.innerHTML = <p>{loose(power(2, 10))}</p>;\n",
            ),
            (
                "assets/js/_maths.ts",
                "export const power = (a: number, b: number) => a ** b;\n",
            ),
        ],
    );
    let (assets, errors) = run_with(root, Options::default());
    assert_eq!(errors, Vec::<String>::new());
    let path = assets.path("js/app.tsx").unwrap();
    assert!(
        path.starts_with("assets/js/app.") && path.ends_with(".js"),
        "{path}"
    );
    let code = text(&assets, "js/app.tsx");
    // `paths` found the files; the JSX runtime came through its shortcut;
    // `target` lowered `**` (ES2016) for ES2015.
    assert!(code.contains("Math.pow"), "{code}");
    assert!(code.contains("`<${tag}>"), "{code}");
    assert!(!code.contains("@jsx") && !code.contains("@/"), "{code}");
}

#[test]
fn jsx_left_for_another_tool_is_an_error() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let root = dir.path();
    write(
        root,
        &[
            (
                "tsconfig.json",
                "{ \"compilerOptions\": { \"jsx\": \"preserve\" } }",
            ),
            ("assets/js/main.ts", "export {};\n"),
        ],
    );
    let (_, errors) = run_with(root, Options::default());
    assert_eq!(errors.len(), 1, "{errors:#?}");
    assert!(
        errors[0].starts_with("tsconfig.json: `jsx`: \"preserve\""),
        "{errors:#?}"
    );
}

#[test]
fn a_broken_tsconfig_is_named() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let root = dir.path();
    write(
        root,
        &[
            (
                "tsconfig.json",
                "{ \"compilerOptions\": { \"target\": \"es1999\" } }",
            ),
            ("assets/js/main.ts", "export {};\n"),
        ],
    );
    let (_, errors) = run_with(root, Options::default());
    assert!(!errors.is_empty());
    assert!(
        errors.iter().all(|e| e.starts_with("tsconfig.json:1:"))
            && errors.iter().any(|e| e.contains("es2015")),
        "{errors:#?}"
    );
}

#[test]
fn import_meta_env_and_script_minify() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let root = dir.path();
    write(
        root,
        &[(
            "assets/js/main.ts",
            "const retries: number = import.meta.env.RETRIES;\n\
             if (import.meta.env.DEV) { console.log(\"only while developing\"); }\n\
             console.log(import.meta.env.API_URL, retries, import.meta.env.TYPESET_ENV);\n",
        )],
    );
    let env: std::collections::BTreeMap<String, serde_json::Value> = [
        ("API_URL", serde_json::json!("https://api.example.com")),
        ("RETRIES", serde_json::json!(3)),
        ("DEV", serde_json::json!(false)),
        ("TYPESET_ENV", serde_json::json!("production")),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_owned(), value))
    .collect();
    let (assets, errors) = run_with(
        root,
        Options {
            minify: true,
            scripts_minify: Some(false),
            scripts_env: env,
            ..Options::default()
        },
    );
    assert_eq!(errors, Vec::<String>::new());
    let code = text(&assets, "js/main.ts");
    assert!(code.contains("https://api.example.com"), "{code}");
    assert!(code.contains("\"production\""), "{code}");
    assert!(!code.contains("import.meta.env"), "{code}");
    assert!(!code.contains("only while developing"), "{code}");
    // Not minified, although the rest of the site is.
    assert!(code.contains('\n'), "{code}");
}

#[test]
fn npm_packages_from_node_modules() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let root = dir.path();
    write(
        root,
        &[
            (
                "node_modules/fake-confetti/package.json",
                "{ \"name\": \"fake-confetti\", \"version\": \"1.2.3\", \"license\": \"MIT\",\n\
                 \"exports\": { \".\": { \"types\": \"./index.d.ts\", \"browser\": \"./dist/browser.js\", \
                 \"default\": \"./dist/node.js\" } } }",
            ),
            (
                "node_modules/fake-confetti/index.d.ts",
                "declare function confetti(): string;\nexport = confetti;\n",
            ),
            (
                "node_modules/fake-confetti/dist/browser.js",
                "module.exports = function confetti() { return \"browser confetti\"; };\n\
                 if (process.env.NODE_ENV !== \"production\") { console.log(\"package development code\"); }\n",
            ),
            (
                "node_modules/fake-confetti/dist/node.js",
                "module.exports = function confetti() { return \"node confetti\"; };\n",
            ),
            (
                "node_modules/fake-confetti/LICENSE",
                "MIT License\n\nCopyright (c) Fake Confetti Authors\n",
            ),
            (
                "node_modules/untyped/package.json",
                "{ \"name\": \"untyped\", \"version\": \"0.1.0\", \"type\": \"module\", \"module\": \"./index.js\" }",
            ),
            (
                "node_modules/untyped/index.js",
                "export const twice = (n) => n * 2;\nexport const unused = () => \"tree-shaken\";\n",
            ),
            (
                "node_modules/@types/untyped/index.d.ts",
                "export declare function twice(n: number): number;\nexport declare function unused(): string;\n",
            ),
            (
                "assets/js/main.ts",
                "import confetti from \"fake-confetti\";\nimport { twice } from \"untyped\";\n\
                 const n: number = twice(21);\ndocument.title = confetti() + n;\n",
            ),
        ],
    );
    let (assets, errors) = run(root, false);
    assert_eq!(errors, Vec::<String>::new());
    let code = text(&assets, "js/main.ts");
    assert!(code.contains("browser confetti"), "{code}");
    assert!(!code.contains("node confetti"), "{code}");
    assert!(!code.contains("package development code"), "{code}");
    assert!(!code.contains("tree-shaken"), "{code}");
    let licenses = part_text(&assets, "assets/scripts-licenses.txt");
    assert!(
        licenses.contains("fake-confetti 1.2.3\nLicense: MIT"),
        "{licenses}"
    );
    assert!(
        licenses.contains("Copyright (c) Fake Confetti Authors"),
        "{licenses}"
    );
    assert!(
        licenses.contains("untyped 0.1.0\nLicense: not stated"),
        "{licenses}"
    );

    // A type error in the use of a package's types is found.
    write(
        root,
        &[(
            "assets/js/main.ts",
            "import { twice } from \"untyped\";\ntwice(\"no\");\n",
        )],
    );
    let (_, errors) = run(root, false);
    assert_eq!(errors.len(), 1, "{errors:#?}");
    assert!(
        errors[0].starts_with("assets/js/main.ts:2:7:"),
        "{errors:#?}"
    );
}

/// The inline source map of a script, decoded.
fn source_map(code: &str) -> oxc_sourcemap::SourceMap<'static> {
    use base64::Engine;
    let (_, data) = code
        .rsplit_once("//# sourceMappingURL=data:application/json;charset=utf-8;base64,")
        .expect("an inline source map");
    let json = base64::engine::general_purpose::STANDARD
        .decode(data.trim())
        .unwrap();
    oxc_sourcemap::SourceMap::from_json_string(std::str::from_utf8(&json).unwrap())
        .unwrap()
        .into_owned()
}

/// Where the first occurrence of `needle` in `code` comes from: source
/// and line (from 1).
fn origin(map: &oxc_sourcemap::SourceMap<'_>, code: &str, needle: &str) -> (String, u32) {
    let at = code
        .find(needle)
        .unwrap_or_else(|| panic!("{needle} in {code}"));
    let line = code[..at].matches('\n').count() as u32;
    let column = (at - code[..at].rfind('\n').map_or(0, |i| i + 1)) as u32;
    let table = map.generate_lookup_table();
    let token = map.lookup_token(&table, line, column).unwrap();
    let source = map
        .get_source(token.get_source_id().unwrap())
        .unwrap()
        .to_string();
    (source, token.get_src_line() + 1)
}

#[test]
fn source_maps_lead_to_the_typescript() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let root = dir.path();
    write(
        root,
        &[
            (
                "assets/js/main.ts",
                "import { shout } from \"./_lib.ts\";\n\
                 \n\
                 interface Point { x: number }\n\
                 const p: Point = { x: 1 };\n\
                 console.log(\"main says\", shout(String(p.x)));\n\
                 new Worker(new URL(\"./_work.ts\", import.meta.url), { type: \"module\" });\n",
            ),
            (
                "themes/t/assets/js/_lib.ts",
                "type Text = string;\n\
                 export function shout(text: Text): Text {\n  \
                   return text.toUpperCase() + \"lib says\";\n\
                 }\n",
            ),
            (
                "assets/js/_work.ts",
                "const n: number = 2;\nconsole.log(\"worker says\", n);\n",
            ),
        ],
    );
    for minify in [false, true] {
        let (assets, errors) = run_with(
            root,
            Options {
                minify,
                scripts_source_maps: true,
                ..Options::default()
            },
        );
        assert!(errors.is_empty(), "{errors:#?}");
        let code = text(&assets, "js/main.ts");
        let map = source_map(&code);
        assert_eq!(
            origin(&map, &code, "main says"),
            ("/assets/js/main.ts".into(), 5),
            "minify: {minify}"
        );
        // A theme's file is named where it is.
        assert_eq!(
            origin(&map, &code, "lib says"),
            ("/themes/t/assets/js/_lib.ts".into(), 3),
            "minify: {minify}"
        );
        // The TypeScript itself is in the map.
        let sources: Vec<String> = map
            .get_source_contents()
            .flatten()
            .map(|text| text.to_string())
            .collect();
        assert!(
            sources.iter().any(|text| text.contains("interface Point")),
            "{sources:#?}"
        );

        let worker = assets
            .parts
            .iter()
            .find(|part| part.path.contains("_work."))
            .expect("the worker");
        let worker = std::str::from_utf8(&worker.data).unwrap();
        assert_eq!(
            origin(&source_map(worker), worker, "worker says"),
            ("/assets/js/_work.ts".into(), 2)
        );
    }

    // Without them, no map.
    let (assets, _) = run(root, false);
    assert!(!text(&assets, "js/main.ts").contains("sourceMappingURL"));
}

/// The same inputs are not compiled again (`typeset dev` rebuilding after a
/// page changed); a changed script, setting or lockfile is.
#[test]
fn unchanged_scripts_are_not_compiled_again() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let root = dir.path();
    write(root, &[("assets/js/main.ts", "console.log(\"one\");\n")]);
    let (assets, errors) = run(root, false);
    assert!(errors.is_empty(), "{errors:#?}");
    let first = text(&assets, "js/main.ts");

    // Compiling empties the working folder; a hit leaves it alone.
    let marker = root.join(".typeset/scripts/out/marker");
    let again = |minify: bool| {
        fs::write(&marker, "").unwrap();
        let (assets, errors) = run(root, minify);
        assert!(errors.is_empty(), "{errors:#?}");
        (text(&assets, "js/main.ts"), !marker.exists())
    };
    assert_eq!(again(false), (first.clone(), false));
    let (minified, compiled) = again(true);
    assert!(
        compiled && minified != first,
        "{compiled} {minified:?} {first:?}"
    );
    assert_eq!(again(true), (minified, false));

    write(root, &[("assets/js/main.ts", "console.log(\"two\");\n")]);
    let (code, compiled) = again(true);
    assert!(compiled && code.contains("two"), "{code}");
    write(root, &[("package-lock.json", "{}")]);
    assert!(again(true).1);
    assert!(!again(true).1);
}

/// `scripts_integrity`: the SRI value of every published script and part.
#[test]
fn integrity_of_scripts_and_parts() {
    use base64::Engine;
    use sha2::{Digest, Sha384};
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let root = dir.path();
    write(
        root,
        &[
            (
                "assets/js/a.ts",
                "import { s } from \"./_s.ts\";\nconsole.log(\"a\", s);\n",
            ),
            (
                "assets/js/b.ts",
                "import { s } from \"./_s.ts\";\nconsole.log(\"b\", s);\n",
            ),
            ("assets/js/_s.ts", "export const s: string = \"shared\";\n"),
            ("assets/css/style.css", "p { color: red }"),
        ],
    );
    let (assets, errors) = run_with(
        root,
        Options {
            scripts_integrity: true,
            ..Options::default()
        },
    );
    assert!(errors.is_empty(), "{errors:#?}");
    let expected = |data: &[u8]| {
        format!(
            "sha384-{}",
            base64::engine::general_purpose::STANDARD.encode(Sha384::digest(data))
        )
    };
    let scripts: Vec<&typeset_assets::Published> = ["js/a.ts", "js/b.ts"]
        .iter()
        .map(|logical| &assets.files[*logical])
        .chain(&assets.parts)
        .collect();
    assert_eq!(scripts.len(), 3, "two entries and their shared part");
    for file in scripts {
        assert_eq!(
            assets.integrity[&file.path],
            expected(&file.data),
            "{}",
            file.path
        );
    }
    // Only scripts.
    assert_eq!(assets.integrity.len(), 3);

    let (assets, _) = run(root, false);
    assert!(assets.integrity.is_empty());
}

/// The same sources give the same files, byte for byte, wherever the site
/// is and however often it is built: parts, workers, JSON, WebAssembly,
/// npm packages and their licenses.
#[test]
fn the_same_sources_give_the_same_files() {
    let files: &[(&str, &str)] = &[
        (
            "assets/js/main.ts",
            "import { shared } from \"./_shared.ts\";\n\
             import settings from \"./_settings.json\";\n\
             import { id } from \"pkg\";\n\
             const worker = new Worker(new URL(\"./_worker.ts\", import.meta.url), { type: \"module\" });\n\
             const wasm = new URL(\"../wasm/add.wasm\", import.meta.url);\n\
             document.title = shared() + settings.name + worker + wasm + id;\n\
             document.onclick = async () => (await import(\"./_heavy.ts\")).heavy();\n",
        ),
        (
            "assets/js/other.ts",
            "import { shared } from \"./_shared\";\nconsole.log(shared());\n",
        ),
        (
            "assets/js/_shared.ts",
            "export function shared(): string { return \"used by both\"; }\n",
        ),
        (
            "assets/js/_heavy.ts",
            "export function heavy(): string { return \"loaded on click\"; }\n",
        ),
        (
            "assets/js/_worker.ts",
            "postMessage(\"from the worker\");\n",
        ),
        ("assets/js/_settings.json", "{ \"name\": \"from json\" }\n"),
        ("assets/wasm/add.wasm", "\0asm\u{1}\0\0\0"),
        (
            "node_modules/pkg/package.json",
            "{ \"name\": \"pkg\", \"version\": \"1.0.0\", \"license\": \"MIT\", \"main\": \"index.js\", \"types\": \"index.d.ts\" }",
        ),
        (
            "node_modules/pkg/index.js",
            "export const id = \"pkg@1.0.0\";\n",
        ),
        (
            "node_modules/pkg/index.d.ts",
            "export declare const id: string;\n",
        ),
        ("node_modules/pkg/LICENSE", "MIT License, pkg\n"),
    ];
    let build = |root: &Path| {
        write(root, files);
        let (assets, errors) = run(root, true);
        assert!(errors.is_empty(), "{errors:#?}");
        let mut out: Vec<(String, Vec<u8>)> = assets
            .files
            .values()
            .chain(&assets.parts)
            .map(|file| (file.path.clone(), file.data.to_vec()))
            .collect();
        out.sort();
        out
    };
    let one = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let two = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let first = build(one.path());
    assert!(
        first
            .iter()
            .any(|(path, _)| path == "scripts-licenses.txt"
                || path.ends_with("scripts-licenses.txt"))
    );
    assert_eq!(first, build(&two.path().join("elsewhere")));
    // Again in the same place, from scratch.
    fs::remove_dir_all(one.path().join(".typeset")).unwrap();
    assert_eq!(first, build(one.path()));
}

/// Compiled scripts are kept in `scripts_cache` between runs: another run
/// (here: another working folder, as after a restart) takes them from
/// there; only the latest result is kept.
#[test]
fn compiled_scripts_are_kept_on_disk() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let root = dir.path();
    write(
        root,
        &[
            (
                "assets/js/main.ts",
                "import { s } from \"./_s.ts\";\nconsole.log(s);\n",
            ),
            (
                "assets/js/other.ts",
                "import { s } from \"./_s.ts\";\nconsole.log(s, 2);\n",
            ),
            ("assets/js/_s.ts", "export const s: string = \"kept\";\n"),
        ],
    );
    let run_in = |work: &str| {
        let (assets, errors) = process(
            root,
            &[PathBuf::from("assets")],
            &Options {
                scripts_dir: PathBuf::from(work),
                scripts_cache: Some(PathBuf::from(".typeset/cache/scripts")),
                online: true,
                ..Options::default()
            },
        );
        assert!(errors.is_empty(), "{errors:#?}");
        let mut files: Vec<(String, Vec<u8>)> = assets
            .files
            .values()
            .chain(&assets.parts)
            .map(|file| (file.path.clone(), file.data.to_vec()))
            .collect();
        files.sort();
        (files, assets.preload)
    };
    let first = run_in(".typeset/one");
    assert!(root.join(".typeset/one/out").is_dir());
    let cached = || {
        fs::read_dir(root.join(".typeset/cache/scripts"))
            .unwrap()
            .count()
    };
    assert_eq!(cached(), 1);

    // From the disk: nothing compiled, the same result; editors still get
    // the types.
    assert_eq!(run_in(".typeset/two"), first);
    assert!(!root.join(".typeset/two/out").exists());
    assert!(root.join(".typeset/two/env.d.ts").is_file());

    // A damaged file is compiled again.
    let file = fs::read_dir(root.join(".typeset/cache/scripts"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    fs::write(&file, "{").unwrap();
    assert_eq!(run_in(".typeset/three"), first);
    assert!(root.join(".typeset/three/out").is_dir());

    // Other inputs replace the kept result.
    write(
        root,
        &[("assets/js/_s.ts", "export const s: string = \"new\";\n")],
    );
    assert_ne!(run_in(".typeset/four"), first);
    assert_eq!(cached(), 1);
}

/// A site that cannot be written to (a read-only mount, as in the Docker
/// image's test) still gets its scripts: TypeScript works in the user's
/// cache instead of `.typeset/scripts`, and still finds `node_modules/`.
#[cfg(unix)]
#[test]
fn a_read_only_site_is_compiled_elsewhere() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let root = dir.path();
    write(
        root,
        &[
            (
                "node_modules/untyped/package.json",
                "{ \"name\": \"untyped\", \"version\": \"0.1.0\", \"type\": \"module\", \"module\": \"./index.js\" }",
            ),
            (
                "node_modules/untyped/index.js",
                "export const twice = (n) => n * 2;\n",
            ),
            (
                "node_modules/@types/untyped/index.d.ts",
                "export declare function twice(n: number): number;\n",
            ),
            (
                "assets/js/main.ts",
                "import { twice } from \"untyped\";\nconst n: number = twice(21);\ndocument.title = `read-only ${n}`;\n",
            ),
        ],
    );
    let mode = |path: &Path, mode: u32| {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    };
    mode(root, 0o555);
    let (assets, errors) = run(root, false);
    mode(root, 0o755);
    assert_eq!(errors, Vec::<String>::new());
    let code = text(&assets, "js/main.ts");
    assert!(code.contains("read-only"), "{code}");
    assert!(code.contains("n * 2"), "{code}");
    assert!(!root.join(".typeset").exists());
}
