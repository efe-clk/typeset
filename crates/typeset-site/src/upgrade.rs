//! `typeset theme upgrade` (a new version of an installed theme, shown
//! before it is written) and `typeset theme eject` (a theme's file copied
//! into the site to change it there).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path, PathBuf};

use serde_json::{Map, Value};

use crate::config::CONFIG_FILE;
use crate::install::{self, Fetched, Source, Staging};
use crate::lock::{self, LOCK_FILE, Lock, LockedTheme};
use crate::schema::{self, Context, Schema};
use crate::templates::{TEMPLATES_DIR, THEMES_DIR};
use crate::theme::{THEME_FILE, Theme};

/// A new version of an installed theme, fetched and compared with the
/// installed one. Nothing is written until [`Upgrade::apply`].
pub struct Upgrade {
    fetched: Fetched,
    locked: LockedTheme,
    pub name: String,
    pub old_version: String,
    pub new_version: String,
    /// Theme files, relative to its folder.
    pub added: Vec<String>,
    pub changed: Vec<String>,
    pub removed: Vec<String>,
    /// Theme files that changed or went away, and that the site has its own
    /// copy of.
    pub overridden: Vec<Overridden>,
    /// The installed theme's files no longer match the lock file.
    pub changed_by_hand: bool,
    /// What stops the upgrade: settings `site.toml` uses that the new
    /// version does not have.
    pub errors: Vec<String>,
    /// Settings the new version renamed: (old name, new name). Applying the
    /// upgrade renames them in `site.toml`.
    pub renames: Vec<(String, String)>,
    /// What `site.toml` will need after the upgrade.
    pub notes: Vec<String>,
}

/// A theme file the site overrides, which the new version changes.
pub struct Overridden {
    /// The site's copy, relative to the site.
    pub path: String,
    /// How the theme's file changed (a unified diff), or why there is none.
    pub diff: String,
}

impl Upgrade {
    /// Whether the new version has the same files as the installed one.
    pub fn is_same(&self) -> bool {
        self.added.is_empty() && self.changed.is_empty() && self.removed.is_empty()
    }

    /// Replaces the installed theme with the new version, renames settings
    /// in `site.toml` and updates the lock file. Refused if the plan has
    /// errors, or if the theme was changed by hand and `force` is not set.
    pub fn apply(self, root: &Path, force: bool) -> Result<(), String> {
        if let Some(error) = self.errors.first() {
            return Err(error.clone());
        }
        let name = &self.name;
        if self.changed_by_hand && !force {
            return Err(format!(
                "the files of the theme `{name}` changed since it was installed; upgrading \
                 replaces them. Copy what you changed into the site first, then upgrade with \
                 `--force`"
            ));
        }
        let target = root.join(THEMES_DIR).join(name);
        let old = Staging::new(root)?;
        let moved = old.path().join("old");
        fs::rename(&target, &moved)
            .map_err(|err| format!("cannot move `{THEMES_DIR}/{name}/`: {err}"))?;
        if let Err(err) = fs::rename(&self.fetched.dir, &target) {
            let _ = fs::rename(&moved, &target);
            return Err(format!("cannot write `{THEMES_DIR}/{name}/`: {err}"));
        }
        rename_settings(root, &self.renames)?;
        let mut lock = Lock::read_or_default(root)?;
        lock.set(self.locked);
        lock.write(root)
    }
}

