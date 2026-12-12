//! The compiled interface (`bundle/`) is what typeset's own asset pipeline
//! makes of its sources (`ui/`). It is in git, so that building typeset needs
//! neither TypeScript nor npm packages. After changing `ui/`:
//!
//! ```sh
//! UPDATE_BUNDLE=1 cargo test -p typeset-admin --test bundle
//! ```
//!
//! The first run downloads TypeScript and the npm packages into the user's
//! cache.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use typeset_assets::{Options, process};

#[test]
fn the_bundle_is_current() {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let options = Options {
        minify: true,
        scripts_dir: ".typeset/scripts".into(),
        online: true,
        ..Options::default()
    };
    let (assets, errors) = process(&crate_dir.join("ui"), &[PathBuf::from("assets")], &options);
    let errors: Vec<String> = errors
        .iter()
        .chain(&assets.warnings)
        .map(ToString::to_string)
        .collect();
    assert_eq!(errors, Vec::<String>::new());
    let made: BTreeMap<&str, &[u8]> = assets
        .files
        .values()
        .chain(&assets.parts)
        .map(|file| (file.path.as_str(), &*file.data))
        .collect();

    // The licenses also go into the released archives.
    let licenses = std::str::from_utf8(made["assets/scripts-licenses.txt"]).unwrap();
    let (_, licenses) = licenses.split_once('\n').unwrap();
    let licenses = format!(
        "The admin panel of typeset (`typeset admin`) contains code of these npm packages, \
         under these licenses.\n{licenses}"
    );
    let licenses_file = crate_dir.join("../../licenses/ADMIN.txt");

    let bundle = crate_dir.join("bundle");
    if std::env::var_os("UPDATE_BUNDLE").is_some() {
        fs::write(licenses_file, licenses).unwrap();
        fs::remove_dir_all(&bundle).unwrap();
        for (path, data) in &made {
            let path = bundle.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, data).unwrap();
        }
        return;
    }
    let mut there = BTreeMap::new();
    collect(&bundle, "", &mut there);
    // A name has the hash of the contents.
    let names: Vec<&str> = there.keys().map(String::as_str).collect();
    let current = names == made.keys().copied().collect::<Vec<_>>()
        && there.iter().all(|(path, data)| made[path.as_str()] == data)
        && fs::read_to_string(licenses_file).is_ok_and(|there| there == licenses);
    assert!(
        current,
        "`bundle/` is older than `ui/`; run `UPDATE_BUNDLE=1 cargo test -p typeset-admin --test bundle`"
    );
}

/// The files below `dir`, by `/`-separated path.
fn collect(dir: &Path, prefix: &str, files: &mut BTreeMap<String, Vec<u8>>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = format!("{prefix}{}", entry.file_name().to_str().unwrap());
        if entry.file_type().unwrap().is_dir() {
            collect(&entry.path(), &format!("{path}/"), files);
        } else {
            files.insert(path, fs::read(entry.path()).unwrap());
        }
    }
}
