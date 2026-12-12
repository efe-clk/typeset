//! Data files: `data/team.toml` of the site and its themes, read by name
//! (`team`) in pages (`data-file("team")`), templates (`data.team`) and
//! scripts (`import team from "typeset/data/team"`).
//!
//! - TOML, JSON, YAML and CSV (a dictionary per row, by the names in the
//!   first row; every value a text). Other files in `data/` are not data
//!   files, nor are hidden ones.
//! - A site's file takes the place of a theme's with the same name,
//!   whatever the formats; nothing is merged.
//! - Every file is read and checked when the site is loaded, so a mistake is
//!   shown at its line even if no page reads the file.
//!
//! Pages read the file itself through Typst's functions; templates and scripts
//! get [`DataFile::value`]. Both come from the same parsers.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use minijinja::value::{Enumerator, Object, ObjectRepr, Serde};
use rayon::prelude::*;
use serde_json::Value as Json;

use crate::schema::{json_from_toml, line_column};
use crate::site::slash_path;
use crate::theme::Theme;

/// The folder of data files, in a site and in a theme.
pub const DATA_DIR: &str = "data";

/// The formats of data files, by extension.
const EXTENSIONS: [&str; 5] = ["toml", "json", "yaml", "yml", "csv"];

/// One data file.
#[derive(Debug, Clone)]
pub struct DataFile {
    pub extension: String,
    /// Relative to the site root: `themes/docs/data/team.toml`.
    pub path: PathBuf,
    /// The contents; dates of TOML as ISO 8601 text.
    pub value: Arc<Json>,
    hash: blake3::Hash,
    /// The contents for templates, made once for all pages.
    template: OnceLock<minijinja::Value>,
}

/// The data files of a site, by name: `team`, `org/units`.
#[derive(Debug, Clone, Default)]
pub struct DataFiles {
    files: BTreeMap<String, DataFile>,
}

impl DataFiles {
    /// Reads the data files of the site at `root` and of its theme. Reports
    /// every broken file, as `<file>:<line>:<column>: <message>` where
    /// the place is known.
    pub fn load(root: &Path, theme: Option<&Theme>) -> Result<Self, Vec<String>> {
        let mut errors = Vec::new();
        // The farthest theme first: a later folder's file wins.
        let mut layers: Vec<PathBuf> = theme
            .map(Theme::dirs)
            .unwrap_or_default()
            .into_iter()
            .rev()
            .map(|dir| dir.join(DATA_DIR))
            .collect();
        layers.push(PathBuf::from(DATA_DIR));
        let mut found: BTreeMap<String, (String, PathBuf)> = BTreeMap::new();
        for layer in layers {
            let mut own = BTreeMap::new();
            find(root, &layer, "", &mut own, &mut errors);
            found.extend(own);
        }
        // `data.org` in a template is either the file or the folder.
        for name in found.keys() {
            let mut folder = name.as_str();
            while let Some((parent, _)) = folder.rsplit_once('/') {
                if let Some((_, path)) = found.get(parent) {
                    errors.push(format!(
                        "`{}` and the folder of `{}` have the same name; rename one of them",
                        slash_path(path),
                        slash_path(&found[name].1),
                    ));
                }
                folder = parent;
            }
        }
        let read: Vec<(String, Result<DataFile, String>)> = found
            .into_par_iter()
            .map(|(name, (extension, path))| {
                let file = fs::read(root.join(&path))
                    .map_err(|err| format!("`{}`: {err}", slash_path(&path)))
                    .and_then(|data| {
                        let value = parse(&extension, &data)
                            .map_err(|problem| problem.describe(&slash_path(&path)))?;
                        Ok(DataFile {
                            hash: blake3::hash(value.to_string().as_bytes()),
                            value: Arc::new(value),
                            extension,
                            path,
                            template: OnceLock::new(),
                        })
                    });
                (name, file)
            })
            .collect();
        let mut files = BTreeMap::new();
        for (name, file) in read {
            match file {
                Ok(file) => {
                    files.insert(name, file);
                }
                Err(message) => errors.push(message),
            }
        }
        if errors.is_empty() {
            Ok(Self { files })
        } else {
            Err(errors)
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &DataFile)> {
        self.files.iter().map(|(name, file)| (name.as_str(), file))
    }

    /// For [`typeset_typst::EnvironmentOptions::data_files`].
    pub(crate) fn for_typst(&self) -> Vec<typeset_typst::DataFile> {
        self.iter()
            .map(|(name, file)| typeset_typst::DataFile {
                name: name.to_owned(),
                extension: file.extension.clone(),
                path: file.path.clone(),
            })
            .collect()
    }

    /// A hash of the file or folder `name`, as a template sees it; `None` if
    /// there is neither. The folder `""` has every file.
    pub(crate) fn hash(&self, name: &str) -> Option<blake3::Hash> {
        if let Some(file) = self.files.get(name) {
            return Some(file.hash);
        }
        let mut hasher = blake3::Hasher::new();
        let mut any = false;
        for (inside, file) in self.inside(name) {
            any = true;
            hasher.update(inside.as_bytes());
            hasher.update(b"\0");
            hasher.update(file.hash.as_bytes());
        }
        any.then(|| hasher.finalize())
    }

    /// The files below the folder `name`, by the rest of their names.
    fn inside<'a>(&'a self, name: &'a str) -> impl Iterator<Item = (&'a str, &'a DataFile)> {
        self.iter().filter_map(move |(path, file)| {
            if name.is_empty() {
                return Some((path, file));
            }
            Some((path.strip_prefix(name)?.strip_prefix('/')?, file))
        })
    }
}

