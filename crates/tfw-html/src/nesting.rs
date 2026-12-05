//! Repairing block content inside a line of text.
//!
//! Typst lets any content go anywhere: a list inside `*strong*`, a block
//! inside a box in a paragraph. In HTML a `<p>`, `<strong>` or `<h2>` may
//! only hold phrasing content; a browser meeting `<p><strong><ul>` builds a
//! different tree than written. [`repair_nesting`] fixes this the way Typst
//! lays it out:
//!
//! - a paragraph inside phrasing content gives up its `<p>` and keeps its
//!   content: `<p>a <strong><p>b</p></strong></p>` becomes
//!   `<p>a <strong>b</strong></p>`;
//! - any other block ends the line of text around it, which continues after
//!   it: `<p>a <strong>b<ul>…</ul>c</strong></p>` becomes
//!   `<p>a <strong>b</strong></p><ul>…</ul><p><strong>c</strong></p>`. A
//!   link around the block stays around it (`<a>` may hold blocks).
//!
//! A link inside a link keeps only its content, and so does a block inside
//! an equation's text. SVG and raw markup are left as they are.

use crate::dom::{Element, Node};

/// Elements whose content may only be phrasing content.
const PHRASING_ONLY: &[&str] = &[
    "p", "h1", "h2", "h3", "h4", "h5", "h6", "pre", "strong", "em", "b", "i", "u", "s", "mark",
    "small", "sub", "sup", "span", "q", "code", "abbr", "cite", "dfn", "kbd", "samp", "var",
    "time", "data", "bdi", "bdo", "label", "button", "output", "legend", "summary", "ruby", "rt",
    "rp",
];

/// Elements whose content model is their parent's.
const TRANSPARENT: &[&str] = &[
    "a", "del", "ins", "map", "object", "video", "audio", "canvas",
];

/// Elements that are never phrasing content.
const FLOW_ONLY: &[&str] = &[
    "address",
    "article",
    "aside",
    "blockquote",
    "details",
    "dialog",
    "div",
    "dl",
    "fieldset",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hgroup",
    "hr",
    "main",
    "menu",
    "nav",
    "ol",
    "p",
    "pre",
    "search",
    "section",
    "table",
    "ul",
];

/// MathML elements whose content is HTML phrasing content.
const MATH_TOKENS: &[&str] = &["mi", "mo", "mn", "ms", "mtext"];

/// Where nodes are.
#[derive(Clone, Copy, Default)]
struct Context {
    /// In phrasing content.
    phrasing: bool,
    /// Inside a link.
    link: bool,
    /// Inside MathML.
    math: bool,
}

/// Moves block content out of phrasing content (see the module docs).
pub fn repair_nesting(nodes: Vec<Node>) -> Vec<Node> {
    repair(nodes, Context::default())
}

/// Repairs `nodes`. Blocks that cannot be in `context` are returned among
/// the nodes, for the caller to move out.
fn repair(nodes: Vec<Node>, context: Context) -> Vec<Node> {
    let mut out = Vec::with_capacity(nodes.len());
    for node in nodes {
        let Node::Element(mut element) = node else {
            out.push(node);
            continue;
        };
        let tag = element.tag().as_str().to_owned();
        let tag = tag.as_str();
        if tag == "svg" {
            out.push(element.into());
            continue;
        }
        let token = context.math && MATH_TOKENS.contains(&tag);
        let inner = Context {
            phrasing: if context.math && !token {
                false
            } else if PHRASING_ONLY.contains(&tag) || token {
                true
            } else if TRANSPARENT.contains(&tag) {
                context.phrasing
            } else {
                false
            },
            link: context.link || tag == "a",
            math: (context.math && !token) || tag == "math",
        };
        let children = repair(std::mem::take(element.child_nodes_mut()), inner);
        if tag == "a" && context.link {
            // A link inside a link (a heading with a link, in the outline's
            // link to it) keeps only its content.
            out.extend(children);
        } else if token {
            // Blocks cannot leave an equation: they keep only their content.
            *element.child_nodes_mut() = flatten(children);
            out.push(element.into());
        } else if inner.phrasing {
            split(element, children, &mut out);
        } else {
            *element.child_nodes_mut() = children;
            out.push(element.into());
        }
    }
    // A paragraph in phrasing content keeps only its content; paragraphs
    // next to each other stay apart.
    if context.phrasing && out.iter().any(is_paragraph) {
        let mut flat = Vec::with_capacity(out.len());
        let mut after_paragraph = false;
        for node in out {
            if is_paragraph(&node) {
                if after_paragraph {
                    flat.push(Element::new("br").into());
                }
                let Node::Element(mut p) = node else {
                    unreachable!()
                };
                flat.append(p.child_nodes_mut());
                after_paragraph = true;
            } else {
                after_paragraph &= is_blank(&node);
                flat.push(node);
            }
        }
        out = flat;
    }
    out
}

/// Puts `element` with `children` into `out`, cut where a child is a block:
/// the blocks go between the pieces. Empty pieces are left out, and an `id`
/// stays on the first piece. A transparent element (a link) also goes
/// around each block.
fn split(element: Element, children: Vec<Node>, out: &mut Vec<Node>) {
    if !children.iter().any(is_block) {
        let mut element = element;
        *element.child_nodes_mut() = children;
        out.push(element.into());
        return;
    }
    let transparent = TRANSPARENT.contains(&element.tag().as_str());
    let mut first = true;
    let mut copy = |children: Vec<Node>| {
        let mut part = Element::with_tag(element.tag().clone());
        for (name, value) in element.attrs() {
            if first || name.as_str() != "id" {
                part.set_attr(name.clone(), value.clone());
            }
        }
        first = false;
        *part.child_nodes_mut() = children;
        Node::from(part)
    };
    let mut piece = Vec::new();
    for child in children {
        if is_block(&child) {
            if !piece.iter().all(is_blank) {
                out.push(copy(std::mem::take(&mut piece)));
            }
            piece.clear();
            out.push(if transparent {
                copy(vec![child])
            } else {
                child
            });
        } else {
            piece.push(child);
        }
    }
    if !piece.iter().all(is_blank) {
        out.push(copy(piece));
    }
}

