//! npm packages without Node.js (PLAN 9.5, KR-13).
//!
//! typeset reads and writes npm's own lockfile, `package-lock.json` (version 3),
//! so a site's packages are the same whichever of npm and typeset installed
//! them:
//!
//! - [`Npm::install`] (`typeset install`) resolves `package.json`'s
//!   dependencies, writes the lockfile and puts the packages in
//!   `node_modules/`; [`Npm::add`] and [`Npm::remove`] change `package.json`
//!   first.
//! - [`Npm::prepare`], before a build, makes `node_modules/` match the
//!   lockfile. It never changes the lockfile: a `package.json` the lockfile
//!   does not match is an error that says to run `typeset install`.
//!
//! Packages come from the registry (`https://registry.npmjs.org`, or
//! `registry=` in the site's `.npmrc`), are checked against their integrity
//! hash and kept in `~/.cache/typeset/npm/`. Install scripts never run. What was
//! installed is recorded in `node_modules/.package-lock.json`, as npm does;
//! only packages recorded there are ever removed. A site whose packages
//! another tool manages (`yarn.lock`, `pnpm-lock.yaml`, `bun.lock`) is left
//! alone.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use nodejs_semver::{Range, Version};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha1::Sha1;
use sha2::{Digest, Sha512};

/// The site's npm manifest.
pub const MANIFEST: &str = "package.json";
/// npm's lockfile.
pub const LOCKFILE: &str = "package-lock.json";
/// Where packages are installed.
pub const MODULES: &str = "node_modules";
/// What is installed in `node_modules/` (npm's "hidden lockfile").
const INSTALLED: &str = "node_modules/.package-lock.json";
/// Lockfiles of other tools: their `node_modules/` is theirs.
const OTHER_LOCKFILES: &[(&str, &str)] = &[
    ("yarn.lock", "yarn"),
    ("pnpm-lock.yaml", "pnpm"),
    ("bun.lock", "bun"),
    ("bun.lockb", "bun"),
];
const REGISTRY: &str = "https://registry.npmjs.org";

type Deps = BTreeMap<String, String>;

fn is_false(value: &bool) -> bool {
    !value
}

/// One entry of `packages` in a lockfile.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Locked {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    resolved: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    integrity: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    dev: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    optional: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    link: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    license: Option<Value>,
    #[serde(default, skip_serializing_if = "Deps::is_empty")]
    dependencies: Deps,
    #[serde(default, skip_serializing_if = "Deps::is_empty")]
    dev_dependencies: Deps,
    #[serde(default, skip_serializing_if = "Deps::is_empty")]
    optional_dependencies: Deps,
    #[serde(default, skip_serializing_if = "Deps::is_empty")]
    peer_dependencies: Deps,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    peer_dependencies_meta: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    os: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cpu: Option<Value>,
}

impl Locked {
    /// Whether two entries install the same files.
    fn same_files(&self, other: &Self) -> bool {
        self.version == other.version
            && self.resolved == other.resolved
            && self.integrity == other.integrity
    }

    /// Whether the package is for this operating system and processor.
    fn fits_here(&self) -> bool {
        fits(self.os.as_ref(), std::env::consts::OS)
            && fits(self.cpu.as_ref(), node_cpu(std::env::consts::ARCH))
    }
}

/// npm's names of processors.
fn node_cpu(arch: &str) -> &str {
    match arch {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        "x86" => "ia32",
        other => other,
    }
}

/// `["linux", "!win32"]`-style lists: no list, a match, or only exclusions
/// that do not name this one.
fn fits(list: Option<&Value>, here: &str) -> bool {
    let Some(Value::Array(list)) = list else {
        return true;
    };
    let names: Vec<&str> = list.iter().filter_map(Value::as_str).collect();
    if names.contains(&format!("!{here}").as_str()) {
        return false;
    }
    let allowed: Vec<&&str> = names.iter().filter(|n| !n.starts_with('!')).collect();
    allowed.is_empty() || allowed.iter().any(|name| **name == here)
}

/// `package-lock.json` and `node_modules/.package-lock.json`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Lockfile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    version: Option<String>,
    #[serde(default)]
    lockfile_version: u32,
    #[serde(default)]
    requires: bool,
    #[serde(default)]
    packages: BTreeMap<String, Locked>,
}

/// What a command did, for its report.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Summary {
    /// `name@version` of each package put into `node_modules/`.
    pub installed: Vec<String>,
    /// Packages taken out of `node_modules/`.
    pub removed: Vec<String>,
    /// Packages that were already there.
    pub unchanged: usize,
}

