//! Random input tests (11.2) for what the assets read: damaged and random
//! stylesheets, `tsconfig.json`s, TypeScript sources and npm files. Each
//! must end in a result or an error, never in a crash, and the same input
//! must give the same result.
//!
//! The TypeScript cases run `tsc`, so they get an eighth of the cases.
//! `PROPTEST_CASES=2000 cargo test -p typeset-assets --test random` runs more.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use proptest::prelude::*;
use proptest::sample::Index;
use typeset_assets::npm::Npm;
use typeset_assets::{Options, TypeCheck, process};

/// A new, empty folder for one case.
fn case_dir() -> tempfile::TempDir {
    tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap()
}

fn write(root: &Path, files: &[(String, String)]) {
    for (path, text) in files {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
}

/// One edit: a cut, a doubled piece, or a token put in.
type Edit = (usize, Index, usize, &'static str);

fn edits(tokens: &'static [&'static str]) -> impl Strategy<Value = Vec<Edit>> {
    let edit = (
        0..3usize,
        any::<Index>(),
        0..30usize,
        prop::sample::select(tokens),
    );
    prop::collection::vec(edit, 1..4)
}

fn damage(text: &str, edits: &[Edit]) -> String {
    let mut chars: Vec<char> = text.chars().collect();
    for &(kind, at, len, token) in edits {
        let at = at.index(chars.len() + 1);
        let end = (at + len).min(chars.len());
        match kind {
            0 => {
                chars.drain(at..end);
            }
            1 => {
                let piece: Vec<char> = chars[at..end].to_vec();
                chars.splice(at..at, piece);
            }
            _ => {
                chars.splice(at..at, token.chars());
            }
        }
    }
    chars.into_iter().collect()
}

/// What processing the assets of `root` gave: every published file and
/// every problem.
type Outcome = (BTreeMap<String, Vec<u8>>, Vec<String>);

fn run(root: &Path, type_check: TypeCheck) -> Outcome {
    let (assets, errors) = process(
        root,
        &[PathBuf::from("assets")],
        &Options {
            minify: true,
            scripts_dir: PathBuf::from(".typeset/scripts"),
            // Only for the first download of TypeScript.
            online: true,
            type_check,
            scripts_env: [
                ("DEV".to_owned(), false.into()),
                ("BASE_URL".to_owned(), "/".into()),
            ]
            .into(),
            ..Options::default()
        },
    );
    let mut files: BTreeMap<String, Vec<u8>> = assets
        .files
        .into_values()
        .map(|file| (file.path, file.data.to_vec()))
        .collect();
    files.extend(
        assets
            .parts
            .into_iter()
            .map(|file| (file.path, file.data.to_vec())),
    );
    let mut problems: Vec<String> = errors.iter().map(ToString::to_string).collect();
    problems.extend(assets.warnings.iter().map(|w| format!("warning: {w}")));
    (files, problems)
}

/// Processes `root` twice: no crash, the same result.
fn check(root: &Path, type_check: TypeCheck, what: &str) -> Result<(), TestCaseError> {
    let first = run(root, type_check);
    for problem in &first.1 {
        prop_assert!(
            !problem.contains("typeset crashed"),
            "{problem}\n--- {what}"
        );
    }
    let second = run(root, type_check);
    prop_assert!(first == second, "two runs differ\n--- {what}");
    Ok(())
}

/// The showcase theme's stylesheets (`main.css` imports the rest).
fn stylesheets() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/showcase/themes/default/assets/css");
    let mut files: Vec<(String, String)> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            (
                format!("assets/css/{}", entry.file_name().to_string_lossy()),
                fs::read_to_string(entry.path()).unwrap(),
            )
        })
        .collect();
    files.sort();
    files
}

const CSS_TOKENS: &[&str] = &[
    "{",
    "}",
    ";",
    ":",
    "\"",
    "'",
    "(",
    ")",
    "/*",
    "*/",
    "\\",
    "\n",
    "@import \"_base.css\";",
    "@import \"missing.css\";",
    "@import \"main.css\";",
    "url(",
    "url(../x.png)",
    "url(\"",
    "@media (",
    "@layer",
    "@supports",
    "@font-face {",
    "@keyframes",
    "var(--",
    "calc(",
    "!important",
    "&",
    ">",
    "~",
    "+",
    ",",
    "::",
    "#",
    ".",
    "[",
    "]",
    "é",
    "\u{0}",
    "0",
    "-1e999",
    "1e309px",
    "@container",
    ":is(",
    ":has(",
];

fn showcase_script() -> String {
    fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/showcase/assets/js/grafik.ts"),
    )
    .unwrap()
}

fn showcase_tsconfig() -> String {
    fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/showcase/tsconfig.json"),
    )
    .unwrap()
}

/// A helper module for the showcase script.
const DOM: &str = "export function el(tag: string, attrs: Record<string, string>, ...children: (Node | string)[]): HTMLElement {\n  const node = document.createElement(tag);\n  for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, v);\n  node.append(...children);\n  return node;\n}\n";

