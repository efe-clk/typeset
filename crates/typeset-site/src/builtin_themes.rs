//! The themes typeset comes with, installed by name without network access:
//! `typeset create --theme docs`, `typeset theme add default`. Their files
//! are put into the binary by `build.rs`.

use std::fs;
use std::path::Path;

/// A theme's name and its files: path in the theme and content.
type BuiltinTheme = (&'static str, &'static [(&'static str, &'static [u8])]);

static THEMES: &[BuiltinTheme] = include!(concat!(env!("OUT_DIR"), "/builtin_themes.rs"));

/// Whether there is a built-in theme `name`.
pub fn exists(name: &str) -> bool {
    THEMES.iter().any(|(theme, _)| *theme == name)
}

/// The names, for messages: `` `default`, `docs` ``.
pub(crate) fn names() -> String {
    let names: Vec<String> = THEMES.iter().map(|(name, _)| format!("`{name}`")).collect();
    names.join(", ")
}

/// Writes the files of the theme `name` into the folder `target`.
pub(crate) fn write(name: &str, target: &Path) -> Result<(), String> {
    let Some((_, files)) = THEMES.iter().find(|(theme, _)| *theme == name) else {
        return Err(format!(
            "typeset has no theme `{name}`; it comes with {}",
            names()
        ));
    };
    for (path, content) in *files {
        let path = target.join(path);
        path.parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::write(&path, content))
            .map_err(|err| format!("cannot write `{}`: {err}", path.display()))?;
    }
    Ok(())
}
