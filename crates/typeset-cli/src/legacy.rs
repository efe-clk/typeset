//! The old command names, kept for one minor version (removed in 0.6):
//! each is rewritten to its new form, with a warning on stderr.

use std::ffi::OsString;
use std::path::Path;

/// Rewrites old command names in `args` (with the program name first) to
/// their new form and returns the warnings to print, one per old name.
pub(crate) fn rewrite(mut args: Vec<OsString>) -> (Vec<OsString>, Vec<String>) {
    let mut warnings = Vec::new();
    let Some(command) = args.get(1).and_then(|arg| arg.to_str()).map(str::to_owned) else {
        return (args, warnings);
    };
    // (the new arguments, the old name and the new name for the warning)
    let replacement: Option<(&[&str], &str, &str)> = match command.as_str() {
        "new" => match args.get(2).and_then(|arg| arg.to_str()) {
            // `new <folder>` made a site; `new page` and `new collection` are
            // the content commands now, and `new` alone or with a flag is
            // left to clap.
            Some(first)
                if !matches!(first, "page" | "collection" | "help") && !first.starts_with('-') =>
            {
                Some((&["create"], "new <folder>", "create <folder>"))
            }
            _ => None,
        },
        "new-page" => match args.iter().position(|arg| arg == "--collection") {
            Some(index) => {
                args.remove(index);
                Some((
                    &["new", "collection"],
                    "new-page --collection",
                    "new collection",
                ))
            }
            None => Some((&["new", "page"], "new-page", "new page")),
        },
        "render" => Some((&["util", "render"], "render", "util render")),
        "highlight-css" => Some((
            &["util", "highlight-css"],
            "highlight-css",
            "util highlight-css",
        )),
        _ => None,
    };
    if let Some((new_args, old, new)) = replacement {
        warnings.push(format!(
            "`typeset {old}` was renamed to `typeset {new}`; the old name stops working in 0.6"
        ));
        args.splice(1..2, new_args.iter().map(OsString::from));
    }
    (args, warnings)
}

/// The warning for environment variables with the old prefix, `TFW_`, if
/// any is set; `names` are the names of the process environment.
pub(crate) fn env_warning(names: impl IntoIterator<Item = String>) -> Option<String> {
    let mut old: Vec<String> = names
        .into_iter()
        .filter(|name| name.starts_with("TFW_"))
        .collect();
    if old.is_empty() {
        return None;
    }
    old.sort();
    let names = old
        .iter()
        .map(|name| format!("`{name}`"))
        .collect::<Vec<_>>()
        .join(", ");
    Some(format!(
        "environment variables starting with `TFW_` were renamed to `TYPESET_` (set: {names}); \
         the old names stop working in 0.6, and `TYPESET_` wins when both are set"
    ))
}

/// Warnings for a site whose files still name the old working folder
/// `.tfw/`: `tsconfig.json` for the types of `import.meta.env`, and a
/// `.gitignore` that would let `.typeset/` into git.
pub(crate) fn site_warnings(root: &Path) -> Vec<String> {
    let read = |name: &str| std::fs::read_to_string(root.join(name)).unwrap_or_default();
    let mut warnings = Vec::new();
    if read("tsconfig.json").contains(".tfw/scripts/env.d.ts") {
        warnings.push(
            "tsconfig.json: change `.tfw/scripts/env.d.ts` to `.typeset/scripts/env.d.ts` \
             so that editors find the types of `import.meta.env`"
                .to_owned(),
        );
    }
    let gitignore = read(".gitignore");
    if gitignore.contains(".tfw") && !gitignore.contains(".typeset") {
        warnings.push(
            ".gitignore: add `/.typeset/`, the new name of the cache folder `.tfw/`".to_owned(),
        );
    }
    warnings
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> (Vec<String>, usize) {
        let args = std::iter::once("typeset")
            .chain(args.iter().copied())
            .map(OsString::from)
            .collect();
        let (args, warnings) = rewrite(args);
        let args = args
            .into_iter()
            .skip(1)
            .map(|arg| arg.into_string().unwrap())
            .collect();
        (args, warnings.len())
    }

    #[test]
    fn old_names_become_new_ones() {
        assert_eq!(
            run(&["new", "site", "--lang", "tr"]),
            (
                vec!["create".into(), "site".into(), "--lang".into(), "tr".into()],
                1
            )
        );
        assert_eq!(
            run(&["new-page", "posts/a"]),
            (vec!["new".into(), "page".into(), "posts/a".into()], 1)
        );
        assert_eq!(
            run(&["new-page", "--collection", "notes", "--root", "r"]),
            (
                vec![
                    "new".into(),
                    "collection".into(),
                    "notes".into(),
                    "--root".into(),
                    "r".into()
                ],
                1
            )
        );
        assert_eq!(
            run(&["render", "a.typ"]),
            (vec!["util".into(), "render".into(), "a.typ".into()], 1)
        );
        assert_eq!(
            run(&["highlight-css"]),
            (vec!["util".into(), "highlight-css".into()], 1)
        );
    }

    #[test]
    fn site_files_naming_the_old_folder_warn() {
        let dir = tempfile::tempdir().unwrap();
        assert!(site_warnings(dir.path()).is_empty());
        std::fs::write(dir.path().join(".gitignore"), "/dist/\n/.tfw/\n").unwrap();
        std::fs::write(
            dir.path().join("tsconfig.json"),
            r#"{ "include": ["assets", ".tfw/scripts/env.d.ts"] }"#,
        )
        .unwrap();
        assert_eq!(site_warnings(dir.path()).len(), 2);
        std::fs::write(dir.path().join(".gitignore"), "/.tfw/\n/.typeset/\n").unwrap();
        std::fs::write(dir.path().join("tsconfig.json"), "{}").unwrap();
        assert!(site_warnings(dir.path()).is_empty());
    }

    #[test]
    fn old_variables_warn_once() {
        let vars = |names: &[&str]| {
            names
                .iter()
                .map(|name| (*name).to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(env_warning(vars(&["TYPESET_ENV", "PATH"])), None);
        let warning = env_warning(vars(&["TFW_ENV", "PATH", "TFW_BASE_URL"])).unwrap();
        assert!(
            warning.contains("(set: `TFW_BASE_URL`, `TFW_ENV`)"),
            "{warning}"
        );
    }

    #[test]
    fn new_names_are_left_alone() {
        for args in [
            &["new", "page", "a"][..],
            &["new", "collection", "a"],
            &["new"],
            &["new", "--help"],
            &["create", "x"],
            &[],
        ] {
            let (out, warnings) = run(args);
            assert_eq!(
                out,
                args.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>()
            );
            assert_eq!(warnings, 0);
        }
    }
}