/// The npm packages of one site.
#[derive(Debug, Clone)]
pub struct Npm {
    /// The site root, with `package.json`.
    pub root: PathBuf,
    /// Whether packages may be downloaded.
    pub online: bool,
    /// Where downloaded packages are kept; `~/.cache/typeset/npm` if unset.
    pub cache: Option<PathBuf>,
}

impl Npm {
    pub fn new(root: impl Into<PathBuf>, online: bool) -> Self {
        Self {
            root: root.into(),
            online,
            cache: None,
        }
    }

    /// Before a build: makes `node_modules/` match `package-lock.json`.
    /// `Ok(None)` if there was nothing to do.
    pub fn prepare(&self) -> Result<Option<Summary>, String> {
        let Some(manifest) = self.manifest()? else {
            return Ok(None);
        };
        if self.other_tool().is_some() || declared(&manifest).values().all(Deps::is_empty) {
            return Ok(None);
        }
        let Some(lock) = self.lockfile()? else {
            return Err(format!(
                "{MANIFEST} lists packages but there is no {LOCKFILE}; run `typeset install`"
            ));
        };
        if !matches_manifest(&lock, &manifest) {
            return Err(format!(
                "{MANIFEST} has changed since {LOCKFILE} was written; run `typeset install`"
            ));
        }
        let summary = self.sync(&lock)?;
        Ok((!summary.installed.is_empty() || !summary.removed.is_empty()).then_some(summary))
    }

    /// `typeset install`: resolves `package.json`'s dependencies (keeping the
    /// lockfile's versions where they still fit), writes `package-lock.json`
    /// and installs.
    pub fn install(&self) -> Result<Summary, String> {
        if let Some((file, tool)) = self.other_tool() {
            return Err(format!(
                "this site's packages are managed by {tool} (`{file}`); use {tool} to install them"
            ));
        }
        let Some(manifest) = self.manifest()? else {
            return Err(format!(
                "there is no {MANIFEST}; `typeset add <package>` makes one"
            ));
        };
        let old = self.lockfile()?;
        let lock = match old {
            Some(lock) if matches_manifest(&lock, &manifest) => lock,
            old => {
                let lock = self.resolve(&manifest, old.as_ref())?;
                self.write_json(&self.root.join(LOCKFILE), &lock)?;
                lock
            }
        };
        self.sync(&lock)
    }

    /// `typeset add`: adds packages (`name`, `name@^1.2`, `@scope/name@latest`)
    /// to `package.json` (`devDependencies` with `dev`), then installs. A
    /// package without a version gets `^` and its latest version.
    pub fn add(&self, specs: &[String], dev: bool) -> Result<Summary, String> {
        let mut manifest = self.manifest()?.unwrap_or_else(|| {
            let mut manifest = Map::new();
            manifest.insert("private".into(), true.into());
            Value::Object(manifest)
        });
        let mut registry = Registry::new(self.registry_url()?, self.online);
        let (into, other) = if dev {
            ("devDependencies", "dependencies")
        } else {
            ("dependencies", "devDependencies")
        };
        for spec in specs {
            let (name, range) = split_spec(spec);
            check_name(name)?;
            let range = match range {
                Some(range) => {
                    Range::parse(range).map_err(|err| {
                        format!("`{spec}`: `{range}` is not a version range: {err}")
                    })?;
                    range.to_owned()
                }
                None => format!("^{}", registry.latest(name)?),
            };
            let object = manifest
                .as_object_mut()
                .ok_or_else(|| format!("{MANIFEST} is not a JSON object"))?;
            if let Some(Value::Object(deps)) = object.get_mut(other) {
                deps.remove(name);
            }
            let deps = object
                .entry(into)
                .or_insert_with(|| Value::Object(Map::new()))
                .as_object_mut()
                .ok_or_else(|| format!("{MANIFEST}: `{into}` is not an object"))?;
            deps.insert(name.to_owned(), range.into());
            deps.sort_keys();
        }
        self.write_json(&self.root.join(MANIFEST), &manifest)?;
        self.install()
    }

    /// `typeset remove`: takes packages out of `package.json`, then installs
    /// (which removes them from `node_modules/`).
    pub fn remove(&self, names: &[String]) -> Result<Summary, String> {
        let Some(mut manifest) = self.manifest()? else {
            return Err(format!("there is no {MANIFEST}"));
        };
        for name in names {
            let mut found = false;
            for section in ["dependencies", "devDependencies", "optionalDependencies"] {
                if let Some(Value::Object(deps)) = manifest.get_mut(section) {
                    found |= deps.remove(name.as_str()).is_some();
                }
            }
            if !found {
                return Err(format!("`{name}` is not in {MANIFEST}"));
            }
        }
        self.write_json(&self.root.join(MANIFEST), &manifest)?;
        self.install()
    }

