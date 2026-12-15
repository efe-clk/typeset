//! Corrections the panel makes in the site's files: each changes only the
//! place it is about ([`typeset_typst::set_frontmatter`] and its neighbours).

use serde::{Deserialize, Serialize};
use typeset_typst::FrontmatterKind;

use crate::files::{FileError, SiteFiles, SitePath, TextFile};

/// One correction of one file.
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Edit {
    /// Sets a field of a page's frontmatter to a text.
    Field {
        path: String,
        name: String,
        value: String,
    },
    /// Gives an image its alternative text: in the call of `image` (the file
    /// as it is written there) closest to `line` and `column`.
    Alt {
        path: String,
        image: String,
        line: usize,
        column: usize,
        value: String,
    },
    /// Writes `to` in place of every string `from`.
    Text {
        path: String,
        from: String,
        to: String,
    },
}

/// A file that was changed, for undoing it: saving `before` over `hash`.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Edited {
    path: String,
    hash: String,
    before: String,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum EditError {
    #[error(transparent)]
    File(#[from] FileError),
    /// The file is not what the correction was made for.
    #[error("the place to correct was not found in `{0}`")]
    NotThere(String),
}

impl Edit {
    fn path(&self) -> &str {
        match self {
            Self::Field { path, .. } | Self::Alt { path, .. } | Self::Text { path, .. } => path,
        }
    }

    /// `text` with the correction; none if its place is not there.
    fn apply(&self, text: &str) -> Option<String> {
        match self {
            Self::Field { name, value, .. } => {
                if typeset_typst::frontmatter_kind(name) != Some(FrontmatterKind::Text) {
                    return None;
                }
                let value = typeset_typst::string_literal(value);
                typeset_typst::set_frontmatter(text, name, &value)
            }
            Self::Alt {
                image,
                line,
                column,
                value,
                ..
            } => typeset_typst::set_image_alt(text, image, (*line, *column), value),
            Self::Text { path, from, to } if path.ends_with(".typ") => {
                typeset_typst::replace_strings(text, &[from], to)
            }
            // TOML: a menu's link in `site.toml`.
            Self::Text { from, to, .. } => {
                let new = format!("\"{to}\"");
                let changed = text
                    .replace(&format!("\"{from}\""), &new)
                    .replace(&format!("'{from}'"), &new);
                (changed != text && !to.contains(['"', '\\', '\n'])).then_some(changed)
            }
        }
    }
}

/// Makes all of `edits`, or none of them.
pub(crate) fn make(files: &SiteFiles, edits: &[Edit]) -> Result<Vec<Edited>, EditError> {
    // Each file once, with all its corrections.
    let mut changed: Vec<(SitePath, TextFile, String)> = Vec::new();
    for edit in edits {
        let path = SitePath::new(edit.path())?;
        let at = match changed.iter().position(|(other, ..)| *other == path) {
            Some(at) => at,
            None => {
                let file = files.read_text(&path)?;
                let text = file.text.clone();
                changed.push((path, file, text));
                changed.len() - 1
            }
        };
        let text = &mut changed[at].2;
        *text = edit
            .apply(text)
            .ok_or_else(|| EditError::NotThere(edit.path().to_owned()))?;
    }
    let mut done: Vec<Edited> = Vec::new();
    for (path, file, text) in &changed {
        match files.save_text(path, text, Some(&file.hash)) {
            Ok(hash) => done.push(Edited {
                path: file.path.clone(),
                hash,
                before: file.text.clone(),
            }),
            Err(err) => {
                for (edited, (path, ..)) in done.iter().zip(&changed) {
                    let _ = files.save_text(path, &edited.before, Some(&edited.hash));
                }
                return Err(err.into());
            }
        }
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn edits(json: serde_json::Value) -> Vec<Edit> {
        serde_json::from_value(json).unwrap()
    }

    #[test]
    fn all_or_none() {
        let dir = tempfile::tempdir().unwrap();
        let write = |path: &str, text: &str| fs::write(dir.path().join(path), text).unwrap();
        let read = |path: &str| fs::read_to_string(dir.path().join(path)).unwrap();
        write("a.typ", "#link(\"/old/\")[x] #image(\"a.png\")");
        write("site.toml", "[[menus.main]]\nurl = '/old/'\n");
        let files = SiteFiles::open(dir.path()).unwrap();

        let done = make(
            &files,
            &edits(serde_json::json!([
                { "kind": "text", "path": "a.typ", "from": "/old/", "to": "/new/" },
                { "kind": "text", "path": "site.toml", "from": "/old/", "to": "/new/" },
                { "kind": "alt", "path": "a.typ", "image": "a.png", "line": 1, "column": 20,
                  "value": "Bir \"a\"" },
                { "kind": "field", "path": "a.typ", "name": "summary", "value": "S" },
            ])),
        )
        .unwrap();
        assert_eq!(
            read("a.typ"),
            "#metadata((\n  summary: \"S\",\n))<frontmatter>\n\n\
             #link(\"/new/\")[x] #image(\"a.png\", alt: \"Bir \\\"a\\\"\")"
        );
        assert_eq!(read("site.toml"), "[[menus.main]]\nurl = \"/new/\"\n");
        let paths: Vec<&str> = done.iter().map(|edited| edited.path.as_str()).collect();
        assert_eq!(paths, ["a.typ", "site.toml"]);
        assert_eq!(done[0].before, "#link(\"/old/\")[x] #image(\"a.png\")");

        // One that cannot be made leaves the others out too.
        let before = read("a.typ");
        for bad in [
            serde_json::json!({ "kind": "text", "path": "site.toml", "from": "/no/", "to": "/b/" }),
            serde_json::json!({ "kind": "field", "path": "a.typ", "name": "x: 1, y", "value": "" }),
            serde_json::json!({ "kind": "alt", "path": "a.typ", "image": "b.png", "line": 0,
                                "column": 0, "value": "" }),
        ] {
            let good = serde_json::json!({ "kind": "text", "path": "a.typ", "from": "/new/",
                                           "to": "/b/" });
            let made = make(&files, &edits(serde_json::json!([good, bad])));
            assert!(matches!(made, Err(EditError::NotThere(_))), "{made:?}");
            assert_eq!(read("a.typ"), before);
        }
    }
}