/// The data files below `layer` (relative to `root`), by name: extension and
/// path.
fn find(
    root: &Path,
    layer: &Path,
    folder: &str,
    found: &mut BTreeMap<String, (String, PathBuf)>,
    errors: &mut Vec<String>,
) {
    let dir = layer.join(folder);
    let entries = match fs::read_dir(root.join(&dir)) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return,
        Err(err) => return errors.push(format!("`{}`: cannot read: {err}", slash_path(&dir))),
    };
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| !name.starts_with('.'))
        .collect();
    names.sort();
    for file in names {
        let inner = if folder.is_empty() {
            file.clone()
        } else {
            format!("{folder}/{file}")
        };
        let path = layer.join(&inner);
        if root.join(&path).is_dir() {
            find(root, layer, &inner, found, errors);
            continue;
        }
        let Some((name, extension)) = inner
            .rsplit_once('.')
            .filter(|(_, extension)| EXTENSIONS.contains(extension))
        else {
            continue;
        };
        if let Some((_, other)) = found.get(name) {
            errors.push(format!(
                "`{}` and `{}` are both the data file `{name}`; keep one of them",
                slash_path(other),
                slash_path(&path)
            ));
            continue;
        }
        found.insert(name.to_owned(), (extension.to_owned(), path));
    }
}

/// A mistake in a data file, with its line and column if known.
#[derive(Debug)]
struct Problem {
    at: Option<(usize, usize)>,
    message: String,
}

impl Problem {
    fn describe(&self, file: &str) -> String {
        match self.at {
            Some((line, column)) => format!("{file}:{line}:{column}: {}", self.message),
            None => format!("`{file}`: {}", self.message),
        }
    }
}

fn parse(extension: &str, data: &[u8]) -> Result<Json, Problem> {
    let text = std::str::from_utf8(data).map_err(|err| {
        let line = data[..err.valid_up_to()]
            .iter()
            .filter(|&&byte| byte == b'\n')
            .count()
            + 1;
        Problem {
            at: None,
            message: format!("line {line} is not UTF-8 text; save the file as UTF-8"),
        }
    })?;
    match extension {
        "toml" => toml::from_str::<toml::Table>(text)
            .map(|table| json_from_toml(&toml::Value::Table(table)))
            .map_err(|err| Problem {
                at: err.span().map(|span| line_column(text, span.start)),
                message: err.message().to_owned(),
            }),
        "json" => serde_json::from_str(text).map_err(|err| {
            // The message ends with the place: ` at line 2 column 3`.
            let message = err.to_string();
            Problem {
                at: Some((err.line(), err.column().max(1))),
                message: message
                    .rsplit_once(" at line ")
                    .map_or(message.clone(), |(message, _)| message.to_owned()),
            }
        }),
        "csv" => rows(text),
        _ => serde_yaml::from_str(text).map_err(|err| {
            let message = err.to_string();
            Problem {
                at: err.location().map(|at| (at.line(), at.column())),
                message: message
                    .rsplit_once(" at line ")
                    .map_or(message.clone(), |(message, _)| message.to_owned()),
            }
        }),
    }
}

/// A CSV file as an array of objects, every value a text.
fn rows(text: &str) -> Result<Json, Problem> {
    let mut reader = csv::Reader::from_reader(text.as_bytes());
    let problem = |err: csv::Error| Problem {
        at: err
            .position()
            .map(|at| (usize::try_from(at.line()).unwrap_or(1).max(1), 1)),
        message: match err.kind() {
            csv::ErrorKind::UnequalLengths {
                expected_len, len, ..
            } => format!("this row has {len} values, the first row {expected_len}"),
            _ => err.to_string(),
        },
    };
    let headers = reader.headers().map_err(problem)?.clone();
    for (i, name) in headers.iter().enumerate() {
        if headers.iter().take(i).any(|earlier| earlier == name) {
            return Err(Problem {
                at: Some((1, 1)),
                message: format!("two columns are named `{name}`"),
            });
        }
    }
    reader
        .records()
        .map(|row| {
            let row = row.map_err(problem)?;
            Ok(Json::Object(
                headers
                    .iter()
                    .zip(&row)
                    .map(|(name, value)| (name.to_owned(), value.into()))
                    .collect(),
            ))
        })
        .collect::<Result<_, _>>()
        .map(Json::Array)
}