    fn manifest(&self) -> Result<Option<Value>, String> {
        let path = self.root.join(MANIFEST);
        if !path.is_file() {
            return Ok(None);
        }
        let data = fs::read(&path).map_err(|err| format!("{MANIFEST}: {err}"))?;
        let manifest: Value =
            serde_json::from_slice(&data).map_err(|err| format!("{MANIFEST}: {err}"))?;
        if !manifest.is_object() {
            return Err(format!("{MANIFEST} is not a JSON object"));
        }
        Ok(Some(manifest))
    }

    fn lockfile(&self) -> Result<Option<Lockfile>, String> {
        read_lockfile(&self.root.join(LOCKFILE), LOCKFILE)
    }

    fn other_tool(&self) -> Option<(&'static str, &'static str)> {
        OTHER_LOCKFILES
            .iter()
            .find(|(file, _)| self.root.join(file).is_file())
            .copied()
    }

    /// `registry=` of the site's `.npmrc`, or npm's own registry.
    fn registry_url(&self) -> Result<String, String> {
        let Ok(text) = fs::read_to_string(self.root.join(".npmrc")) else {
            return Ok(REGISTRY.into());
        };
        for line in text.lines() {
            if let Some((key, value)) = line.split_once('=')
                && key.trim() == "registry"
            {
                let value = value.trim().trim_end_matches('/');
                if !value.starts_with("http://") && !value.starts_with("https://") {
                    return Err(format!(
                        ".npmrc: `registry` must be an http(s) URL, not `{value}`"
                    ));
                }
                return Ok(value.to_owned());
            }
        }
        Ok(REGISTRY.into())
    }

    fn cache_dir(&self) -> Result<PathBuf, String> {
        self.cache
            .clone()
            .or_else(|| dirs::cache_dir().map(|dir| dir.join("typeset/npm")))
            .ok_or_else(|| "there is no cache folder for npm packages (HOME is not set)".into())
    }

