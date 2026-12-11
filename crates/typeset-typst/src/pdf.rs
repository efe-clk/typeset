//! PDF versions of pages, with Typst's own PDF export.
//!
//! The page is not compiled on its own but included by a small main file
//! that tfw writes ([`wrapper`]):
//!
//! - the document's title, authors, keywords and date come from the page's
//!   data (`page()` of `@typeset/web`);
//! - links between pages become full URLs: `page-link`s by the targets the
//!   site resolved, root-relative links (`"/about/"`) by `base_url`; a link
//!   to a page that is not published keeps only its text;
//! - the template lays the page out: `template` of the site's or theme's
//!   `templates/pdf.typ`, else `pdf-template` of `@typeset/web`;
//! - then the page itself, so its relative paths work as on the web.
//!
//! The PDF is tagged (accessible) and reproducible: its identifier comes
//! from the page's URL, and it carries no creation time of its own.

use std::fmt::Write as _;
use std::path::Path;

use comemo::Track;
use typst_library::World;
use typst_library::engine::{Sink, Traced};
use typst_library::foundations::Smart;
use typst_pdf::PdfOptions;

use crate::diag::{self, Diagnostic};
use crate::engine::{compile_impl, language_styles};
use crate::guard::catch_panic;
use crate::image::Rendered;
use crate::world::{Environment, GENERATED_MAIN, PageWorld, SiteData};

/// What to make a PDF of.
#[derive(Debug, Clone, Copy)]
pub struct PdfRequest<'a> {
    /// The page's source file, relative to the project root.
    pub page: &'a Path,
    /// The template file (`templates/pdf.typ`), relative to the project
    /// root; `None` for the built-in layout.
    pub template: Option<&'a Path>,
    /// The page's site data, as for compiling the page.
    pub data: &'a SiteData,
    /// `page-link` targets as written (`tfw-page:first.typ`) and the full
    /// URLs they lead to.
    pub links: &'a [(String, String)],
    /// The site's `base_url`, ending in `/`.
    pub base_url: &'a str,
    /// A stable name of the document (its URL), for the PDF's identifier.
    pub ident: &'a str,
}

impl Environment {
    /// Makes the PDF version of a page.
    pub fn render_pdf(&self, request: &PdfRequest<'_>) -> Rendered {
        let what = format!("while making the PDF of `{}`", request.page.display());
        catch_panic(&what, || self.render_pdf_unguarded(request))
            .unwrap_or_else(|error| Rendered::crashed(*error))
    }

    fn render_pdf_unguarded(&self, request: &PdfRequest<'_>) -> Rendered {
        let failed = |message: String| Rendered {
            output: Err(vec![Diagnostic::error(message)]),
            warnings: Vec::new(),
            dependencies: Vec::new(),
            read_site: false,
            read_index: false,
            used_today: false,
        };
        let page = match project_path(self, request.page) {
            Some(path) => path,
            None => {
                return failed(format!(
                    "`{}` is not inside the project root",
                    request.page.display()
                ));
            }
        };
        let template = match request.template.map(|path| project_path(self, path)) {
            None => None,
            Some(Some(path)) => Some(path),
            Some(None) => {
                return failed(format!(
                    "`{}` is not inside the project root",
                    request.template.unwrap_or(Path::new("")).display()
                ));
            }
        };
        let text = wrapper(&page, template.as_deref(), request.links, request.base_url);
        let world = PageWorld::generated(self, text, request.data);
        let mut sink = Sink::new();
        let styles = language_styles(request.data.lang.as_deref());
        let output = compile_impl::<typst_layout::PagedDocument>(
            (&world as &dyn World).track(),
            Traced::default().track(),
            &mut sink,
            &styles,
        );
        let output = output.and_then(|document| {
            let options = PdfOptions {
                ident: Smart::Custom(request.ident.to_owned()),
                ..PdfOptions::default()
            };
            typst_pdf::pdf(&document, &options)
        });
        let dependencies = if output.is_ok() {
            world.dependencies()
        } else {
            Vec::new()
        };
        Rendered {
            output: output.map_err(|errors| without_main(diag::convert(&world, errors))),
            warnings: without_main(diag::convert(&world, {
                let mut warnings = sink.warnings();
                warnings.extend(world.old_namespace_warnings());
                warnings
            })),
            dependencies,
            read_site: world.read_site(),
            read_index: world.read_pages(),
            used_today: world.used_today(),
        }
    }
}

