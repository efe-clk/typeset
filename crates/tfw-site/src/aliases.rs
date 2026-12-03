//! Redirects from old addresses: the frontmatter field `aliases`.
//!
//! - An alias is a site path (under `base_url`) where the page used to be:
//!   `/old/post/` or `/old/post.html`. A path whose last segment has no
//!   extension gets a trailing `/`.
//! - Each alias gets a small HTML page that sends browsers on (`<meta
//!   http-equiv="refresh">`) and tells search engines where the page is now
//!   (`rel="canonical"`, `noindex`).
//! - All of them are also written as `redir` lines to `_redirects.caddy`,
//!   for a Caddy server to answer with a real 301.

use std::fmt::Write as _;

use crate::config::Config;
use crate::data;
use crate::feeds::xml;
use crate::render::GeneratedFile;
use crate::site::Compilation;

/// The Caddy redirects, at the root of the site.
pub const CADDY_FILE: &str = "_redirects.caddy";

/// An alias as a normalized site path: `/old` → `/old/`.
pub(crate) fn normalize(alias: &str) -> Result<String, String> {
    let wrong = |why: &str| {
        format!(
            "the alias `{alias}` {why}; aliases are site paths like `/old/post/` or \
             `/old/post.html`"
        )
    };
    let Some(path) = alias.strip_prefix('/') else {
        return Err(wrong("does not start with `/`"));
    };
    if path.starts_with('/') {
        return Err(wrong("starts with `//`"));
    }
    if alias
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '?' | '#' | '\\' | '"'))
    {
        return Err(wrong("contains a space, `?`, `#`, `\\` or `\"`"));
    }
    let segments: Vec<&str> = path.trim_end_matches('/').split('/').collect();
    if segments.iter().any(|s| *s == "." || *s == "..") {
        return Err(wrong("contains `.` or `..`"));
    }
    if path.trim_end_matches('/').contains("//") {
        return Err(wrong("contains an empty segment"));
    }
    let last = segments.last().copied().unwrap_or_default();
    if path.is_empty() || path.ends_with('/') || !last.contains('.') {
        let mut out = format!("/{}", path.trim_end_matches('/'));
        if out != "/" {
            out.push('/');
        }
        Ok(out)
    } else {
        Ok(alias.to_owned())
    }
}

/// The redirect pages of every alias, and the Caddy file if there are any.
pub(crate) fn generate(config: &Config, compilation: &Compilation) -> Vec<GeneratedFile> {
    let base = data::base_path(config);
    let mut files = Vec::new();
    let mut caddy = String::new();
    for page in &compilation.pages {
        let target = config
            .base_url
            .join(page.url.trim_start_matches('/'))
            .map(String::from)
            .unwrap_or_default();
        for alias in &page.meta.aliases {
            // Checked when the page was compiled.
            let Ok(alias) = normalize(alias) else {
                continue;
            };
            let _ = writeln!(caddy, "redir {base}{alias} {base}{} permanent", page.url);
            let target = xml(&target);
            files.push(GeneratedFile {
                url: if alias.ends_with('/') {
                    format!("{alias}index.html")
                } else {
                    alias.clone()
                },
                data: format!(
                    "<!doctype html>\n<html lang=\"{lang}\">\n<head>\n<meta charset=\"utf-8\">\n\
                     <title>{target}</title>\n<link rel=\"canonical\" href=\"{target}\">\n\
                     <meta name=\"robots\" content=\"noindex\">\n\
                     <meta http-equiv=\"refresh\" content=\"0; url={target}\">\n</head>\n\
                     <body>\n<p><a href=\"{target}\">{target}</a></p>\n</body>\n</html>\n",
                    lang = xml(&page.source.lang),
                ),
                origin: format!(
                    "alias `{alias}` of {}",
                    crate::site::slash_path(&page.source.path)
                ),
            });
        }
    }
    if !caddy.is_empty() {
        files.push(GeneratedFile {
            url: format!("/{CADDY_FILE}"),
            data: caddy,
            origin: format!("generated {CADDY_FILE}"),
        });
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_aliases() {
        assert_eq!(normalize("/old").unwrap(), "/old/");
        assert_eq!(normalize("/old/post/").unwrap(), "/old/post/");
        assert_eq!(normalize("/old/post.html").unwrap(), "/old/post.html");
        assert_eq!(normalize("/v1.2/").unwrap(), "/v1.2/");
        for bad in [
            "old/",
            "//x.org/a/",
            "/a/../b/",
            "/a b/",
            "/a?b",
            "/a#b",
            "/a//b/",
            "/./",
        ] {
            assert!(normalize(bad).is_err(), "{bad}");
        }
    }
}
