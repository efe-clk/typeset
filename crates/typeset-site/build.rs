//! Puts the themes typeset comes with into the binary: lists their files
//! in `$OUT_DIR/builtin_themes.rs`, for `src/builtin_themes.rs`. The themes
//! are those of the example site, which shows and tests them.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

const THEMES: [&str; 2] = ["default", "docs"];

fn main() {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap())
        .join("../../examples/showcase/themes");
    let mut code = String::from("&[\n");
    for theme in THEMES {
        let dir = root.join(theme);
        println!("cargo:rerun-if-changed={}", dir.display());
        let mut files = Vec::new();
        collect(&dir, "", &mut files);
        files.sort();
        writeln!(code, "({theme:?}, &[").unwrap();
        for file in files {
            let path = dir.join(&file).canonicalize().unwrap();
            writeln!(code, "({file:?}, include_bytes!({path:?}).as_slice()),").unwrap();
        }
        code.push_str("]),\n");
    }
    code.push(']');
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("builtin_themes.rs");
    fs::write(out, code).unwrap();
}

/// The files below `dir`, `/`-separated, without hidden ones.
fn collect(dir: &Path, prefix: &str, files: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().into_string().unwrap();
        if name.starts_with('.') {
            continue;
        }
        let path = format!("{prefix}{name}");
        if entry.file_type().unwrap().is_dir() {
            collect(&entry.path(), &format!("{path}/"), files);
        } else {
            files.push(path);
        }
    }
}
