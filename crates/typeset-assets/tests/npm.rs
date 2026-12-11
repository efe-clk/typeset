//! Installing npm packages without Node.js, from a registry served here.

use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::{Value, json};
use sha2::{Digest, Sha512};
use typeset_assets::npm::Npm;
use typeset_assets::{Options, process};

/// A registry on 127.0.0.1: path → body.
struct Registry {
    url: String,
    files: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    tarballs_served: Arc<AtomicUsize>,
}

impl Registry {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let files: Arc<Mutex<HashMap<String, Vec<u8>>>> = Arc::default();
        let tarballs_served = Arc::new(AtomicUsize::new(0));
        let (shared, served) = (files.clone(), tarballs_served.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut line = String::new();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                reader.read_line(&mut line).unwrap();
                // The rest of the request's head.
                let mut header = String::new();
                while reader.read_line(&mut header).unwrap() > 2 {
                    header.clear();
                }
                let path = line.split(' ').nth(1).unwrap_or("/").to_owned();
                if path.ends_with(".tgz") {
                    served.fetch_add(1, Ordering::SeqCst);
                }
                let body = shared.lock().unwrap().get(&path).cloned();
                let response = match body {
                    Some(body) => {
                        let mut head = format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        )
                        .into_bytes();
                        head.extend(body);
                        head
                    }
                    None => {
                        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                            .to_vec()
                    }
                };
                let _ = stream.write_all(&response);
            }
        });
        Self {
            url,
            files,
            tarballs_served,
        }
    }

    /// Publishes the versions of a package: (version, manifest fields).
    fn publish(&self, name: &str, versions: &[(&str, Value)]) {
        let mut documents = serde_json::Map::new();
        let mut latest = "";
        for (version, fields) in versions {
            let mut manifest = json!({ "name": name, "version": version });
            for (key, value) in fields.as_object().unwrap() {
                manifest[key] = value.clone();
            }
            let tarball = tarball(&[
                ("package/package.json", manifest.to_string()),
                (
                    "package/index.js",
                    format!("export const id = \"{name}@{version}\";\n"),
                ),
                ("package/LICENSE", format!("License of {name}\n")),
            ]);
            let file = format!(
                "/{name}/-/{}-{version}.tgz",
                name.rsplit('/').next().unwrap()
            );
            let integrity = format!("sha512-{}", BASE64.encode(Sha512::digest(&tarball)));
            manifest["dist"] =
                json!({ "tarball": format!("{}{file}", self.url), "integrity": integrity });
            documents.insert((*version).to_owned(), manifest);
            self.files.lock().unwrap().insert(file, tarball);
            latest = version;
        }
        let packument =
            json!({ "name": name, "dist-tags": { "latest": latest }, "versions": documents });
        self.files.lock().unwrap().insert(
            format!("/{}", name.replace('/', "%2f")),
            packument.to_string().into_bytes(),
        );
    }
}

fn tarball(files: &[(&str, String)]) -> Vec<u8> {
    let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(
        Vec::new(),
        flate2::Compression::fast(),
    ));
    for (path, text) in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(text.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(&mut header, path, text.as_bytes())
            .unwrap();
    }
    builder.into_inner().unwrap().finish().unwrap()
}

struct Site {
    _dir: tempfile::TempDir,
    root: PathBuf,
    cache: PathBuf,
}

impl Site {
    fn new(registry: &Registry, manifest: Value) -> Self {
        let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let root = dir.path().join("site");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join(".npmrc"), format!("registry={}/\n", registry.url)).unwrap();
        fs::write(root.join("package.json"), manifest.to_string()).unwrap();
        let cache = dir.path().join("cache");
        Self {
            _dir: dir,
            root,
            cache,
        }
    }

    fn npm(&self, online: bool) -> Npm {
        Npm {
            root: self.root.clone(),
            online,
            cache: Some(self.cache.clone()),
        }
    }

    fn version(&self, path: &str) -> Option<String> {
        let data = fs::read(self.root.join(path).join("package.json")).ok()?;
        let manifest: Value = serde_json::from_slice(&data).unwrap();
        Some(manifest["version"].as_str()?.to_owned())
    }

    fn json(&self, path: &str) -> Value {
        serde_json::from_slice(&fs::read(self.root.join(path)).unwrap()).unwrap()
    }
}

fn exists(root: &Path, path: &str) -> bool {
    root.join(path).exists()
}

fn registry() -> Registry {
    let registry = Registry::start();
    registry.publish(
        "a",
        &[
            ("1.0.0", json!({})),
            ("1.1.0", json!({})),
            ("2.0.0", json!({})),
        ],
    );
    registry.publish("b", &[("1.0.0", json!({ "dependencies": { "a": "^1" } }))]);
    registry.publish(
        "@s/c",
        &[(
            "1.0.0",
            json!({ "dependencies": { "b": "^1" }, "peerDependencies": { "d": "^1" } }),
        )],
    );
    registry.publish("d", &[("1.0.0", json!({}))]);
    registry.publish("e", &[("1.0.0", json!({})), ("1.5.0", json!({}))]);
    registry.publish("f", &[("1.0.0", json!({ "os": ["win32"] }))]);
    registry
}