const TSCONFIG_TOKENS: &[&str] = &[
    "{",
    "}",
    "[",
    "]",
    "\"",
    ",",
    ":",
    "//",
    "/*",
    "*/",
    "\n",
    "null",
    "true",
    "0",
    "\"extends\": \"./other.json\",",
    "\"extends\": \"./tsconfig.json\",",
    "\"paths\": { \"@/*\": [\"./assets/*\"] },",
    "\"jsx\": \"react-jsx\",",
    "\"jsxImportSource\": \"preact\",",
    "\"target\": \"es5\",",
    "\"target\": \"nope\",",
    "\"baseUrl\": \"..\",",
    "\"outDir\": \"/\",",
    "\"module\": \"commonjs\",",
    "\"compilerOptions\": {},",
    "é",
];

const TS_TOKENS: &[&str] = &[
    "{",
    "}",
    "(",
    ")",
    "[",
    "]",
    ";",
    "\"",
    "'",
    "`",
    "${",
    "/*",
    "*/",
    "//",
    "\n",
    "<",
    ">",
    "=>",
    "import ",
    "export ",
    "from \"./missing\";",
    "from \"typeset\";",
    "await ",
    "async ",
    "type ",
    "as any",
    "!",
    "?.",
    "??",
    "#x",
    "@dec ",
    "enum E { A }",
    "é",
    "\u{feff}",
    "\\u{",
    "import(\"./_dom\")",
    "new Worker(new URL(\"./_dom.ts\", import.meta.url))",
    "import.meta.env.NOPE",
    "<div>",
    "</div>",
];

/// Lines a random script is made of: the features the bundler handles
/// (imports, dynamic imports, workers, JSON, files by URL, cycles) …
const TS_LINES: &[&str] = &[
    "import { el } from \"./_dom\";",
    "import { el } from \"./_dom.ts\";",
    "import { data } from \"typeset\";",
    "import settings from \"./settings.json\";",
    "import * as self from \"./main\";",
    "export * from \"./second\";",
    "export const shared = 1;",
    "const n: number = 1;",
    "let s = `${1 + 1}`;",
    "document.title = String(import.meta.env.DEV);",
    "document.body.append(el(\"p\", {}, \"hi\"));",
    "import(\"./_dom\").then((m) => m.el(\"b\", {}));",
    "new Worker(new URL(\"./_worker.ts\", import.meta.url), { type: \"module\" });",
    "const wasm = new URL(\"./tiny.wasm\", import.meta.url);",
    "const big = 123456789012345678901234567890n;",
    "class A { #x = 1; static { this.prototype; } get x() { return this.#x; } }",
    "function f<T extends keyof HTMLElementTagNameMap>(t: T) { return document.createElement(t); }",
    "enum Colour { Red, Green = \"g\" }",
    "namespace N { export const x = 1; }",
    "label: for (;;) { break label; }",
    "const deep = ((((((((((((((((((((1))))))))))))))))))));",
    "const re = /(?<y>\\d{4})-\\k<y>/v;",
    "const ü = \"ünicode\";",
];

/// … and lines with an error each.
const TS_BAD_LINES: &[&str] = &[
    "import { nothing } from \"./_dom\";",
    "import missing from \"./missing\";",
    "import confetti from \"canvas-confetti\";",
    "const n: number = \"one\";",
    "if (",
    "}",
    "const = ;",
    "/* unterminated",
    "\"unterminated",
    "<p>jsx in a .ts file</p>;",
    "@Decorated class B {}",
    "export default 1; export default 2;",
];

fn random_script() -> impl Strategy<Value = String> {
    let line = prop_oneof![
        12 => prop::sample::select(TS_LINES),
        1 => prop::sample::select(TS_BAD_LINES),
    ];
    prop::collection::vec(line, 1..8).prop_map(|lines| lines.join("\n"))
}

/// A site's `package.json` and `package-lock.json`, with nested packages.
const MANIFEST: &str = r#"{
  "name": "site",
  "private": true,
  "dependencies": { "a": "^1.0.0", "@s/b": "2.x" },
  "devDependencies": { "d": "~3.1.0" }
}
"#;

const LOCKFILE: &str = r#"{
  "name": "site",
  "lockfileVersion": 3,
  "requires": true,
  "packages": {
    "": {
      "name": "site",
      "dependencies": { "a": "^1.0.0", "@s/b": "2.x" },
      "devDependencies": { "d": "~3.1.0" }
    },
    "node_modules/a": {
      "version": "1.2.3",
      "resolved": "https://registry.npmjs.org/a/-/a-1.2.3.tgz",
      "integrity": "sha512-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA==",
      "dependencies": { "c": "^1.0.0" }
    },
    "node_modules/a/node_modules/c": {
      "version": "1.0.0",
      "resolved": "https://registry.npmjs.org/c/-/c-1.0.0.tgz",
      "integrity": "sha1-AAAAAAAAAAAAAAAAAAAAAAAAAAA="
    },
    "node_modules/@s/b": {
      "version": "2.0.0",
      "resolved": "https://registry.npmjs.org/@s/b/-/b-2.0.0.tgz",
      "integrity": "sha512-BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB==",
      "os": ["linux", "!win32"],
      "cpu": ["x64", "arm64"],
      "optional": true
    },
    "node_modules/d": {
      "version": "3.1.4",
      "resolved": "https://registry.npmjs.org/d/-/d-3.1.4.tgz",
      "integrity": "sha512-DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD==",
      "dev": true,
      "bin": { "d": "bin/d.js" }
    }
  }
}
"#;