    fn write_json(&self, path: &Path, value: &impl Serialize) -> Result<(), String> {
        let shown = path.strip_prefix(&self.root).unwrap_or(path).display();
        let text =
            serde_json::to_string_pretty(value).map_err(|err| format!("{shown}: {err}"))? + "\n";
        // Unchanged files are left alone: `typeset dev` rebuilds when they change.
        if fs::read_to_string(path).is_ok_and(|old| old == text) {
            return Ok(());
        }
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|err| format!("{shown}: {err}"))?;
        }
        fs::write(path, text).map_err(|err| format!("{shown}: {err}"))
    }

    /// Makes `node_modules/` hold exactly the lockfile's packages (those for
    /// this machine), as far as typeset or npm put them there.
    fn sync(&self, lock: &Lockfile) -> Result<Summary, String> {
        if let Some((path, _)) = lock.packages.iter().find(|(_, entry)| entry.link) {
            return Err(format!(
                "{LOCKFILE}: `{path}` is a link (npm workspaces); typeset installs packages from the \
                 registry only"
            ));
        }
        let wanted: BTreeMap<&String, &Locked> = lock
            .packages
            .iter()
            .filter(|(path, entry)| !path.is_empty() && entry.fits_here())
            .collect();
        let installed = read_lockfile(&self.root.join(INSTALLED), INSTALLED)?
            .map(|lock| lock.packages)
            .unwrap_or_default();

        // What to (re)install: new or changed packages, and everything inside
        // a package folder that is replaced.
        let mut replace: BTreeSet<&String> = wanted
            .iter()
            .filter(|(path, entry)| {
                installed
                    .get(path.as_str())
                    .is_none_or(|old| !old.same_files(entry))
                    || !self.root.join(path).join(MANIFEST).is_file()
            })
            .map(|(path, _)| *path)
            .collect();
        let replaced: Vec<String> = replace.iter().map(|path| format!("{path}/")).collect();
        replace.extend(wanted.keys().filter(|path| {
            replaced
                .iter()
                .any(|parent| path.starts_with(parent.as_str()))
        }));
        let stale: Vec<&String> = installed
            .keys()
            .filter(|path| !path.is_empty() && !wanted.contains_key(path))
            .collect();

        for path in stale.iter().copied().chain(replace.iter().copied()) {
            let dir = self.root.join(path);
            match fs::remove_dir_all(&dir) {
                Err(err) if err.kind() != std::io::ErrorKind::NotFound => {
                    return Err(format!("cannot remove `{path}`: {err}"));
                }
                _ => {}
            }
        }
        if !replace.is_empty() && !self.online {
            // Only packages already in the cache can be installed.
            let cache = self.cache_dir()?;
            if let Some(path) = replace.iter().find(|path| {
                wanted[*path]
                    .integrity
                    .as_deref()
                    .and_then(cache_name)
                    .is_none_or(|name| !cache.join(name).is_file())
            }) {
                return Err(format!(
                    "`{path}` is not installed, and `--offline` does not allow downloading it"
                ));
            }
        }
        let agent = agent();
        let cache = self.cache_dir()?;
        replace
            .par_iter()
            .map(|path| self.unpack(&agent, &cache, path, wanted[path]))
            .collect::<Result<Vec<()>, String>>()?;

        let record = Lockfile {
            name: lock.name.clone(),
            version: lock.version.clone(),
            lockfile_version: 3,
            requires: true,
            packages: wanted
                .iter()
                .map(|(path, entry)| ((*path).clone(), (*entry).clone()))
                .collect(),
        };
        if record.packages.is_empty() {
            let _ = fs::remove_file(self.root.join(INSTALLED));
        } else {
            self.write_json(&self.root.join(INSTALLED), &record)?;
        }
        let label = |path: &str, entry: Option<&Locked>| {
            let name = path.rsplit_once("node_modules/").map_or(path, |(_, n)| n);
            match entry.and_then(|entry| entry.version.as_deref()) {
                Some(version) => format!("{name}@{version}"),
                None => name.to_owned(),
            }
        };
        Ok(Summary {
            installed: replace
                .iter()
                .map(|path| label(path, Some(wanted[*path])))
                .collect(),
            removed: stale
                .iter()
                .map(|path| label(path, installed.get(path.as_str())))
                .collect(),
            unchanged: wanted.len() - replace.len(),
        })
    }

    /// Puts one package's files at `path`, from the cache or the registry.
    fn unpack(
        &self,
        agent: &ureq::Agent,
        cache: &Path,
        path: &str,
        entry: &Locked,
    ) -> Result<(), String> {
        let fail = |what: String| format!("`{path}`: {what}");
        let url = entry
            .resolved
            .as_deref()
            .ok_or_else(|| fail(format!("{LOCKFILE} gives no `resolved` URL")))?;
        let integrity = entry
            .integrity
            .as_deref()
            .ok_or_else(|| fail(format!("{LOCKFILE} gives no `integrity`")))?;
        let name = cache_name(integrity).ok_or_else(|| {
            fail(format!(
                "`{integrity}` is not an integrity typeset can check"
            ))
        })?;
        let cached = cache.join(&name);
        let data = match fs::read(&cached) {
            Ok(data) if check(&data, integrity) => data,
            _ => {
                if !self.online {
                    return Err(fail("not in the cache, and `--offline` is set".into()));
                }
                let data = download(agent, url).map_err(fail)?;
                if !check(&data, integrity) {
                    return Err(fail(format!(
                        "{url} is not the file {LOCKFILE} names (its integrity differs); \
                         nothing was installed"
                    )));
                }
                fs::create_dir_all(cache).map_err(|err| fail(err.to_string()))?;
                let temporary = cache.join(format!(".{name}.{}", std::process::id()));
                fs::write(&temporary, &data)
                    .and_then(|()| fs::rename(&temporary, &cached))
                    .map_err(|err| fail(format!("cannot save it in the cache: {err}")))?;
                data
            }
        };
        extract(&data, &self.root.join(path)).map_err(fail)
    }

    /// Resolves the manifest's dependencies into a lockfile.
    fn resolve(&self, manifest: &Value, old: Option<&Lockfile>) -> Result<Lockfile, String> {
        if !self.online {
            return Err(format!(
                "{MANIFEST} has changed since {LOCKFILE} was written, and `--offline` does not \
                 allow looking up packages"
            ));
        }
        let mut registry = Registry::new(self.registry_url()?, true);
        // Versions the old lockfile chose, kept where they still fit.
        let mut preferred: HashMap<String, Vec<Version>> = HashMap::new();
        for (path, entry) in old.map(|lock| &lock.packages).into_iter().flatten() {
            if let (Some(name), Some(version)) = (package_name(path), entry.version.as_deref())
                && let Ok(version) = Version::parse(version)
            {
                preferred.entry(name.to_owned()).or_default().push(version);
            }
        }

        let declared = declared(manifest);
        let mut tree: BTreeMap<String, Node> = BTreeMap::new();
        let mut queue: VecDeque<(String, String, String, bool)> = VecDeque::new();
        for (section, optional) in [
            ("dependencies", false),
            ("devDependencies", false),
            ("optionalDependencies", true),
            ("peerDependencies", false),
        ] {
            for (name, range) in &declared[section] {
                queue.push_back((String::new(), name.clone(), range.clone(), optional));
            }
        }
        while let Some((from, name, spec, optional)) = queue.pop_front() {
            let placed = match self.place(&mut registry, &tree, &preferred, &from, &name, &spec) {
                Ok(placed) => placed,
                Err(_) if optional => continue,
                Err(err) => {
                    let by = if from.is_empty() {
                        MANIFEST.to_owned()
                    } else {
                        format!("`{from}`")
                    };
                    return Err(format!("{err} (needed by {by})"));
                }
            };
            let Some((path, node)) = placed else {
                continue;
            };
            for (dep, range) in &node.info.dependencies {
                queue.push_back((path.clone(), dep.clone(), range.clone(), false));
            }
            for (dep, range) in &node.info.optional_dependencies {
                queue.push_back((path.clone(), dep.clone(), range.clone(), true));
            }
            // Peers are found from where the package is, so they go beside it.
            for (dep, range) in &node.info.peer_dependencies {
                let optional_peer = node
                    .info
                    .peer_dependencies_meta
                    .as_ref()
                    .and_then(|meta| meta.get(dep)?.get("optional")?.as_bool())
                    .unwrap_or(false);
                if !optional_peer {
                    queue.push_back((parent(&path).to_owned(), dep.clone(), range.clone(), false));
                }
            }
            tree.insert(path, node);
        }

        // `dev` and `optional`: what only development or optional
        // dependencies lead to.
        let needed = |sections: &[&str]| {
            let mut seen = BTreeSet::new();
            let mut stack: Vec<(String, String)> = sections
                .iter()
                .flat_map(|section| declared[*section].keys())
                .map(|name| (String::new(), name.clone()))
                .collect();
            while let Some((from, name)) = stack.pop() {
                let Some(path) = visible(&tree, &from, &name) else {
                    continue;
                };
                if seen.insert(path.clone()) {
                    let info = &tree[&path].info;
                    for dep in info
                        .dependencies
                        .keys()
                        .chain(info.peer_dependencies.keys())
                    {
                        stack.push((path.clone(), dep.clone()));
                    }
                    for dep in info.optional_dependencies.keys() {
                        if sections.contains(&"optionalDependencies") {
                            stack.push((path.clone(), dep.clone()));
                        }
                    }
                }
            }
            seen
        };
        let production = needed(&["dependencies", "optionalDependencies", "peerDependencies"]);
        let required = needed(&["dependencies", "devDependencies", "peerDependencies"]);

        let mut packages = BTreeMap::new();
        packages.insert(
            String::new(),
            Locked {
                name: manifest
                    .get("name")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                version: manifest
                    .get("version")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                dependencies: declared["dependencies"].clone(),
                dev_dependencies: declared["devDependencies"].clone(),
                optional_dependencies: declared["optionalDependencies"].clone(),
                peer_dependencies: declared["peerDependencies"].clone(),
                ..Locked::default()
            },
        );
        for (path, node) in tree {
            let info = node.info;
            let integrity = info.dist.integrity()?;
            packages.insert(
                path.clone(),
                Locked {
                    version: Some(info.version),
                    resolved: Some(info.dist.tarball),
                    integrity: Some(integrity),
                    dev: !production.contains(&path),
                    optional: !required.contains(&path),
                    license: info.license,
                    dependencies: info.dependencies,
                    optional_dependencies: info.optional_dependencies,
                    peer_dependencies: info.peer_dependencies,
                    peer_dependencies_meta: info.peer_dependencies_meta,
                    os: info.os,
                    cpu: info.cpu,
                    ..Locked::default()
                },
            );
        }
        Ok(Lockfile {
            name: manifest
                .get("name")
                .and_then(Value::as_str)
                .map(str::to_owned),
            version: manifest
                .get("version")
                .and_then(Value::as_str)
                .map(str::to_owned),
            lockfile_version: 3,
            requires: true,
            packages,
        })
    }

    /// Finds or places `name@spec` for the package at `from`: `None` if a
    /// version that fits is already visible from there.
    fn place(
        &self,
        registry: &mut Registry,
        tree: &BTreeMap<String, Node>,
        preferred: &HashMap<String, Vec<Version>>,
        from: &str,
        name: &str,
        spec: &str,
    ) -> Result<Option<(String, Node)>, String> {
        check_name(name)?;
        let packument = registry.packument(name)?;
        let range = match packument.dist_tags.get(spec) {
            Some(version) => Range::parse(version),
            None => Range::parse(if spec.is_empty() { "*" } else { spec }),
        }
        .map_err(|_| {
            format!(
                "`{name}@{spec}`: typeset installs packages from the registry by version; git, file, \
                 URL and `npm:` alias dependencies are not supported"
            )
        })?;

        // From the package's own folder up: the first `name` found is the
        // one Node's resolution would use.
        let mut free = None;
        let mut level = from.to_owned();
        loop {
            let at = child(&level, name);
            match tree.get(&at) {
                Some(node) if range.satisfies(&node.version) => return Ok(None),
                // The package asks for one name twice (as a dependency and
                // a peer): the first one stays.
                Some(_) if free.is_none() => return Ok(None),
                Some(_) => break,
                None => free = Some(at),
            }
            if level.is_empty() {
                break;
            }
            level = parent(&level).to_owned();
        }
        let path = free.unwrap_or_else(|| child(from, name));

        let versions: Vec<Version> = packument
            .versions
            .keys()
            .filter_map(|version| Version::parse(version).ok())
            .collect();
        let latest = packument
            .dist_tags
            .get("latest")
            .and_then(|version| Version::parse(version).ok());
        let chosen = preferred
            .get(name)
            .and_then(|old| old.iter().filter(|v| range.satisfies(v)).max())
            .or_else(|| latest.as_ref().filter(|v| range.satisfies(v)))
            .or_else(|| range.max_satisfying(&versions))
            .cloned()
            .ok_or_else(|| format!("no version of `{name}` fits `{spec}`"))?;
        let info = packument
            .versions
            .get(&chosen.to_string())
            .cloned()
            .ok_or_else(|| format!("`{name}@{chosen}` is not in the registry"))?;
        Ok(Some((
            path,
            Node {
                version: chosen,
                info,
            },
        )))
    }
}