#[test]
fn installs_a_tree_like_npm() {
    let registry = registry();
    let site = Site::new(
        &registry,
        json!({
            "name": "site",
            "dependencies": { "a": "^2", "@s/c": "^1" },
            "devDependencies": { "e": "1.0.0" },
            "optionalDependencies": { "f": "^1" }
        }),
    );
    let summary = site.npm(true).install().unwrap();
    assert_eq!(summary.installed.len(), 6, "{summary:#?}");

    // The newest version that fits; a conflict nests under its dependent.
    assert_eq!(site.version("node_modules/a").as_deref(), Some("2.0.0"));
    assert_eq!(site.version("node_modules/b").as_deref(), Some("1.0.0"));
    assert_eq!(
        site.version("node_modules/b/node_modules/a").as_deref(),
        Some("1.1.0")
    );
    // A peer goes beside the package that asks for it.
    assert_eq!(site.version("node_modules/d").as_deref(), Some("1.0.0"));
    assert_eq!(site.version("node_modules/@s/c").as_deref(), Some("1.0.0"));
    assert_eq!(site.version("node_modules/e").as_deref(), Some("1.0.0"));
    // Optional and for another system: in the lockfile, not installed.
    assert!(!exists(&site.root, "node_modules/f"));
    assert!(exists(&site.root, "node_modules/a/LICENSE"));

    let lock = site.json("package-lock.json");
    assert_eq!(lock["lockfileVersion"], 3);
    let packages = &lock["packages"];
    assert_eq!(packages[""]["dependencies"]["a"], "^2");
    assert_eq!(packages["node_modules/e"]["dev"], true);
    assert_eq!(packages["node_modules/f"]["optional"], true);
    assert_eq!(packages["node_modules/f"]["os"][0], "win32");
    assert!(packages["node_modules/a"].get("dev").is_none());
    assert!(
        packages["node_modules/b/node_modules/a"]["integrity"]
            .as_str()
            .unwrap()
            .starts_with("sha512-")
    );
    assert!(
        packages["node_modules/a"]["resolved"]
            .as_str()
            .unwrap()
            .starts_with(&registry.url)
    );

    // Again: nothing to do, nothing downloaded.
    let served = registry.tarballs_served.load(Ordering::SeqCst);
    let again = site.npm(true).install().unwrap();
    assert!(
        again.installed.is_empty() && again.removed.is_empty(),
        "{again:#?}"
    );
    assert_eq!(again.unchanged, 6);
    // Nothing is written either: `typeset dev` would see a change and build
    // again, forever.
    let written = |path: &str| {
        fs::metadata(site.root.join(path))
            .unwrap()
            .modified()
            .unwrap()
    };
    let before = (
        written("package-lock.json"),
        written("node_modules/.package-lock.json"),
    );
    std::thread::sleep(std::time::Duration::from_millis(20));
    assert_eq!(site.npm(true).prepare().unwrap(), None);
    site.npm(true).install().unwrap();
    assert_eq!(
        (
            written("package-lock.json"),
            written("node_modules/.package-lock.json")
        ),
        before
    );

    // Without node_modules: the build puts it back from the cache, offline.
    fs::remove_dir_all(site.root.join("node_modules")).unwrap();
    let prepared = site.npm(false).prepare().unwrap().unwrap();
    assert_eq!(prepared.installed.len(), 6);
    assert_eq!(registry.tarballs_served.load(Ordering::SeqCst), served);
    assert_eq!(
        site.version("node_modules/b/node_modules/a").as_deref(),
        Some("1.1.0")
    );
}