const JSON_TOKENS: &[&str] = &[
    "{",
    "}",
    "[",
    "]",
    "\"",
    ",",
    ":",
    "\n",
    "null",
    "true",
    "0",
    "-1",
    "1e999",
    "\"\"",
    "\"../\"",
    "\"node_modules/../../x\"",
    "\"/etc\"",
    "\"*\"",
    "\"latest\"",
    "\"file:..\"",
    "\"git+https://x\"",
    "\"workspace:*\"",
    "\"lockfileVersion\": 1,",
    "\"lockfileVersion\": 9,",
    "\"link\": true,",
    "\"version\": \"x.y.z\",",
    "\"integrity\": \"md5-x\",",
    "é",
];

fn cases(divisor: u32) -> ProptestConfig {
    let config = ProptestConfig::default();
    ProptestConfig {
        cases: (config.cases / divisor).max(4),
        ..config
    }
}

proptest! {
    #[test]
    fn damaged_stylesheets(which in any::<Index>(), edits in edits(CSS_TOKENS)) {
        let dir = case_dir();
        let mut files = stylesheets();
        let i = which.index(files.len());
        files[i].1 = damage(&files[i].1, &edits);
        write(dir.path(), &files);
        check(dir.path(), TypeCheck::Errors, &format!("{}:\n{}", files[i].0, files[i].1))?;
    }

    #[test]
    fn damaged_lockfiles(lock in any::<bool>(), edits in edits(JSON_TOKENS)) {
        let dir = case_dir();
        let (manifest, lockfile) = if lock {
            (MANIFEST.to_owned(), damage(LOCKFILE, &edits))
        } else {
            (damage(MANIFEST, &edits), LOCKFILE.to_owned())
        };
        write(
            dir.path(),
            &[
                ("package.json".into(), manifest.clone()),
                ("package-lock.json".into(), lockfile.clone()),
            ],
        );
        let npm = Npm {
            root: dir.path().to_owned(),
            online: false,
            cache: Some(dir.path().join("cache")),
        };
        let first = npm.prepare();
        let second = npm.prepare();
        prop_assert!(
            first == second,
            "two runs differ: {first:?} {second:?}\n--- {manifest}\n--- {lockfile}"
        );
    }
}

proptest! {
    #![proptest_config(cases(8))]

    #[test]
    fn damaged_tsconfigs(edits in edits(TSCONFIG_TOKENS)) {
        let dir = case_dir();
        let tsconfig = damage(&showcase_tsconfig(), &edits);
        write(
            dir.path(),
            &[
                ("tsconfig.json".into(), tsconfig.clone()),
                ("other.json".into(), "{ \"compilerOptions\": { \"strict\": false } }".into()),
                ("assets/js/main.ts".into(), "import { el } from \"./_dom\";\ndocument.body.append(el(\"p\", {}, \"hi\"));\n".into()),
                ("assets/js/_dom.ts".into(), DOM.into()),
            ],
        );
        check(dir.path(), TypeCheck::Errors, &tsconfig)?;
    }

    #[test]
    fn damaged_scripts(edits in edits(TS_TOKENS), checked in any::<bool>()) {
        let dir = case_dir();
        let script = damage(&showcase_script(), &edits);
        write(
            dir.path(),
            &[
                ("assets/js/grafik.ts".into(), script.clone()),
                ("assets/js/_dom.ts".into(), DOM.into()),
            ],
        );
        let type_check = if checked { TypeCheck::Errors } else { TypeCheck::Off };
        check(dir.path(), type_check, &script)?;
    }

    #[test]
    fn random_scripts(main in random_script(), other in random_script(), checked in any::<bool>()) {
        let dir = case_dir();
        write(
            dir.path(),
            &[
                ("assets/js/main.ts".into(), main.clone()),
                ("assets/js/second.ts".into(), other.clone()),
                ("assets/js/_dom.ts".into(), DOM.into()),
                ("assets/js/_worker.ts".into(), "self.postMessage(1);\n".into()),
                ("assets/js/settings.json".into(), "{ \"a\": [1, 2] }".into()),
                ("assets/js/tiny.wasm".into(), "\0asm\u{1}\0\0\0".into()),
            ],
        );
        let type_check = if checked { TypeCheck::Errors } else { TypeCheck::Off };
        check(dir.path(), type_check, &format!("main.ts:\n{main}\n--- second.ts:\n{other}"))?;
    }
}
