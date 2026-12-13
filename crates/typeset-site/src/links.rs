//! Resolving `page-link`s: `<a href="typeset-page:<path>">` becomes a link to the
//! URL of the page compiled from `<path>`.
//!
//! The path is relative to the linking page's folder, or to the site root if
//! it starts with `/`. It may end with a `#fragment`.

use crate::site::slash_path;
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

use typeset_html::{AttrName, Node};

use crate::problems::Problem;

/// The `href` prefix `page-link` produces.
const PREFIX: &str = "typeset-page:";

/// Rewrites the page links in `nodes`, from the page at `page_path`.
/// `hrefs` maps source paths (relative to the site root) to link targets,
/// or to why the page is not published. Each link rewritten is added to
/// `resolved`: its `href` before (`typeset-page:first.typ`) and after. Returns
/// each link to a page that does not exist or is not published.
pub(crate) fn resolve(
    nodes: &mut [Node],
    page_path: &Path,
    hrefs: &HashMap<PathBuf, Result<String, &str>>,
    resolved: &mut Vec<(String, String)>,
) -> Vec<Problem> {
    let mut problems = Vec::new();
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
            let path = locate(page_path, file);
            match path.as_ref().and_then(|path| hrefs.get(path)) {
                Some(Ok(href)) => {
                    let href = match fragment {
                        Some(fragment) => format!("{href}#{fragment}"),
                        None => href.clone(),
                    };
                    resolved.push((format!("{PREFIX}{target}"), href.clone()));
                    element.set_attr(AttrName::new("href").expect("valid name"), href);
                }
                Some(Err(reason)) => problems.push(Problem::BrokenPageLink {
                    why: format!(
                        "`{}` is {reason} and not published",
                        slash_path(path.as_ref().expect("found by path"))
                    ),
                    target,
                }),
                None => problems.push(Problem::BrokenPageLink {
                    why: format!(
                        "there is no page compiled from `{}`",
                        path.map_or_else(|| file.to_owned(), |path| slash_path(&path))
                    ),
                    target,
                }),
            }
        }
        problems.extend(resolve(
            element.child_nodes_mut(),
            page_path,
            hrefs,
            resolved,
        ));
    }
    problems
}

/// The source file an `href` of `page-link` on the page at `page_path` is
/// about, if it is one; inside, `None` if it would be outside of the site.
pub(crate) fn page_target(href: &str, page_path: &Path) -> Option<Option<PathBuf>> {
    let target = href.strip_prefix(PREFIX)?;
    let file = target.split_once('#').map_or(target, |(file, _)| file);
    Some(locate(page_path, file))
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