/// `nodes` with each element that is not phrasing content replaced by its
/// content.
fn flatten(nodes: Vec<Node>) -> Vec<Node> {
    let mut out = Vec::with_capacity(nodes.len());
    for node in nodes {
        match node {
            Node::Element(mut element) if !is_phrasing(&element) => {
                out.extend(flatten(std::mem::take(element.child_nodes_mut())));
            }
            node => out.push(node),
        }
    }
    out
}

fn is_phrasing(element: &Element) -> bool {
    let tag = element.tag().as_str();
    (PHRASING_ONLY.contains(&tag) && !FLOW_ONLY.contains(&tag))
        || TRANSPARENT.contains(&tag)
        || ["br", "wbr", "img", "picture", "source", "svg", "math"].contains(&tag)
}

/// A block, or a link holding one.
fn is_block(node: &Node) -> bool {
    let Node::Element(element) = node else {
        return false;
    };
    let tag = element.tag().as_str();
    FLOW_ONLY.contains(&tag)
        || (TRANSPARENT.contains(&tag) && element.child_nodes().iter().any(is_block))
}

fn is_paragraph(node: &Node) -> bool {
    matches!(node, Node::Element(element) if element.tag().as_str() == "p")
}

/// Whitespace text, which a cut piece does not need.
fn is_blank(node: &Node) -> bool {
    matches!(node, Node::Text(text) if text.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::serialize;

    fn el(tag: &'static str, children: Vec<Node>) -> Node {
        Element::new(tag).children(children).into()
    }

    fn text(s: &str) -> Node {
        Node::Text(s.into())
    }

    fn repaired(nodes: Vec<Node>) -> String {
        serialize(&repair_nesting(nodes)).replace('\n', "")
    }

    #[test]
    fn a_paragraph_in_phrasing_content_keeps_its_content() {
        let strong = el("strong", vec![el("p", vec![text("b")])]);
        let p = el("p", vec![text("a "), strong, text(" c")]);
        assert_eq!(repaired(vec![p]), "<p>a <strong>b</strong> c</p>");
    }

    #[test]
    fn paragraphs_next_to_each_other_stay_apart() {
        let h = el(
            "h2",
            vec![el("p", vec![text("a")]), el("p", vec![text("b")])],
        );
        assert_eq!(repaired(vec![h]), "<h2>a<br>b</h2>");
    }

    #[test]
    fn a_block_cuts_the_line_around_it() {
        let ul = el("ul", vec![el("li", vec![text("x")])]);
        let mut strong = Element::new("strong").attr("id", "s");
        strong = strong.children(vec![text("b"), ul, text("c")]);
        let p = el("p", vec![text("a "), strong.into(), text(" d")]);
        assert_eq!(
            repaired(vec![p]),
            "<p>a <strong id=\"s\">b</strong></p><ul><li>x</li></ul><p><strong>c</strong> d</p>"
        );
    }

    #[test]
    fn empty_pieces_are_left_out() {
        let p = el("p", vec![el("span", vec![el("div", vec![text("x")])])]);
        assert_eq!(repaired(vec![p]), "<div>x</div>");
    }

    #[test]
    fn a_link_holds_blocks_outside_a_line() {
        let a: Node = Element::new("a")
            .attr("href", "/")
            .child(el("div", vec![text("x")]))
            .into();
        assert_eq!(repaired(vec![a.clone()]), "<a href=\"/\"><div>x</div></a>");
        let p = el("p", vec![text("a "), el("strong", vec![a])]);
        assert_eq!(
            repaired(vec![p]),
            "<p>a </p><a href=\"/\"><div>x</div></a>",
            "inside a paragraph, the link goes out with the block"
        );
    }

    #[test]
    fn a_link_inside_a_link_keeps_its_content() {
        let mi = el("mi", vec![el("a", vec![text("x")])]);
        let a = el(
            "a",
            vec![
                el("math", vec![mi]),
                el("em", vec![el("a", vec![text("y")])]),
            ],
        );
        assert_eq!(
            repaired(vec![a]),
            "<a><math><mi>x</mi></math><em>y</em></a>"
        );
    }

    #[test]
    fn blocks_in_equation_text_keep_their_content() {
        let mtext = el(
            "mtext",
            vec![el("div", vec![el("ul", vec![el("li", vec![text("x")])])])],
        );
        let p = el("p", vec![el("math", vec![el("mrow", vec![mtext])])]);
        assert_eq!(
            repaired(vec![p]),
            "<p><math><mrow><mtext>x</mtext></mrow></math></p>"
        );
    }

    #[test]
    fn math_and_valid_nesting_are_left_alone() {
        let nodes = vec![
            el("div", vec![el("p", vec![el("em", vec![text("x")])])]),
            el("p", vec![el("math", vec![el("mtext", vec![text("y")])])]),
        ];
        assert_eq!(
            repaired(nodes),
            "<div><p><em>x</em></p></div><p><math><mtext>y</mtext></math></p>"
        );
    }
}
