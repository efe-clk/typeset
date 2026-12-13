//! Small changes to a page's source, for the admin panel. They touch only the
//! bytes they are about: the rest stays as its author wrote it.

use std::ops::Range;

use typst_syntax::{LinkedNode, Source, SyntaxKind, ast};

use crate::diag::{self, SourceLocation};
use crate::field;

/// `value` as a string in Typst, with its quotes.
pub fn string_literal(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

/// `text` with its frontmatter field `name` set to `code`, a value in Typst.
/// A page without frontmatter gets one. `None` if its frontmatter is not a
/// dictionary written there (`#metadata(variable)`).
pub fn set_frontmatter(text: &str, name: &str, code: &str) -> Option<String> {
    let source = Source::detached(text);
    let Some(call) = field::frontmatter_call(&LinkedNode::new(source.root())) else {
        return Some(format!(
            "#metadata((\n  {name}: {code},\n))<frontmatter>\n\n{text}"
        ));
    };
    let dict = field::dictionary(&call)?;
    if let Some((_, entry)) = field::entry(&dict, name) {
        let value = field::values(&entry).last()?;
        return Some(replaced(text, value.range(), code));
    }
    let children: Vec<LinkedNode<'_>> = dict.children().collect();
    let Some(last) = children.iter().rposition(field::is_value) else {
        return Some(replaced(text, dict.range(), &format!("({name}: {code})")));
    };
    // The comma after the last entry and a comment beside it stay with it.
    let end = children[last].range().end;
    let mut after = end;
    let mut comma = false;
    for child in &children[last + 1..] {
        match child.kind() {
            SyntaxKind::Comma => comma = true,
            SyntaxKind::LineComment | SyntaxKind::BlockComment => {}
            SyntaxKind::Space if !child.leaf_text().contains('\n') => continue,
            _ => break,
        }
        after = child.range().end;
    }
    let kept = &text[end..after];
    let comma = if comma { "" } else { "," };
    // On a line of its own if the last entry is, with its indentation.
    let indent = children[..last].last().and_then(|space| {
        let space = space.leaf_text();
        space.rfind('\n').map(|at| space[at..].to_owned())
    });
    let added = match indent {
        Some(indent) => format!("{comma}{kept}{indent}{name}: {code},"),
        None => format!("{comma}{kept} {name}: {code}"),
    };
    Some(replaced(text, end..after, &added))
}

/// The file of the image that the call at `line` and `column` shows, as it is
/// written there; `None` if it is not (`image(path)`).
pub fn image_path(text: &str, line: usize, column: usize) -> Option<String> {
    let source = Source::detached(text);
    let at = source.lines().line_column_to_byte(line - 1, column - 1)?;
    calls(&LinkedNode::new(source.root()))
        .into_iter()
        .find(|call| call.range().start == at)
        .and_then(|call| Some(first_string(&call)?.1))
}

/// `text` with `alt` as the alternative text of the image `path`: of the call
/// without one that is closest to `line` and `column`. `None` if there is no
/// such call.
pub fn set_image_alt(
    text: &str,
    path: &str,
    (line, column): (usize, usize),
    alt: &str,
) -> Option<String> {
    let source = Source::detached(text);
    let lines = source.lines();
    let at = lines
        .line_column_to_byte(line.saturating_sub(1), column.saturating_sub(1))
        .unwrap_or(text.len());
    let (call, name) = calls(&LinkedNode::new(source.root()))
        .into_iter()
        .filter_map(|call| {
            let (name, written) = first_string(&call)?;
            (written == path).then_some((call, name))
        })
        .min_by_key(|(call, _)| call.range().start.abs_diff(at))?;
    let alt = string_literal(alt);
    // `alt: none` is as good as nothing.
    let args = call
        .children()
        .find(|node| node.kind() == SyntaxKind::Args)?;
    match field::entry(&args, "alt") {
        Some((_, entry)) => {
            let value = field::values(&entry).last()?;
            (value.kind() == SyntaxKind::None).then(|| replaced(text, value.range(), &alt))
        }
        None => {
            let end = name.range().end;
            Some(replaced(text, end..end, &format!(", alt: {alt}")))
        }
    }
}

/// Where the strings that are one of `values` are written in `text`, the
/// source `file`.
pub fn string_locations(file: &str, text: &str, values: &[&str]) -> Vec<SourceLocation> {
    let source = Source::detached(text);
    strings(&LinkedNode::new(source.root()), values)
        .into_iter()
        .filter_map(|range| diag::location(&source, range, file.to_owned()))
        .collect()
}

/// `text` with the strings that are one of `values` replaced by `new`; `None`
/// if there are none.
pub fn replace_strings(text: &str, values: &[&str], new: &str) -> Option<String> {
    let source = Source::detached(text);
    let found = strings(&LinkedNode::new(source.root()), values);
    let new = string_literal(new);
    (!found.is_empty()).then(|| {
        let mut out = text.to_owned();
        for range in found.into_iter().rev() {
            out.replace_range(range, &new);
        }
        out
    })
}

fn replaced(text: &str, range: Range<usize>, new: &str) -> String {
    format!("{}{new}{}", &text[..range.start], &text[range.end..])
}

/// The function calls in the order they are written, outer ones first.
fn calls<'a>(node: &LinkedNode<'a>) -> Vec<LinkedNode<'a>> {
    let mut found = Vec::new();
    if node.kind() == SyntaxKind::FuncCall {
        found.push(node.clone());
    }
    for child in node.children() {
        found.extend(calls(&child));
    }
    found
}

