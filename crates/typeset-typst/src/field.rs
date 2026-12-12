//! Where a field of the frontmatter is written, found in the syntax tree.

use typst_library::World;
use typst_syntax::{LinkedNode, Source, Span, SyntaxKind};

use crate::diag::{self, SourceLocation};

/// The place of a frontmatter field in the source `text` of a page: of the
/// field's name, of an item of an array (`["tags", "1"]`), or of the closest
/// field around it that is written. Without one (the field is missing, or
/// its value comes from a variable), the place of the `#metadata(…)` call.
/// `None` if the page has no `#metadata(…)<frontmatter>` of its own.
pub fn frontmatter_location(file: &str, text: &str, field: &[String]) -> Option<SourceLocation> {
    let source = Source::detached(text);
    let call = frontmatter_call(&LinkedNode::new(source.root()))?;
    let range = find(&call, field).map_or_else(|| call.range(), |node| node.range());
    diag::location(&source, range, file.to_owned())
}

/// Syntax errors in a text that is to be shown as Typst markup.
pub fn markup_error(text: &str) -> Option<String> {
    let (errors, _) = typst_syntax::parse(text).errors_and_warnings();
    errors.first().map(|error| error.message.to_string())
}

/// The span of a field of the `metadata` call at `call`, like
/// [`frontmatter_location`].
pub(crate) fn span(world: &dyn World, call: Span, field: &[String]) -> Option<Span> {
    let source = world.source(call.id()?).ok()?;
    let call = source.find(call)?;
    find(&call, field).map(|node| node.span())
}

/// `text` up to the end of its frontmatter; `None` if it has none.
pub(crate) fn head(text: &str) -> Option<&str> {
    let source = Source::detached(text);
    let call = frontmatter_call(&LinkedNode::new(source.root()))?;
    let label = call.next_sibling()?;
    text.get(..label.range().end)
}

/// The call in front of the label `<frontmatter>`.
fn frontmatter_call<'a>(node: &LinkedNode<'a>) -> Option<LinkedNode<'a>> {
    if node.kind() == SyntaxKind::Label && node.leaf_text() == "<frontmatter>" {
        return node
            .prev_sibling()
            .filter(|call| call.kind() == SyntaxKind::FuncCall);
    }
    node.children().find_map(|child| frontmatter_call(&child))
}

/// The innermost written part of `field` in the dictionary `call` is called
/// with; `None` if not even its first name is there.
fn find<'a>(call: &LinkedNode<'a>, field: &[String]) -> Option<LinkedNode<'a>> {
    let args = call
        .children()
        .find(|child| child.kind() == SyntaxKind::Args)?;
    let mut value = values(&args).next()?;
    let mut found = None;
    for name in field {
        while value.kind() == SyntaxKind::Parenthesized {
            value = values(&value).next()?;
        }
        match value.kind() {
            SyntaxKind::Dict => {
                let entry = value.children().find_map(|entry| {
                    let key = entry.children().next()?;
                    let matches = match entry.kind() {
                        SyntaxKind::Named => key.leaf_text() == name,
                        // `"my-field": …`
                        SyntaxKind::Keyed => {
                            key.leaf_text().trim_matches('"') == name
                                && key.kind() == SyntaxKind::Str
                        }
                        _ => false,
                    };
                    matches.then_some((key, entry))
                });
                let Some((key, entry)) = entry else { break };
                found = Some(key);
                let Some(inner) = values(&entry).last() else {
                    break;
                };
                value = inner;
            }
            SyntaxKind::Array => {
                let item = name.parse().ok().and_then(|i| values(&value).nth(i));
                let Some(item) = item else { break };
                found = Some(item.clone());
                value = item;
            }
            _ => break,
        }
    }
    found
}

/// The children that are not punctuation, spaces or comments.
fn values<'a>(node: &LinkedNode<'a>) -> impl Iterator<Item = LinkedNode<'a>> + use<'a> {
    node.children().filter(|child| {
        !child.kind().is_trivia()
            && !matches!(
                child.kind(),
                SyntaxKind::LeftParen
                    | SyntaxKind::RightParen
                    | SyntaxKind::Comma
                    | SyntaxKind::Colon
            )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(text: &str, field: &[&str]) -> Option<(usize, usize, String)> {
        let field: Vec<String> = field.iter().map(|&name| name.to_owned()).collect();
        let at = frontmatter_location("a.typ", text, &field)?;
        let shown = at.line_text.chars().skip(at.column - 1).take(at.length);
        Some((at.line, at.column, shown.collect()))
    }

    #[test]
    fn fields_are_found() {
        let text = "Ön söz\n#metadata((\n  title: \"A\", // title\n  \"my-field\": (1, (x: 2)),\n  \
                    list: ((\"b\")),\n))<frontmatter>\n";
        let at = |line, column, shown: &str| Some((line, column, shown.to_owned()));
        assert_eq!(place(text, &["title"]), at(3, 3, "title"));
        assert_eq!(place(text, &["my-field"]), at(4, 3, "\"my-field\""));
        assert_eq!(place(text, &["my-field", "0"]), at(4, 16, "1"));
        assert_eq!(place(text, &["my-field", "1", "x"]), at(4, 20, "x"));
        assert_eq!(place(text, &["my-field", "7"]), at(4, 3, "\"my-field\""));
        assert_eq!(place(text, &["list", "0"]), at(5, 3, "list"));
        assert_eq!(place(text, &["none"]), at(2, 2, "metadata(("));
    }

    #[test]
    fn a_frontmatter_from_elsewhere() {
        let call = "#let f = (title: 1)\n#metadata(f)<frontmatter>";
        assert_eq!(
            place(call, &["title"]),
            Some((2, 2, "metadata(f)".to_owned()))
        );
        assert_eq!(place("#include \"a.typ\"", &["title"]), None);
        assert_eq!(place("#metadata((a: 1))<other>", &["a"]), None);
    }

    #[test]
    fn markup_is_checked() {
        assert_eq!(markup_error("*a* and $x^2$"), None);
        assert_eq!(markup_error("*a"), Some("unclosed delimiter".into()));
    }
}
