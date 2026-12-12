//! Syntax highlighting with CSS classes.
//!
//! Every language, Typst included, is highlighted into TextMate scopes, and
//! each scope becomes classes the way syntect names them: `keyword.control`
//! turns into `hl-keyword hl-control`. One theme stylesheet (see
//! [`highlight_css`]) therefore covers every language. Typst code is parsed
//! by Typst itself; other languages use the syntax set Typst ships (from
//! `bat`), plus syntaxes the document adds with `raw(syntaxes: ..)`.

use std::fmt::Write as _;
use std::sync::{Arc, LazyLock};

use syntect::highlighting::{Theme, ThemeSet};
use syntect::html::{ClassStyle, css_for_theme_with_class_style};
use syntect::parsing::{
    ParseState, ScopeStack, ScopeStackOp, SyntaxDefinition, SyntaxSet, SyntaxSetBuilder,
};
use typeset_html::{Element, Node};
use typst_library::foundations::Bytes;
use typst_library::text::RAW_SYNTAXES;
use typst_syntax::{LinkedNode, SyntaxNode};

/// Prefix of all highlighting classes.
const PREFIX: &str = "hl-";
/// Class of a highlighted code block; themes give it their colors.
pub(crate) const CODE_CLASS: &str = "hl-code";

/// Highlights `text` written in `lang`. `extra` are syntaxes added by the
/// document; they take precedence over the built-in ones. Returns `None` if
/// the language is unknown.
pub(crate) fn highlight(text: &str, lang: &str, extra: &[Arc<SyntaxSet>]) -> Option<Vec<Node>> {
    let lang = lang.to_lowercase();
    let root = match lang.as_str() {
        "typ" | "typst" => typst_syntax::parse(text),
        "typc" => typst_syntax::parse_code(text),
        "typm" => typst_syntax::parse_math(text),
        _ => return highlight_syntect(text, &lang, extra),
    };
    Some(highlight_typst(&root))
}