/// A package placed in the tree being resolved.
struct Node {
    version: Version,
    info: VersionInfo,
}

/// `node_modules/a` → `node_modules/a/node_modules/<name>`.
fn child(path: &str, name: &str) -> String {
    if path.is_empty() {
        format!("{MODULES}/{name}")
    } else {
        format!("{path}/{MODULES}/{name}")
    }
}

/// `node_modules/a/node_modules/@s/b` → `node_modules/a`; top level → ``.
fn parent(path: &str) -> &str {
    match path.rfind(&format!("/{MODULES}/")) {
        Some(at) => &path[..at],
        None => "",
    }
}

/// `node_modules/a/node_modules/@s/b` → `@s/b`.
fn package_name(path: &str) -> Option<&str> {
    path.rsplit_once(&format!("{MODULES}/"))
        .map(|(_, name)| name)
}

/// The path `name` resolves to from the package at `from`.
fn visible(tree: &BTreeMap<String, Node>, from: &str, name: &str) -> Option<String> {
    let mut level = from;
    loop {
        let at = child(level, name);
        if tree.contains_key(&at) {
            return Some(at);
        }
        if level.is_empty() {
            return None;
        }
        level = parent(level);
    }
}

/// The dependency sections of a manifest (missing ones empty).
fn declared(manifest: &Value) -> BTreeMap<&'static str, Deps> {
    [
        "dependencies",
        "devDependencies",
        "optionalDependencies",
        "peerDependencies",
    ]
    .into_iter()
    .map(|section| {
        let deps = manifest
            .get(section)
            .and_then(Value::as_object)
            .map(|deps| {
                deps.iter()
                    .filter_map(|(name, range)| Some((name.clone(), range.as_str()?.to_owned())))
                    .collect()
            })
            .unwrap_or_default();
        (section, deps)
    })
    .collect()
}

