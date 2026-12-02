//! Resolving `page-link`s: `<a href="tfw-page:<path>">` becomes a link to the
//! URL of the page compiled from `<path>`.
//!
//! The path is relative to the linking page's folder, or to the site root if
//! it starts with `/`. It may end with a `#fragment`.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

use tfw_html::{AttrName, Node};

/// The `href` prefix `page-link` produces.
const PREFIX: &str = "tfw-page:";

/// Rewrites the page links in `nodes`, from the page at `page_path`.
/// `hrefs` maps source paths (relative to the site root) to link targets.
/// Returns a message for each link to a page that does not exist.
pub(crate) fn resolve(
    nodes: &mut [Node],
    page_path: &Path,
    hrefs: &HashMap<PathBuf, String>,
) -> Vec<String> {
    let mut errors = Vec::new();
    for node in nodes {
        let Node::Element(element) = node else {
            continue;
        };
        if element.tag().as_str() == "a"
            && let Some(target) = element
                .get_attr("href")
                .and_then(|h| h.strip_prefix(PREFIX))
        {
            let target = target.to_owned();
            let (file, fragment) = match target.split_once('#') {
                Some((file, fragment)) => (file, Some(fragment)),
                None => (target.as_str(), None),
            };
            match locate(page_path, file).and_then(|path| hrefs.get(&path)) {
                Some(href) => {
                    let href = match fragment {
                        Some(fragment) => format!("{href}#{fragment}"),
                        None => href.clone(),
                    };
                    element.set_attr(AttrName::new("href").expect("valid name"), href);
                }
                None => errors.push(format!(
                    "page-link to `{target}`: there is no page compiled from `{}`",
                    locate(page_path, file)
                        .map_or_else(|| file.to_owned(), |path| path.display().to_string())
                )),
            }
        }
        errors.extend(resolve(element.child_nodes_mut(), page_path, hrefs));
    }
    errors
}

/// The target file relative to the site root, or `None` if it would be
/// outside of it.
fn locate(page_path: &Path, file: &str) -> Option<PathBuf> {
    let joined = match file.strip_prefix('/') {
        Some(rooted) => PathBuf::from(rooted),
        None => page_path.parent().unwrap_or(Path::new("")).join(file),
    };
    let mut out = PathBuf::new();
    for component in joined.components() {
        match component {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    return None;
                }
            }
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locates_targets() {
        let page = Path::new("content/news/a.typ");
        let at = |file| locate(page, file);
        assert_eq!(at("b.typ"), Some("content/news/b.typ".into()));
        assert_eq!(at("./b.typ"), Some("content/news/b.typ".into()));
        assert_eq!(at("../about.typ"), Some("content/about.typ".into()));
        assert_eq!(at("/content/x.typ"), Some("content/x.typ".into()));
        assert_eq!(at("../../../x.typ"), None);
    }
}
