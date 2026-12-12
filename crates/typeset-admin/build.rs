//! Puts the compiled interface (`bundle/`) into the binary: lists its files
//! in `$OUT_DIR/bundle.rs`, in path order, for `src/ui.rs`.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

fn main() {
    let bundle = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("bundle");
    println!("cargo:rerun-if-changed={}", bundle.display());
    let mut files = Vec::new();
    collect(&bundle, "", &mut files);
    files.sort();
    let mut code = String::from("&[\n");
    for file in files {
        let path = bundle.join(&file);
        writeln!(code, "({file:?}, include_bytes!({path:?}).as_slice()),").unwrap();
    }
    code.push(']');
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("bundle.rs");
    fs::write(out, code).unwrap();
}

/// The files below `dir`, `/`-separated.
fn collect(dir: &Path, prefix: &str, files: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().into_string().unwrap();
        if entry.file_type().unwrap().is_dir() {
            collect(&entry.path(), &format!("{prefix}{name}/"), files);
        } else {
            files.push(format!("{prefix}{name}"));
        }
    }
}