/// Fetches a new version of the installed theme `name` from where it came
/// from (`to` replaces the git ref) and compares it with the installed one.
pub fn plan(root: &Path, name: &str, to: Option<&str>) -> Result<Upgrade, String> {
    let lock = Lock::read_or_default(root)?;
    let Some(locked) = lock.get(name) else {
        return Err(format!(
            "the theme `{name}` is not in {LOCK_FILE}: it was not installed with `typeset theme \
             add`, so typeset does not know where to get its new versions"
        ));
    };
    let dir = root.join(THEMES_DIR).join(name);
    if !dir.is_dir() {
        return Err(format!(
            "`{THEMES_DIR}/{name}/` is missing; install it again with `typeset theme add {}`",
            lock::source_with_ref(locked)
        ));
    }
    let mut source = Source::parse(&locked.source, root);
    match (&mut source, to) {
        (Source::Git { reference, .. }, Some(to)) => *reference = Some(to.to_owned()),
        (Source::Git { reference, .. }, None) => reference.clone_from(&locked.reference),
        (_, Some(_)) => {
            return Err(format!(
                "`--to` picks a git tag, branch or commit, but the theme `{name}` came from \
                 `{}`, which is not a git address",
                locked.source
            ));
        }
        (_, None) => {}
    }
    let fetched = install::fetch_theme(root, &source)?;
    if fetched.manifest.name != name {
        return Err(format!(
            "the new version is the theme `{}`, not `{name}`",
            fetched.manifest.name
        ));
    }
    let hash = lock::tree_hash(&fetched.dir).map_err(|err| format!("cannot read it: {err}"))?;
    let changed_by_hand = lock::tree_hash(&dir).map_err(|err| err.to_string())? != locked.hash;
    let old_files = lock::files(&dir).map_err(|err| err.to_string())?;
    let new_files = lock::files(&fetched.dir).map_err(|err| err.to_string())?;
    let old_set: BTreeSet<&String> = old_files.iter().collect();
    let new_set: BTreeSet<&String> = new_files.iter().collect();
    let added: Vec<String> = new_set.difference(&old_set).map(|s| (*s).clone()).collect();
    let removed: Vec<String> = old_set.difference(&new_set).map(|s| (*s).clone()).collect();
    let changed: Vec<String> = old_set
        .intersection(&new_set)
        .filter(|path| fs::read(dir.join(path)).ok() != fs::read(fetched.dir.join(path)).ok())
        .map(|s| (*s).clone())
        .collect();

    let new_version = fetched.manifest.version.to_string();
    let old_version = install::read_manifest(&dir)
        .map(|(manifest, _)| manifest.version.to_string())
        .unwrap_or_else(|_| locked.version.clone());
    let overridden = changed
        .iter()
        .chain(&removed)
        .filter(|path| *path != THEME_FILE && root.join(path).is_file())
        .map(|path| Overridden {
            path: path.clone(),
            diff: if removed.contains(path) {
                "the new version no longer has this file".to_owned()
            } else {
                diff(
                    &dir.join(path),
                    &fetched.dir.join(path),
                    &format!("{name} {old_version}/{path}"),
                    &format!("{name} {new_version}/{path}"),
                )
            },
        })
        .collect();

    let mut upgrade = Upgrade {
        locked: LockedTheme {
            name: name.to_owned(),
            version: new_version.clone(),
            source: locked.source.clone(),
            reference: match &source {
                Source::Git { reference, .. } => reference.clone(),
                _ => None,
            },
            commit: fetched.commit.clone(),
            hash,
        },
        name: name.to_owned(),
        old_version,
        new_version,
        added,
        changed,
        removed,
        overridden,
        changed_by_hand,
        errors: Vec::new(),
        renames: Vec::new(),
        notes: Vec::new(),
        fetched,
    };
    if install::site_theme(root).as_deref() == Some(name) {
        check_settings(root, &mut upgrade);
    }
    Ok(upgrade)
}

/// Compares the site's `[theme.options]` with the new version's settings.
fn check_settings(root: &Path, upgrade: &mut Upgrade) {
    let mut schema = upgrade.fetched.manifest.options.clone();
    if let Some(parent) = &upgrade.fetched.manifest.extends
        && let Ok(parent) = Theme::load(root, parent)
    {
        for (field, spec) in &parent.schema.fields {
            if schema.field(field).is_none() {
                schema.fields.push((field.clone(), spec.clone()));
            }
        }
    }
    let values = site_options(root);
    let mut renamed = Map::new();
    for (key, value) in &values {
        if schema.field(key).is_some() {
            renamed.insert(key.clone(), value.clone());
        } else if let Some((new, _)) = schema
            .fields
            .iter()
            .find(|(_, field)| field.renamed_from.as_deref() == Some(key.as_str()))
        {
            upgrade.renames.push((key.clone(), new.clone()));
            renamed.insert(new.clone(), value.clone());
        } else {
            upgrade.errors.push(format!(
                "{CONFIG_FILE} sets the theme setting `{key}`, which {} {} no longer has; remove \
                 it from `[theme.options]` before upgrading",
                upgrade.name, upgrade.new_version
            ));
        }
    }
    let checked = Schema::check(&schema, &renamed, &Context::default());
    for issue in checked.errors {
        upgrade.notes.push(format!(
            "after the upgrade, `[theme.options]` in {CONFIG_FILE} needs a change: {issue}"
        ));
    }
}

/// The site's `[theme.options]`, as JSON.
fn site_options(root: &Path) -> Map<String, Value> {
    let table: Option<toml::Table> = fs::read_to_string(root.join(CONFIG_FILE))
        .ok()
        .and_then(|text| toml::from_str(&text).ok());
    match table
        .as_ref()
        .and_then(|table| table.get("theme")?.get("options"))
    {
        Some(options) => match schema::json_from_toml(options) {
            Value::Object(map) => map,
            _ => Map::new(),
        },
        None => Map::new(),
    }
}

/// Renames settings in `[theme.options]` of `site.toml`, keeping its
/// comments.
fn rename_settings(root: &Path, renames: &[(String, String)]) -> Result<(), String> {
    if renames.is_empty() {
        return Ok(());
    }
    let path = root.join(CONFIG_FILE);
    let text =
        fs::read_to_string(&path).map_err(|err| format!("cannot read `{CONFIG_FILE}`: {err}"))?;
    let mut document: toml_edit::DocumentMut = text
        .parse()
        .map_err(|err: toml_edit::TomlError| format!("{CONFIG_FILE}: {}", err.message()))?;
    let options = document
        .get_mut("theme")
        .and_then(|theme| theme.get_mut("options"))
        .and_then(toml_edit::Item::as_table_like_mut);
    if let Some(options) = options {
        for (old, new) in renames {
            if let Some(value) = options.remove(old) {
                options.insert(new, value);
            }
        }
    }
    fs::write(&path, document.to_string())
        .map_err(|err| format!("cannot write `{CONFIG_FILE}`: {err}"))
}