#[test]
fn add_remove_and_kept_versions() {
    let registry = registry();
    let site = Site::new(
        &registry,
        json!({ "name": "site", "dependencies": { "e": "^1.0.0" } }),
    );
    // Locked at 1.0.0 first …
    fs::write(
        site.root.join("package.json"),
        json!({ "dependencies": { "e": "1.0.0" } }).to_string(),
    )
    .unwrap();
    site.npm(true).install().unwrap();
    // … then the range widens: the locked version still fits and stays.
    fs::write(
        site.root.join("package.json"),
        json!({ "dependencies": { "e": "^1.0.0" } }).to_string(),
    )
    .unwrap();
    site.npm(true).install().unwrap();
    assert_eq!(site.version("node_modules/e").as_deref(), Some("1.0.0"));

    // `add`: latest version, with `^`, sorted in; dev dependencies apart.
    site.npm(true)
        .add(&["d".to_owned(), "a@^1".to_owned()], false)
        .unwrap();
    site.npm(true).add(&["@s/c".to_owned()], true).unwrap();
    let manifest = site.json("package.json");
    assert_eq!(
        manifest["dependencies"],
        json!({ "a": "^1", "d": "^1.0.0", "e": "^1.0.0" })
    );
    assert_eq!(manifest["devDependencies"], json!({ "@s/c": "^1.0.0" }));
    let keys: Vec<&String> = manifest["dependencies"]
        .as_object()
        .unwrap()
        .keys()
        .collect();
    assert_eq!(keys, ["a", "d", "e"]);
    assert_eq!(site.version("node_modules/a").as_deref(), Some("1.1.0"));
    assert!(exists(&site.root, "node_modules/b"));

    // `remove`: out of package.json, the lockfile and node_modules.
    let summary = site.npm(true).remove(&["@s/c".to_owned()]).unwrap();
    assert!(
        summary.removed.iter().any(|p| p.starts_with("@s/c@")),
        "{summary:#?}"
    );
    assert!(!exists(&site.root, "node_modules/@s/c"));
    assert!(!exists(&site.root, "node_modules/b"));
    assert!(
        site.json("package-lock.json")["packages"]
            .get("node_modules/b")
            .is_none()
    );
    assert!(site.npm(true).remove(&["nope".to_owned()]).is_err());
}

#[test]
fn problems_are_explained() {
    let registry = registry();
    let site = Site::new(&registry, json!({ "dependencies": { "a": "^2" } }));

    // No lockfile yet: the build says what to run.
    let err = site.npm(true).prepare().unwrap_err();
    assert!(err.contains("run `typeset install`"), "{err}");
    site.npm(true).install().unwrap();

    // package.json changed since.
    fs::write(
        site.root.join("package.json"),
        json!({ "dependencies": { "a": "^2", "d": "^1" } }).to_string(),
    )
    .unwrap();
    let err = site.npm(true).prepare().unwrap_err();
    assert!(
        err.contains("has changed") && err.contains("typeset install"),
        "{err}"
    );
    // Offline, nothing can be looked up.
    let err = site.npm(false).install().unwrap_err();
    assert!(err.contains("--offline"), "{err}");

    // Unknown packages, versions, and other kinds of dependency.
    for (deps, wanted) in [
        (json!({ "nope": "^1" }), "there is no package `nope`"),
        (json!({ "a": "^9" }), "no version of `a` fits `^9`"),
        (
            json!({ "a": "github:x/y" }),
            "git, file, URL and `npm:` alias dependencies are not supported",
        ),
    ] {
        fs::write(
            site.root.join("package.json"),
            json!({ "dependencies": deps }).to_string(),
        )
        .unwrap();
        let err = site.npm(true).install().unwrap_err();
        assert!(err.contains(wanted), "{err}");
    }

    // A file that is not what the lockfile names is refused.
    let file = "/d/-/d-1.0.0.tgz".to_owned();
    fs::write(
        site.root.join("package.json"),
        json!({ "dependencies": { "d": "^1" } }).to_string(),
    )
    .unwrap();
    registry
        .files
        .lock()
        .unwrap()
        .insert(file, tarball(&[("package/package.json", "{}".into())]));
    let err = site.npm(true).install().unwrap_err();
    assert!(err.contains("integrity differs"), "{err}");
    assert!(!exists(&site.root, "node_modules/d"));

    // Another tool's packages are left alone.
    fs::write(site.root.join("pnpm-lock.yaml"), "").unwrap();
    assert_eq!(site.npm(true).prepare().unwrap(), None);
    let err = site.npm(true).install().unwrap_err();
    assert!(err.contains("managed by pnpm"), "{err}");
}

#[test]
fn the_build_installs_and_bundles_packages() {
    let registry = registry();
    let site = Site::new(&registry, json!({ "dependencies": { "d": "^1" } }));
    site.npm(true).install().unwrap();
    fs::remove_dir_all(site.root.join("node_modules")).unwrap();
    fs::create_dir_all(site.root.join("assets/js")).unwrap();
    fs::write(
        site.root.join("assets/js/main.ts"),
        "// @ts-ignore: the test package has no types\nimport { id } from \"d\";\nconsole.log(id);\n",
    )
    .unwrap();
    // The build installs from the lockfile: here offline, from the cache
    // the install filled. TypeScript itself is downloaded first, as tests
    // run in any order.
    typeset_assets::typescript::tsc(true).unwrap();
    let (assets, errors) = process(
        &site.root,
        &[PathBuf::from("assets")],
        &Options {
            scripts_dir: PathBuf::from(".typeset/scripts"),
            online: false,
            npm_cache: Some(site.cache.clone()),
            ..Options::default()
        },
    );
    assert_eq!(errors, Vec::new(), "{errors:#?}");
    let code = String::from_utf8(assets.files["js/main.ts"].data.to_vec()).unwrap();
    assert!(code.contains("d@1.0.0"), "{code}");
    assert!(exists(&site.root, "node_modules/d/index.js"));
}