/// Whether the lockfile was written for this manifest's dependencies.
fn matches_manifest(lock: &Lockfile, manifest: &Value) -> bool {
    let Some(root) = lock.packages.get("") else {
        return false;
    };
    let declared = declared(manifest);
    lock.lockfile_version >= 2
        && root.dependencies == declared["dependencies"]
        && root.dev_dependencies == declared["devDependencies"]
        && root.optional_dependencies == declared["optionalDependencies"]
        && root.peer_dependencies == declared["peerDependencies"]
}

fn read_lockfile(path: &Path, shown: &str) -> Result<Option<Lockfile>, String> {
    let data = match fs::read(path) {
        Ok(data) => data,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(format!("{shown}: {err}")),
    };
    let lock: Lockfile = serde_json::from_slice(&data).map_err(|err| format!("{shown}: {err}"))?;
    if lock.lockfile_version < 2 {
        return Err(format!(
            "{shown} is an old npm lockfile (version {}); run `typeset install` to write it again",
            lock.lockfile_version
        ));
    }
    Ok(Some(lock))
}

/// `name@range`, `@scope/name@range` → (name, range).
fn split_spec(spec: &str) -> (&str, Option<&str>) {
    let from = usize::from(spec.starts_with('@'));
    match spec[from..].find('@') {
        Some(at) => (&spec[..from + at], Some(&spec[from + at + 1..])),
        None => (spec, None),
    }
}

