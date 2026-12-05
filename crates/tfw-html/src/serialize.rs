//! Serialization of the DOM to an HTML string.
//!
//! Formatting rule: a newline is placed between sibling nodes when both are
//! block-level elements, and inside an element whose first or last child is
//! block-level. Whitespace at those positions is not rendered by browsers, so
//! the output stays readable without changing what the page looks like.
//! Nothing is inserted inside `<pre>`.

use crate::dom::{Element, Node};

/// Serializes nodes to an HTML string.
pub fn serialize(nodes: &[Node]) -> String {
    let mut out = String::new();
    write_nodes(&mut out, nodes, false);
    out
}

/// Escapes text content: `&`, `<` and `>`. Line breaks become `\n`, as a
/// browser would read them.
pub fn escape_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    push_escaped(&mut out, text, false);
    out
}

/// Escapes a double-quoted attribute value: `&`, `<`, `>` and `"`. Line
/// breaks become `\n`.
pub fn escape_attr(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    push_escaped(&mut out, value, true);
    out
}

fn push_escaped(out: &mut String, text: &str, attr: bool) {
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attr => out.push_str("&quot;"),
            // HTML has no way to keep a carriage return: browsers turn
            // `\r\n` and `\r` into `\n` while reading.
            '\r' => {
                chars.next_if_eq(&'\n');
                out.push('\n');
            }
            _ => out.push(c),
        }
    }
}

fn write_nodes(out: &mut String, nodes: &[Node], in_pre: bool) {
    for (i, node) in nodes.iter().enumerate() {
        if !in_pre && i > 0 && is_block_node(&nodes[i - 1]) && is_block_node(node) {
            out.push('\n');
        }
        match node {
            Node::Element(element) => write_element(out, element, in_pre),
            Node::Text(text) => push_escaped(out, text, false),
            Node::Raw(raw) => out.push_str(raw),
        }
    }
}

fn write_element(out: &mut String, element: &Element, in_pre: bool) {
    let tag = element.tag().as_str();
    out.push('<');
    out.push_str(tag);
    for (name, value) in element.attrs() {
        out.push(' ');
        out.push_str(name.as_str());
        out.push_str("=\"");
        push_escaped(out, value, true);
        out.push('"');
    }
    out.push('>');

    if element.is_void() {
        debug_assert!(
            element.child_nodes().is_empty(),
            "void element <{tag}> has children"
        );
        return;
    }

    let children = element.child_nodes();
    let in_pre = in_pre || tag == "pre";

    // The HTML parser drops a newline directly after `<pre>`; keep a leading
    // newline of the content by doubling it.
    if tag == "pre" && matches!(children.first(), Some(Node::Text(t)) if t.starts_with('\n')) {
        out.push('\n');
    }

    let block_edges = !in_pre && children.first().is_some_and(is_block_node);
    if block_edges {
        out.push('\n');
    }
    write_nodes(out, children, in_pre);
    if !in_pre && children.last().is_some_and(is_block_node) {
        out.push('\n');
    }

    out.push_str("</");
    out.push_str(tag);
    out.push('>');
}

fn is_block_node(node: &Node) -> bool {
    match node {
        Node::Element(el) => is_block(el.tag().as_str()),
        _ => false,
    }
}

/// Block-level elements around which formatting newlines are safe.
fn is_block(tag: &str) -> bool {
    matches!(
        tag,
        "address"
            | "article"
            | "aside"
            | "blockquote"
            | "dd"
            | "details"
            | "div"
            | "dl"
            | "dt"
            | "figcaption"
            | "figure"
            | "footer"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "header"
            | "hr"
            | "li"
            | "main"
            | "nav"
            | "ol"
            | "p"
            | "pre"
            | "section"
            | "summary"
            | "table"
            | "tbody"
            | "tfoot"
            | "thead"
            | "tr"
            | "ul"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ser(node: impl Into<Node>) -> String {
        serialize(&[node.into()])
    }

    #[test]
    fn escapes_text() {
        assert_eq!(
            ser(Element::new("p").text("a < b & c > d \"q\"")),
            "<p>a &lt; b &amp; c &gt; d \"q\"</p>"
        );
    }

    #[test]
    fn escapes_attribute_values() {
        let el = Element::new("a").attr("href", "/x?a=1&b=\"2\"").text("x");
        assert_eq!(ser(el), "<a href=\"/x?a=1&amp;b=&quot;2&quot;\">x</a>");
    }

    #[test]
    fn line_breaks_are_written_as_browsers_read_them() {
        let el = Element::new("a").attr("href", "a\rb").text("c\r\nd\n\re");
        assert_eq!(ser(el), "<a href=\"a\nb\">c\nd\n\ne</a>");
    }

    #[test]
    fn script_injection_in_text_is_neutralized() {
        let out = ser(Element::new("p").text("<script>alert(1)</script>"));
        assert_eq!(out, "<p>&lt;script&gt;alert(1)&lt;/script&gt;</p>");
    }

    #[test]
    fn raw_is_written_verbatim() {
        assert_eq!(ser(Node::Raw("<svg></svg>".into())), "<svg></svg>");
    }

    #[test]
    fn void_elements_have_no_end_tag() {
        let img = Element::new("img").attr("src", "a.png").attr("alt", "");
        assert_eq!(ser(img), "<img src=\"a.png\" alt=\"\">");
        assert_eq!(ser(Element::new("br")), "<br>");
    }

    #[test]
    fn empty_attribute_value_is_kept() {
        assert_eq!(
            ser(Element::new("td").attr("class", "")),
            "<td class=\"\"></td>"
        );
    }

    #[test]
    fn block_siblings_are_separated_by_newlines() {
        let list = Element::new("ul")
            .child(Element::new("li").text("a"))
            .child(Element::new("li").text("b"));
        assert_eq!(ser(list), "<ul>\n<li>a</li>\n<li>b</li>\n</ul>");
    }

    #[test]
    fn inline_content_is_not_reformatted() {
        let p = Element::new("p")
            .text("a ")
            .child(Element::new("strong").text("b"))
            .text(" c");
        assert_eq!(ser(p), "<p>a <strong>b</strong> c</p>");
    }

    #[test]
    fn top_level_blocks_are_separated() {
        let nodes = [
            Element::new("h1").text("T").into(),
            Element::new("p").text("x").into(),
        ];
        assert_eq!(serialize(&nodes), "<h1>T</h1>\n<p>x</p>");
    }

    #[test]
    fn pre_content_is_untouched() {
        let pre = Element::new("pre").child(Element::new("code").text("\nfn main() {}\n"));
        assert_eq!(ser(pre), "<pre><code>\nfn main() {}\n</code></pre>");
    }

    #[test]
    fn leading_newline_directly_in_pre_is_preserved() {
        assert_eq!(ser(Element::new("pre").text("\nx")), "<pre>\n\nx</pre>");
    }

    #[test]
    fn no_newlines_inside_pre_even_for_block_children() {
        let pre = Element::new("pre")
            .child(Element::new("div").text("a"))
            .child(Element::new("div").text("b"));
        assert_eq!(ser(pre), "<pre><div>a</div><div>b</div></pre>");
    }
}