/// The first argument of `call` if it is a string, and its value.
fn first_string<'a>(call: &LinkedNode<'a>) -> Option<(LinkedNode<'a>, String)> {
    let args = call
        .children()
        .find(|node| node.kind() == SyntaxKind::Args)?;
    let first = field::values(&args).next()?;
    let value = first.cast::<ast::Str<'_>>()?.get().to_string();
    Some((first, value))
}

/// The places of the strings that are one of `values`.
fn strings(node: &LinkedNode<'_>, values: &[&str]) -> Vec<Range<usize>> {
    if let Some(string) = node.cast::<ast::Str<'_>>() {
        let found = values.contains(&string.get().as_str());
        return found.then(|| node.range()).into_iter().collect();
    }
    node.children()
        .flat_map(|child| strings(&child, values))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_gets_another_value() {
        let set = |text: &str| set_frontmatter(text, "summary", "\"S\"").unwrap();
        assert_eq!(
            set("#metadata((title: \"A\", summary: \"old\"))<frontmatter>\nText"),
            "#metadata((title: \"A\", summary: \"S\"))<frontmatter>\nText"
        );
        assert_eq!(
            set("#metadata((\n  summary: [*a*, b], // note\n  title: \"A\"\n))<frontmatter>"),
            "#metadata((\n  summary: \"S\", // note\n  title: \"A\"\n))<frontmatter>"
        );
    }

    #[test]
    fn a_missing_field_is_added() {
        let set = |text: &str| set_frontmatter(text, "summary", "\"S\"").unwrap();
        for (before, after) in [
            ("((title: \"A\"))", "((title: \"A\", summary: \"S\"))"),
            ("((title: \"A\", ))", "((title: \"A\", summary: \"S\" ))"),
            ("((:))", "((summary: \"S\"))"),
            (
                "((\n  title: \"A\",\n  draft: true,\n))",
                "((\n  title: \"A\",\n  draft: true,\n  summary: \"S\",\n))",
            ),
            (
                "((\n    title: \"A\" // no comma\n))",
                "((\n    title: \"A\", // no comma\n    summary: \"S\",\n))",
            ),
            (
                "((\n  title: \"A\", // a title\n  // the end\n))",
                "((\n  title: \"A\", // a title\n  summary: \"S\",\n  // the end\n))",
            ),
            (
                "((..base, title: \"A\",\n   draft: true))",
                "((..base, title: \"A\",\n   draft: true,\n   summary: \"S\",))",
            ),
        ] {
            let page = |call: &str| format!("Önce\n#metadata{call}<frontmatter>\nSonra");
            assert_eq!(set(&page(before)), page(after));
        }
        // Without a frontmatter.
        assert_eq!(
            set("= Hi\n"),
            "#metadata((\n  summary: \"S\",\n))<frontmatter>\n\n= Hi\n"
        );
    }

    #[test]
    fn a_frontmatter_from_elsewhere_is_left_alone() {
        let text = "#let f = (title: 1)\n#metadata(f)<frontmatter>";
        assert_eq!(set_frontmatter(text, "summary", "1"), None);
    }

    #[test]
    fn images_get_an_alternative_text() {
        let text = "#image(\"a.png\")\n#figure(image(\"a.png\", width: 50%), caption: [A])\n\
                    #image(\"b.png\", alt: none)\n#let photo(path) = image(path)\n#photo(\"c.png\")";
        assert_eq!(image_path(text, 1, 2).as_deref(), Some("a.png"));
        assert_eq!(image_path(text, 2, 9).as_deref(), Some("a.png"));
        assert_eq!(image_path(text, 4, 20), None);
        let set = |path, at| set_image_alt(text, path, at, "Bir \"kedi\"");
        let line =
            |text: Option<String>, n: usize| text.unwrap().lines().nth(n - 1).unwrap().to_owned();
        assert_eq!(
            line(set("a.png", (1, 2)), 1),
            r#"#image("a.png", alt: "Bir \"kedi\"")"#
        );
        // The file changed a little since: the closest call is meant.
        assert_eq!(
            line(set("a.png", (2, 3)), 2),
            r#"#figure(image("a.png", alt: "Bir \"kedi\"", width: 50%), caption: [A])"#
        );
        assert_eq!(
            line(set("b.png", (3, 2)), 3),
            r#"#image("b.png", alt: "Bir \"kedi\"")"#
        );
        assert_eq!(set("d.png", (1, 2)), None);
    }

    #[test]
    fn strings_are_found_and_replaced() {
        let text = "#link(\"/eski/\")[a] #let x = \"/eski/\"\n\"/eski/\" #link(\"/eski/b/\")[b]";
        let at = string_locations("a.typ", text, &["/eski/"]);
        let places: Vec<(usize, usize, usize)> = at
            .iter()
            .map(|at| (at.line, at.column, at.length))
            .collect();
        assert_eq!(places, [(1, 7, 8), (1, 29, 8)]);
        assert_eq!(
            replace_strings(text, &["/eski/", "/eski/b/"], "/yeni/").unwrap(),
            "#link(\"/yeni/\")[a] #let x = \"/yeni/\"\n\"/eski/\" #link(\"/yeni/\")[b]"
        );
        assert_eq!(replace_strings(text, &["/x/"], "/y/"), None);
    }
}