/// A unified diff of two files, or a note if they are not text.
fn diff(old: &Path, new: &Path, old_name: &str, new_name: &str) -> String {
    let read = |path: &Path| {
        fs::read(path)
            .ok()
            .and_then(|data| String::from_utf8(data).ok())
    };
    match (read(old), read(new)) {
        (Some(old), Some(new)) => similar::TextDiff::from_lines(&old, &new)
            .unified_diff()
            .header(old_name, new_name)
            .to_string(),
        _ => "the file changed (it is not text, so no diff is shown)".to_owned(),
    }
}

/// Copies the file `file` (relative to the theme's folder, like
/// `templates/page.html`) of the theme `name` to the same path in the site,
/// where it overrides the theme's. With `extend`, a template is not copied:
/// the site gets one that extends the theme's, listing its blocks.
/// Returns the path written, relative to the site.
pub fn eject(root: &Path, name: &str, file: &str, extend: bool) -> Result<String, String> {
    let relative = Path::new(file);
    if relative.as_os_str().is_empty()
        || !relative
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
    {
        return Err(format!(
            "`{file}` is not a path inside the theme, like `templates/page.html`"
        ));
    }
    if file == THEME_FILE {
        return Err(format!(
            "`{THEME_FILE}` describes the theme; the site cannot override it"
        ));
    }
    let theme_dir = root.join(THEMES_DIR).join(name);
    if !theme_dir.is_dir() {
        return Err(format!("there is no theme `{name}` in `{THEMES_DIR}/`"));
    }
    let source = theme_dir.join(relative);
    if !source.is_file() {
        return Err(format!(
            "the theme `{name}` has no file `{file}`; its files are listed by \
             `ls {THEMES_DIR}/{name}`"
        ));
    }
    let target: PathBuf = root.join(relative);
    if target.exists() {
        return Err(format!(
            "the site already has `{file}`; remove it first to copy the theme's again"
        ));
    }
    let template = relative
        .strip_prefix(TEMPLATES_DIR)
        .ok()
        .filter(|template| template.extension().is_some_and(|ext| ext == "html"));
    let data = match (extend, template) {
        (true, Some(template)) => {
            let text = fs::read_to_string(&source)
                .map_err(|err| format!("cannot read `{file}`: {err}"))?;
            extending_template(&template.to_string_lossy().replace('\\', "/"), &text).into_bytes()
        }
        (true, None) => {
            return Err(format!(
                "`--extend` makes a template that extends the theme's; `{file}` is not a \
                 template (`{TEMPLATES_DIR}/….html`)"
            ));
        }
        (false, _) => fs::read(&source).map_err(|err| format!("cannot read `{file}`: {err}"))?,
    };
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|err| format!("cannot write `{file}`: {err}"))?;
    }
    fs::write(&target, data).map_err(|err| format!("cannot write `{file}`: {err}"))?;
    Ok(file.replace('\\', "/"))
}

/// A template that extends the theme's `template`, with its blocks listed.
fn extending_template(template: &str, theme_text: &str) -> String {
    let block = regex::Regex::new(r"\{%-?\s*block\s+([A-Za-z_][A-Za-z0-9_]*)").expect("valid");
    let mut blocks: Vec<&str> = Vec::new();
    for capture in block.captures_iter(theme_text) {
        let name = capture.get(1).map_or("", |m| m.as_str());
        if !blocks.contains(&name) {
            blocks.push(name);
        }
    }
    let mut text = format!("{{% extends \"@theme/{template}\" %}}\n");
    if blocks.is_empty() {
        text += "\n{# The theme's template has no blocks to replace. #}\n";
    } else {
        text += &format!(
            "\n{{# Blocks of the theme's template: {}.\n   Write only the ones to change; \
             {{{{ super() }}}} keeps the theme's. #}}\n",
            blocks.join(", ")
        );
        text += &format!(
            "\n{{% block {0} %}}\n{{{{ super() }}}}\n{{% endblock {0} %}}\n",
            blocks[0]
        );
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extending_templates_list_the_blocks() {
        let text = extending_template(
            "page.html",
            "{% block head %}{% endblock %}{%- block main %}{% block head %}",
        );
        assert!(
            text.starts_with("{% extends \"@theme/page.html\" %}\n"),
            "{text}"
        );
        assert!(text.contains("template: head, main."), "{text}");
        assert!(
            text.contains("{% block head %}\n{{ super() }}\n{% endblock head %}"),
            "{text}"
        );
    }
}