/// Typst's own highlighter, mapped to the TextMate scopes it documents.
fn highlight_typst(root: &SyntaxNode) -> Vec<Node> {
    fn walk(node: &LinkedNode<'_>, out: &mut Vec<Node>) {
        let tag = typst_syntax::highlight(node).filter(|&tag| tag != typst_syntax::Tag::Error);
        let mut children = Vec::new();
        let text = node.leaf_text();
        if text.is_empty() {
            for child in node.children() {
                walk(&child, &mut children);
            }
        } else {
            push_text(&mut children, text);
        }
        match tag {
            Some(tag) => out.push(span(tag.tm_scope()).children(children).into()),
            None => {
                for child in children {
                    match child {
                        Node::Text(text) => push_text(out, &text),
                        other => out.push(other),
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    walk(&LinkedNode::new(root), &mut out);
    out
}

/// syntect: parses line by line and nests a `<span>` per scope.
fn highlight_syntect(text: &str, lang: &str, extra: &[Arc<SyntaxSet>]) -> Option<Vec<Node>> {
    let (set, syntax) = extra
        .iter()
        .map(|set| &**set)
        .chain(std::iter::once(&*RAW_SYNTAXES))
        .find_map(|set| set.find_syntax_by_token(lang).map(|syntax| (set, syntax)))?;

    let mut state = ParseState::new(syntax);
    let mut scopes = ScopeStack::new();
    // Open elements: the bottom one collects the result.
    let mut open = vec![Element::new("span")];
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            push_text_to(&mut open, "\n");
        }
        // On a parse error, show the rest of the line unhighlighted.
        let ops = state.parse_line(line, set).unwrap_or_default();
        let mut pos = 0;
        for (index, op) in ops {
            push_text_to(&mut open, &line[pos..index]);
            pos = index;
            apply(&mut open, &mut scopes, &op);
        }
        push_text_to(&mut open, &line[pos..]);
    }
    while open.len() > 1 {
        close(&mut open);
    }
    let root = open.pop().expect("root element");
    Some(root.child_nodes().to_vec())
}

/// Applies a scope stack change to the open elements.
fn apply(open: &mut Vec<Element>, scopes: &mut ScopeStack, op: &ScopeStackOp) {
    let before = scopes.len();
    if scopes.apply(op).is_err() {
        return;
    }
    // Unwind to the common prefix, then open the new scopes. `Restore`
    // and `Clear` can change several levels at once.
    let common = match op {
        ScopeStackOp::Push(_) => before,
        _ => scopes.len().min(before),
    };
    for _ in common..before {
        close(open);
    }
    for scope in &scopes.as_slice()[common.min(scopes.len())..] {
        open.push(span(&scope.build_string()));
    }
}

/// Closes the innermost open element, dropping it if it is empty.
fn close(open: &mut Vec<Element>) {
    if open.len() <= 1 {
        return;
    }
    let element = open.pop().expect("checked above");
    if !element.child_nodes().is_empty() {
        let parent = open.last_mut().expect("checked above");
        parent.child_nodes_mut().push(element.into());
    }
}

fn push_text_to(open: &mut [Element], text: &str) {
    if let Some(top) = open.last_mut() {
        push_text(top.child_nodes_mut(), text);
    }
}

/// Appends text, merging it with a preceding text node.
fn push_text(nodes: &mut Vec<Node>, text: &str) {
    if text.is_empty() {
        return;
    }
    if let Some(Node::Text(prev)) = nodes.last_mut() {
        prev.push_str(text);
    } else {
        nodes.push(Node::Text(text.to_owned()));
    }
}

/// A `<span>` with the classes of a scope like `keyword.control.rust`.
fn span(scope: &str) -> Element {
    let classes: Vec<String> = scope
        .split('.')
        .map(|atom| format!("{PREFIX}{atom}"))
        .collect();
    Element::new("span").attr("class", classes.join(" "))
}

/// Builds a syntax set from a `.sublime-syntax` file. Memoized, since the
/// same file is used by every code block of a document.
#[comemo::memoize]
pub(crate) fn load_syntax(data: &Bytes) -> Result<Arc<SyntaxSet>, String> {
    let text = data.as_str().map_err(|err| err.to_string())?;
    let syntax = SyntaxDefinition::load_from_str(text, false, None).map_err(|e| e.to_string())?;
    let mut builder = SyntaxSetBuilder::new();
    builder.add(syntax);
    Ok(Arc::new(builder.build()))
}

/// The bundled color themes (from `bat`, via `two-face`).
static THEMES: LazyLock<ThemeSet> = LazyLock::new(|| two_face::theme::extra().into());

/// Names of the bundled color themes, for [`highlight_css`].
pub fn highlight_themes() -> Vec<&'static str> {
    let mut names: Vec<&str> = THEMES.themes.keys().map(String::as_str).collect();
    names.sort_unstable();
    names
}

/// A stylesheet for highlighted code: the `light` theme, and the `dark` one
/// (if any) for visitors whose system prefers a dark color scheme. Returns
/// `None` if a theme name is unknown.
///
/// With both, each applies in its own scheme only: the themes do not colour
/// the same scopes, and a light theme's dark text left over in the dark
/// scheme could not be read.
pub fn highlight_css(light: &str, dark: Option<&str>) -> Option<String> {
    let light = theme_css(THEMES.themes.get(light)?)?;
    let Some(dark) = dark else {
        return Some(light);
    };
    let dark = theme_css(THEMES.themes.get(dark)?)?;
    let mut css = String::new();
    for (scheme, rules) in [("light", light), ("dark", dark)] {
        if !css.is_empty() {
            css.push('\n');
        }
        let _ = writeln!(css, "@media (prefers-color-scheme: {scheme}) {{");
        for line in rules.lines() {
            if !line.is_empty() {
                css.push_str("  ");
            }
            css.push_str(line);
            css.push('\n');
        }
        css.push_str("}\n");
    }
    Some(css)
}

fn theme_css(theme: &Theme) -> Option<String> {
    css_for_theme_with_class_style(theme, ClassStyle::SpacedPrefixed { prefix: PREFIX }).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(nodes: Vec<Node>) -> String {
        typeset_html::serialize(&nodes)
    }

    #[test]
    fn class_names_match_the_stylesheet() {
        let element = span("keyword.control.rust");
        assert_eq!(
            element.get_attr("class"),
            Some("hl-keyword hl-control hl-rust")
        );
    }

    #[test]
    fn highlights_rust() {
        let html = render(highlight("fn main() {}", "rust", &[]).unwrap());
        assert!(
            html.contains(r#"<span class="hl-storage hl-type hl-function hl-rust">fn</span>"#),
            "{html}"
        );
        assert!(
            html.contains(r#"<span class="hl-entity hl-name hl-function hl-rust">main</span>"#),
            "{html}"
        );
    }

    #[test]
    fn highlights_typst() {
        let html = render(highlight("#let x = 1", "typ", &[]).unwrap());
        assert!(
            html.contains(r#"<span class="hl-keyword hl-typst">"#),
            "{html}"
        );
        assert!(
            html.contains(r#"<span class="hl-constant hl-numeric hl-typst">1</span>"#),
            "{html}"
        );
    }

    #[test]
    fn unknown_language() {
        assert!(highlight("x", "no-such-language", &[]).is_none());
    }

    #[test]
    fn keeps_the_text() {
        let text = "fn main() {\n    println!(\"<&>\");\n}\n";
        let nodes = highlight(text, "rust", &[]).unwrap();
        fn collect(nodes: &[Node], out: &mut String) {
            for node in nodes {
                match node {
                    Node::Text(text) => out.push_str(text),
                    Node::Element(element) => collect(element.child_nodes(), out),
                    Node::Raw(_) => unreachable!(),
                }
            }
        }
        let mut out = String::new();
        collect(&nodes, &mut out);
        assert_eq!(out, text);
    }

    #[test]
    fn stylesheet_has_light_and_dark_themes() {
        let css = highlight_css("InspiredGitHub", Some("OneHalfDark")).unwrap();
        assert!(css.contains(".hl-code"), "{css}");
        assert!(css.contains("@media (prefers-color-scheme: dark)"), "{css}");
        // Nothing of the light theme is left in the dark scheme.
        assert!(
            css.starts_with("@media (prefers-color-scheme: light) {"),
            "{css}"
        );
        assert!(highlight_css("no such theme", None).is_none());
    }
}
