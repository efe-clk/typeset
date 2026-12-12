//! `typeset create` (a new site), `typeset new page` and `typeset new collection`
//! (new content in a site).

use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

use typeset_site::config::CONFIG_FILE;
use typeset_site::discover::{COLLECTION_FILE, CONTENT_DIR};

use crate::report;

#[derive(Debug, clap::Args)]
pub(crate) struct CreateArgs {
    /// The folder of the new site. It must not exist or be empty.
    path: PathBuf,

    /// The site's language, like `tr` or `en`. The example texts are Turkish
    /// for `tr` and English otherwise.
    #[arg(long, default_value = "en")]
    lang: String,

    /// Install a theme into the new site and use it: `default` or
    /// `docs` (they come with typeset), a git address, a folder or a
    /// `.tar.gz` (as `typeset theme add` takes it).
    #[arg(long)]
    theme: Option<String>,
}

#[derive(Debug, clap::Args)]
pub(crate) struct NewPageArgs {
    /// The page below `content/`, like `posts/my-post` (`.typ` is added).
    path: String,

    /// The site folder (with `site.toml`). Defaults to the current directory.
    #[arg(long)]
    root: Option<PathBuf>,
}

#[derive(Debug, clap::Args)]
pub(crate) struct NewCollectionArgs {
    /// The collection's folder below `content/`, like `notes`.
    path: String,

    /// The site folder (with `site.toml`). Defaults to the current directory.
    #[arg(long)]
    root: Option<PathBuf>,
}

/// The skeleton: (path, Turkish text, English text).
const SKELETON: &[(&str, &str, &str)] = &[
    (
        CONFIG_FILE,
        include_str!("skeleton/tr/site.toml"),
        include_str!("skeleton/en/site.toml"),
    ),
    (
        "content/index.typ",
        include_str!("skeleton/tr/index.typ"),
        include_str!("skeleton/en/index.typ"),
    ),
    (
        "content/hakkinda.typ|content/about.typ",
        include_str!("skeleton/tr/about.typ"),
        include_str!("skeleton/en/about.typ"),
    ),
    (
        "content/yazilar/_collection.toml|content/posts/_collection.toml",
        include_str!("skeleton/tr/collection.toml"),
        include_str!("skeleton/en/collection.toml"),
    ),
    (
        "content/yazilar/ilk-yazi.typ|content/posts/first-post.typ",
        include_str!("skeleton/tr/post.typ"),
        include_str!("skeleton/en/post.typ"),
    ),
    (
        "tsconfig.json",
        include_str!("skeleton/tr/tsconfig.json"),
        include_str!("skeleton/en/tsconfig.json"),
    ),
    (
        ".gitignore",
        include_str!("skeleton/gitignore"),
        include_str!("skeleton/gitignore"),
    ),
];

/// `typeset create`.
pub(crate) fn create(args: &CreateArgs) -> ExitCode {
    let dir = &args.path;
    let empty = fs::read_dir(dir).map_or(true, |mut entries| entries.next().is_none());
    if !empty {
        return report::setup_error(&format!(
            "`{}` already exists and is not empty; nothing was written",
            dir.display()
        ));
    }
    if !is_language(&args.lang) {
        return report::setup_error(&format!(
            "`{}` is not a language code like `tr`, `en` or `en-US`",
            args.lang
        ));
    }
    let title = dir
        .canonicalize()
        .unwrap_or_else(|_| dir.clone())
        .file_name()
        .map_or_else(
            || "My site".to_owned(),
            |name| name.to_string_lossy().into_owned(),
        );
    let turkish = args.lang == "tr";
    let date = typst_date(today());

    for (paths, tr, en) in SKELETON {
        let (path_tr, path_en) = paths.split_once('|').unwrap_or((paths, paths));
        let (path, text) = if turkish {
            (path_tr, tr)
        } else {
            (path_en, en)
        };
        let text = text
            .replace("{title}", &escape(&title))
            .replace("{lang}", &args.lang)
            .replace("{date}", &date);
        let target = dir.join(path);
        if let Err(err) = write_new(&target, &text) {
            return report::setup_error(&err);
        }
    }
    if let Some(source) = &args.theme {
        let cwd = match crate::root(None) {
            Ok(cwd) => cwd,
            Err(message) => return report::setup_error(&message),
        };
        let installed = typeset_site::install::install(dir, source, &cwd).and_then(|installed| {
            crate::theme_cmd::after_install(dir, &installed, true).map(|()| installed)
        });
        if let Err(message) = installed {
            return report::setup_error(&format!(
                "the site was created, but its theme could not be installed: {message}"
            ));
        }
    }
    let message = format!(
        "created the site `{}`; build it with `typeset build --root {}`\n",
        title,
        dir.display()
    );
    let _ = anstream::stderr().lock().write_all(message.as_bytes());
    ExitCode::SUCCESS
}

/// `typeset new page`.
pub(crate) fn new_page(args: &NewPageArgs) -> ExitCode {
    new_content(&args.path, args.root.as_ref(), false)
}

/// `typeset new collection`.
pub(crate) fn new_collection(args: &NewCollectionArgs) -> ExitCode {
    new_content(&args.path, args.root.as_ref(), true)
}