/// npm's rules for package names, as far as they matter for paths and URLs.
fn check_name(name: &str) -> Result<(), String> {
    let bare = name
        .strip_prefix('@')
        .and_then(|scoped| scoped.split_once('/'))
        .map_or(Some(name), |(scope, rest)| {
            (!scope.is_empty() && !rest.contains('/')).then_some(rest)
        });
    let valid = bare
        .is_some_and(|bare| !bare.is_empty() && !bare.starts_with('.') && !bare.contains('/'))
        && name.len() <= 214
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "-._~@/".contains(c));
    if valid {
        Ok(())
    } else {
        Err(format!("`{name}` is not an npm package name"))
    }
}

/// The cache file of a package: its SHA-512 (or SHA-1) as hex.
fn cache_name(integrity: &str) -> Option<String> {
    let (algorithm, digest) = strongest(integrity)?;
    let bytes = BASE64.decode(digest).ok()?;
    Some(format!(
        "{algorithm}-{}.tgz",
        crate::typescript::hex(&bytes)
    ))
}

/// The strongest hash of an integrity string (`sha512-… sha1-…`).
fn strongest(integrity: &str) -> Option<(&str, &str)> {
    let hashes: Vec<(&str, &str)> = integrity
        .split_whitespace()
        .filter_map(|hash| hash.split_once('-'))
        .collect();
    hashes
        .iter()
        .find(|(algorithm, _)| *algorithm == "sha512")
        .or_else(|| hashes.iter().find(|(algorithm, _)| *algorithm == "sha1"))
        .copied()
}

/// Whether `data` has the integrity hash.
fn check(data: &[u8], integrity: &str) -> bool {
    match strongest(integrity) {
        Some(("sha512", digest)) => BASE64.encode(Sha512::digest(data)) == digest,
        Some(("sha1", digest)) => BASE64.encode(Sha1::digest(data)) == digest,
        _ => false,
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .user_agent(concat!("typeset/", env!("CARGO_PKG_VERSION")))
        .timeout_global(Some(Duration::from_secs(300)))
        .build()
        .into()
}

fn download(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    agent
        .get(url)
        .call()
        .map_err(|err| format!("downloading {url}: {err}"))?
        .into_body()
        .into_reader()
        .read_to_end(&mut data)
        .map_err(|err| format!("downloading {url}: {err}"))?;
    Ok(data)
}

/// Unpacks a package tarball into `target`: its files without the first
/// folder (`package/`). Only plain files and folders; links and paths that
/// would leave `target` are skipped.
fn extract(data: &[u8], target: &Path) -> Result<(), String> {
    let fail = |err: std::io::Error| format!("unpacking: {err}");
    fs::create_dir_all(target).map_err(fail)?;
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(data));
    for entry in archive.entries().map_err(fail)? {
        let mut entry = entry.map_err(fail)?;
        let kind = entry.header().entry_type();
        if !kind.is_file() && !kind.is_dir() {
            continue;
        }
        let path = entry.path().map_err(fail)?.into_owned();
        let mut parts = path.components();
        parts.next();
        let inner: PathBuf = parts.collect();
        if inner.as_os_str().is_empty()
            || !inner
                .components()
                .all(|part| matches!(part, Component::Normal(_)))
        {
            continue;
        }
        let destination = target.join(&inner);
        if kind.is_dir() {
            fs::create_dir_all(&destination).map_err(fail)?;
            continue;
        }
        if let Some(dir) = destination.parent() {
            fs::create_dir_all(dir).map_err(fail)?;
        }
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).map_err(fail)?;
        fs::write(&destination, bytes).map_err(fail)?;
    }
    Ok(())
}