/// What a template read of `data`: the names of files and folders.
pub(crate) type Used = Arc<Mutex<std::collections::BTreeSet<String>>>;

/// `data` in templates, for one page: the files by name, folders as objects.
/// Notes what the template reads, so that `typeset dev` renders a page again
/// only if that changed ([`crate::reuse`]).
#[derive(Debug)]
pub(crate) struct TemplateData {
    files: Arc<DataFiles>,
    /// The folder this is; `""` for `data/`.
    folder: String,
    used: Used,
}

impl TemplateData {
    pub(crate) fn new(files: Arc<DataFiles>, used: Used) -> Self {
        Self {
            files,
            folder: String::new(),
            used,
        }
    }

    fn note(&self, name: &str) {
        self.used
            .lock()
            .expect("not poisoned")
            .insert(name.to_owned());
    }
}

impl Object for TemplateData {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Map
    }

    fn get_value(self: &Arc<Self>, key: &minijinja::Value) -> Option<minijinja::Value> {
        let key = key.as_str()?;
        let name = if self.folder.is_empty() {
            key.to_owned()
        } else {
            format!("{}/{key}", self.folder)
        };
        if let Some(file) = self.files.files.get(&name) {
            self.note(&name);
            let value = || minijinja::Value::from(Serde(file.value.as_ref()));
            return Some(file.template.get_or_init(value).clone());
        }
        if self.files.inside(&name).next().is_some() {
            return Some(minijinja::Value::from_object(Self {
                files: self.files.clone(),
                folder: name,
                used: self.used.clone(),
            }));
        }
        // Looked for and not there: it may be there next time.
        self.note(&name);
        None
    }

    fn enumerate(self: &Arc<Self>) -> Enumerator {
        self.note(&self.folder);
        let mut names: Vec<String> = self
            .files
            .inside(&self.folder)
            .map(|(name, _)| name.split('/').next().unwrap_or(name).to_owned())
            .collect();
        names.dedup();
        Enumerator::Values(names.into_iter().map(minijinja::Value::from).collect())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn site(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let path = dir.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        dir
    }

    fn errors(files: &[(&str, &str)]) -> Vec<String> {
        DataFiles::load(site(files).path(), None).unwrap_err()
    }

    #[test]
    fn every_format_is_read() {
        let dir = site(&[
            (
                "data/a.toml",
                "b = 1\na = 2024-03-01\n[t]\nx = [1.5, true]\n",
            ),
            ("data/org/b.json", "{\"z\": null, \"a\": [1, \"x\"]}"),
            ("data/org/c.yaml", "- x: 1\n  y: evet\n"),
            ("data/d.yml", "k: [a, b]\n"),
            ("data/e.csv", "ad,rol\nAyşe,\"a, b\"\nAli,3\n"),
            ("data/README.md", "not data"),
            ("data/.hidden.toml", "also not ="),
        ]);
        let data = DataFiles::load(dir.path(), None).unwrap();
        let all: BTreeMap<&str, &Json> = data.iter().map(|(n, f)| (n, f.value.as_ref())).collect();
        assert_eq!(
            all,
            BTreeMap::from([
                (
                    "a",
                    &json!({"a": "2024-03-01", "b": 1, "t": {"x": [1.5, true]}})
                ),
                ("org/b", &json!({"z": null, "a": [1, "x"]})),
                ("org/c", &json!([{"x": 1, "y": "evet"}])),
                ("d", &json!({"k": ["a", "b"]})),
                (
                    "e",
                    &json!([{"ad": "Ayşe", "rol": "a, b"}, {"ad": "Ali", "rol": "3"}])
                ),
            ])
        );
    }

    #[test]
    fn mistakes_have_their_place() {
        let found = errors(&[
            ("data/a.toml", "x = 1\ny = \n"),
            ("data/b.json", "{\n  \"x\": 1,\n}"),
            ("data/c.yaml", "a: 1\nb: [1\nc: 2\n"),
            ("data/d.csv", "a,b\n1,2\n3\n"),
            ("data/e.csv", "a,a\n1,2\n"),
        ]);
        assert_eq!(found.len(), 5, "{found:#?}");
        for (message, start) in found.iter().zip([
            "data/a.toml:2:",
            "data/b.json:3:1: trailing comma",
            "data/c.yaml:",
            "data/d.csv:3:1: this row has 1 values, the first row 2",
            "data/e.csv:1:1: two columns are named `a`",
        ]) {
            assert!(message.starts_with(start), "{start}: {message}");
        }
    }

    #[test]
    fn a_name_is_one_file() {
        let found = errors(&[
            ("data/a.toml", ""),
            ("data/a.json", "{}"),
            ("data/org.toml", ""),
            ("data/org/b.toml", ""),
        ]);
        assert_eq!(
            found,
            [
                "`data/a.json` and `data/a.toml` are both the data file `a`; keep one of them",
                "`data/org.toml` and the folder of `data/org/b.toml` have the same name; \
                 rename one of them",
            ]
        );
    }
}