/// A new page, or with `collection`, a new collection, below `content/`.
fn new_content(path: &str, root: Option<&PathBuf>, collection: bool) -> ExitCode {
    let root = match crate::root(root) {
        Ok(root) => root,
        Err(message) => return report::setup_error(&message),
    };
    if !root.join(CONFIG_FILE).is_file() {
        return report::setup_error(&format!(
            "`{}` has no {CONFIG_FILE}; run this in a site folder or use --root",
            root.display()
        ));
    }
    let Some(relative) = page_path(path) else {
        return report::setup_error(&format!(
            "`{path}` must be a path below `{CONTENT_DIR}/`, like `posts/my-post`"
        ));
    };
    let name = relative
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let title = escape(&humanize(&name));
    let date = typst_date(today());
    let content = root.join(CONTENT_DIR);

    let files: Vec<(PathBuf, String)> = if collection {
        let collection: Vec<String> = relative
            .components()
            .map(|part| typeset_html::slug(&part.as_os_str().to_string_lossy()))
            .collect();
        vec![
            (
                content.join(&relative).join(COLLECTION_FILE),
                format!("title = \"{title}\"\nsort_by = \"date\"\npaginate = 10\n"),
            ),
            (
                content.join(&relative).join("index.typ"),
                format!(
                    "#import \"@typeset/web:0.1.0\": collection\n\n\
                     #metadata((title: \"{title}\"))<frontmatter>\n\n\
                     #for item in collection(\"{}\") [\n  - #link(item.url, item.title)\n]\n",
                    collection.join("/")
                ),
            ),
        ]
    } else {
        // The required fields of the collection's schema.
        let fields = match typeset_site::new_page::fields(&root, &relative, &date) {
            Ok(fields) => fields,
            Err(message) => return report::setup_error(&message),
        };
        vec![(
            content.join(&relative).with_extension("typ"),
            format!(
                "#metadata((\n  title: \"{title}\",\n  date: {date},\n{fields}  \
                 // Remove this line to publish the page.\n  draft: true,\n))<frontmatter>\n\n"
            ),
        )]
    };

    for (path, _) in &files {
        if path.exists() {
            return report::setup_error(&format!(
                "`{}` already exists; nothing was written",
                path.display()
            ));
        }
    }
    for (path, text) in &files {
        if let Err(err) = write_new(path, text) {
            return report::setup_error(&err);
        }
        let message = format!("created `{}`\n", path.display());
        let _ = anstream::stderr().lock().write_all(message.as_bytes());
    }
    ExitCode::SUCCESS
}

/// Writes a new file, creating its folders.
pub(crate) fn write_new(path: &Path, text: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)
            .map_err(|err| format!("cannot create `{}`: {err}", dir.display()))?;
    }
    fs::write(path, text).map_err(|err| format!("cannot write `{}`: {err}", path.display()))
}

/// The page path below `content/`, without `.typ`; `None` if it would leave
/// the content folder.
fn page_path(path: &str) -> Option<PathBuf> {
    let path = path.trim_end_matches('/');
    let path = path.strip_suffix(".typ").unwrap_or(path);
    let path = path.strip_prefix("content/").unwrap_or(path);
    let path = Path::new(path);
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

/// A title from a file name: `my-first_post` → `my first post`. Letters are
/// left as they are: capitalizing depends on the language (Turkish `i` → `İ`).
fn humanize(name: &str) -> String {
    name.replace(['-', '_'], " ").trim().to_owned()
}

/// Escapes a string for TOML and Typst string literals.
fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

fn is_language(code: &str) -> bool {
    let mut parts = code.split('-');
    let primary = parts.next().unwrap_or_default();
    (2..=3).contains(&primary.len())
        && primary.chars().all(|c| c.is_ascii_lowercase())
        && parts.all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric()))
}

/// Today in UTC as `(year, month, day)`, from `SOURCE_DATE_EPOCH` if set.
fn today() -> (String, String, String) {
    let seconds = crate::source_date_epoch()
        .ok()
        .flatten()
        .unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_secs() as i64)
        });
    let stamp = typeset_site::site::utc_timestamp(seconds);
    (
        stamp[0..4].to_owned(),
        stamp[5..7].to_owned(),
        stamp[8..10].to_owned(),
    )
}

/// `datetime(year: 2026, month: 12, day: 1)`.
fn typst_date((year, month, day): (String, String, String)) -> String {
    let number = |text: &str| text.trim_start_matches('0').to_owned();
    format!(
        "datetime(year: {}, month: {}, day: {})",
        number(&year),
        number(&month),
        number(&day)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_paths() {
        assert_eq!(page_path("posts/a"), Some("posts/a".into()));
        assert_eq!(page_path("content/posts/a.typ"), Some("posts/a".into()));
        assert_eq!(page_path("./a/"), Some("a".into()));
        assert_eq!(page_path("../a"), None);
        assert_eq!(page_path("/etc/a"), None);
        assert_eq!(page_path(""), None);
    }

    #[test]
    fn titles() {
        assert_eq!(humanize("my-first_post"), "my first post");
        assert_eq!(humanize("ilk-yazı"), "ilk yazı");
        assert_eq!(escape("a \"b\" \\"), "a \\\"b\\\" \\\\");
    }
}