/// Problems found in the main file tfw wrote, such as a template without
/// `template`: its lines mean nothing to the user, and their messages say
/// what is wrong.
fn without_main(mut diagnostics: Vec<Diagnostic>) -> Vec<Diagnostic> {
    let main = GENERATED_MAIN.trim_start_matches('/');
    for diagnostic in &mut diagnostics {
        if diagnostic
            .location
            .as_ref()
            .is_some_and(|location| location.file == main)
        {
            diagnostic.location = None;
            if let Some(message) = diagnostic.message.strip_prefix("assertion failed: ") {
                diagnostic.message = message.to_owned();
            }
        }
    }
    diagnostics
}

/// `path` (relative to the root, or absolute inside it) as a path from the
/// project root with `/` separators: `/content/news/first.typ`.
fn project_path(env: &Environment, path: &Path) -> Option<String> {
    let absolute = env.root().join(path);
    let relative = absolute
        .strip_prefix(env.root())
        .ok()
        .map(Path::to_owned)
        .or_else(|| {
            let real = std::fs::canonicalize(&absolute).ok()?;
            real.strip_prefix(env.root()).ok().map(Path::to_owned)
        })?;
    let mut out = String::new();
    for component in relative.components() {
        match component {
            std::path::Component::Normal(part) => {
                out.push('/');
                out.push_str(part.to_str()?);
            }
            std::path::Component::CurDir => {}
            _ => return None,
        }
    }
    Some(out)
}

/// The main file that makes the PDF of the page at `page` (a path from the
/// project root).
fn wrapper(page: &str, template: Option<&str>, links: &[(String, String)], base: &str) -> String {
    let mut out = String::from("#import \"@typeset/web:0.1.0\" as tfw\n");
    match template {
        Some(path) => {
            let message = format!(
                "`{}` must define `template(body)`, the function that lays out a page",
                path.trim_start_matches('/')
            );
            let _ = writeln!(
                out,
                "#import {} as tfw-template\n\
                 #assert(\"template\" in dictionary(tfw-template), message: {})\n\
                 #let template = tfw-template.template",
                string(path),
                string(&message)
            );
        }
        None => out.push_str("#let template = tfw.pdf-template\n"),
    }
    out.push_str(
        "#let tfw-data = tfw.page()\n\
         #set document(\n  \
           title: tfw-data.at(\"title\", default: none),\n  \
           author: tfw-data.at(\"authors\", default: ()),\n  \
           keywords: tfw-data.at(\"terms\", default: (:)).values().flatten(),\n  \
           date: tfw-data.at(\"date\", default: none),\n\
         )\n",
    );
    out.push_str("#let tfw-links = (");
    for (target, url) in links {
        let _ = write!(out, "{}: {}, ", string(target), string(url));
    }
    if links.is_empty() {
        out.push(':');
    }
    out.push_str(")\n");
    let _ = writeln!(out, "#let tfw-base = {}", string(base));
    out.push_str(
        "#show link: it => {\n  \
           if type(it.dest) != str { return it }\n  \
           if it.dest in tfw-links { return link(tfw-links.at(it.dest), it.body) }\n  \
           if it.dest.starts-with(\"tfw-page:\") { return it.body }\n  \
           if it.dest.starts-with(\"/\") and not it.dest.starts-with(\"//\") {\n    \
             return link(tfw-base + it.dest.slice(1), it.body)\n  \
           }\n  \
           it\n\
         }\n",
    );
    out.push_str("#show: template\n");
    let _ = writeln!(out, "#include {}", string(page));
    out
}

/// A Typst string literal.
fn string(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_are_escaped() {
        assert_eq!(string(r#"a "b" \c"#), r#""a \"b\" \\c""#);
    }

    #[test]
    fn the_wrapper_includes_the_page_last() {
        let text = wrapper(
            "/content/a.typ",
            Some("/templates/pdf.typ"),
            &[("tfw-page:b.typ".into(), "https://x.org/b/".into())],
            "https://x.org/",
        );
        assert!(text.contains("#import \"/templates/pdf.typ\" as tfw-template\n"));
        assert!(text.contains("(\"tfw-page:b.typ\": \"https://x.org/b/\", )"));
        assert!(text.ends_with("#show: template\n#include \"/content/a.typ\"\n"));
        assert!(wrapper("/a.typ", None, &[], "/").contains("#let tfw-links = (:)\n"));
    }
}