/// A package's metadata in the registry (npm's abbreviated form).
#[derive(Debug, Clone, Deserialize)]
struct Packument {
    #[serde(default, rename = "dist-tags")]
    dist_tags: BTreeMap<String, String>,
    #[serde(default)]
    versions: BTreeMap<String, VersionInfo>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct VersionInfo {
    version: String,
    #[serde(default)]
    license: Option<Value>,
    #[serde(default)]
    dependencies: Deps,
    #[serde(default)]
    optional_dependencies: Deps,
    #[serde(default)]
    peer_dependencies: Deps,
    #[serde(default)]
    peer_dependencies_meta: Option<Value>,
    #[serde(default)]
    os: Option<Value>,
    #[serde(default)]
    cpu: Option<Value>,
    dist: Dist,
}

#[derive(Debug, Clone, Deserialize)]
struct Dist {
    tarball: String,
    #[serde(default)]
    integrity: Option<String>,
    #[serde(default)]
    shasum: Option<String>,
}

impl Dist {
    /// The integrity string; very old packages only have a SHA-1 `shasum`.
    fn integrity(&self) -> Result<String, String> {
        if let Some(integrity) = &self.integrity {
            return Ok(integrity.clone());
        }
        let shasum = self.shasum.as_deref().unwrap_or_default();
        let bytes: Option<Vec<u8>> = (0..shasum.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(shasum.get(at..at + 2)?, 16).ok())
            .collect();
        match bytes {
            Some(bytes) if bytes.len() == 20 => Ok(format!("sha1-{}", BASE64.encode(bytes))),
            _ => Err(format!("{} has no integrity hash", self.tarball)),
        }
    }
}

/// The registry, with what was already looked up.
struct Registry {
    url: String,
    online: bool,
    agent: ureq::Agent,
    packuments: HashMap<String, Packument>,
}

impl Registry {
    fn new(url: String, online: bool) -> Self {
        Self {
            url,
            online,
            agent: agent(),
            packuments: HashMap::new(),
        }
    }

    fn packument(&mut self, name: &str) -> Result<Packument, String> {
        if let Some(packument) = self.packuments.get(name) {
            return Ok(packument.clone());
        }
        if !self.online {
            return Err(format!(
                "looking up `{name}` needs the registry, and `--offline` is set"
            ));
        }
        let url = format!("{}/{}", self.url, name.replace('/', "%2f"));
        let mut data = Vec::new();
        self.agent
            .get(&url)
            .header("Accept", "application/vnd.npm.install-v1+json")
            .call()
            .map_err(|err| match err {
                ureq::Error::StatusCode(404) => {
                    format!("there is no package `{name}` in the registry ({url})")
                }
                err => format!("looking up `{name}` ({url}): {err}"),
            })?
            .into_body()
            .into_reader()
            .read_to_end(&mut data)
            .map_err(|err| format!("looking up `{name}`: {err}"))?;
        let packument: Packument = serde_json::from_slice(&data)
            .map_err(|err| format!("looking up `{name}`: the registry's answer: {err}"))?;
        self.packuments.insert(name.to_owned(), packument.clone());
        Ok(packument)
    }

    fn latest(&mut self, name: &str) -> Result<String, String> {
        self.packument(name)?
            .dist_tags
            .get("latest")
            .cloned()
            .ok_or_else(|| format!("`{name}` has no latest version in the registry"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_in_node_modules() {
        assert_eq!(child("", "a"), "node_modules/a");
        assert_eq!(
            child("node_modules/a", "@s/b"),
            "node_modules/a/node_modules/@s/b"
        );
        assert_eq!(parent("node_modules/a/node_modules/@s/b"), "node_modules/a");
        assert_eq!(parent("node_modules/@s/b"), "");
        assert_eq!(
            package_name("node_modules/a/node_modules/@s/b"),
            Some("@s/b")
        );
    }

    #[test]
    fn specs_and_names() {
        assert_eq!(split_spec("a"), ("a", None));
        assert_eq!(split_spec("a@^1"), ("a", Some("^1")));
        assert_eq!(split_spec("@s/a@latest"), ("@s/a", Some("latest")));
        assert_eq!(split_spec("@s/a"), ("@s/a", None));
        assert!(check_name("canvas-confetti").is_ok());
        assert!(check_name("@types/node").is_ok());
        for bad in ["", "../x", "A", "@s/../x", "a/b", ".x", "@/x"] {
            assert!(check_name(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn integrity() {
        let data = b"package";
        let sha512 = format!("sha512-{}", BASE64.encode(Sha512::digest(data)));
        assert!(check(data, &sha512));
        assert!(check(data, &format!("sha1-xyz {sha512}")));
        assert!(!check(b"other", &sha512));
        assert!(!check(data, "md5-abc"));
        assert!(cache_name(&sha512).unwrap().starts_with("sha512-"));
        let dist = Dist {
            tarball: "t".into(),
            integrity: None,
            shasum: Some(crate::typescript::hex(&Sha1::digest(data))),
        };
        assert!(check(data, &dist.integrity().unwrap()));
    }

    #[test]
    fn platforms() {
        let list = |names: &[&str]| Value::from(names.to_vec());
        assert!(fits(None, "linux"));
        assert!(fits(Some(&list(&["linux", "darwin"])), "linux"));
        assert!(!fits(Some(&list(&["darwin"])), "linux"));
        assert!(!fits(Some(&list(&["!linux"])), "linux"));
        assert!(fits(Some(&list(&["!win32"])), "linux"));
    }
}
