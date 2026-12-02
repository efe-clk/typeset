//! The DOM intermediate representation.

use crate::name::{AttrName, NameError, TagName};

/// A node in an HTML document.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Node {
    /// An element with attributes and children.
    Element(Element),
    /// Text. Always escaped when serialized.
    Text(String),
    /// Markup written to the output unescaped.
    ///
    /// Only for trusted markup such as generated SVG, or raw HTML the author
    /// explicitly asked for.
    Raw(String),
}

impl From<Element> for Node {
    fn from(element: Element) -> Self {
        Self::Element(element)
    }
}

/// An HTML element.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Element {
    tag: TagName,
    attrs: Vec<(AttrName, String)>,
    children: Vec<Node>,
}

impl Element {
    /// Creates an element from a tag name that is known to be valid.
    ///
    /// # Panics
    ///
    /// Panics if `tag` is not a valid tag name. Use [`Element::try_new`] for
    /// names that come from user input.
    #[track_caller]
    pub fn new(tag: &'static str) -> Self {
        Self::try_new(tag).expect("static tag name must be valid")
    }

    /// Creates an element, validating the tag name.
    pub fn try_new(tag: impl Into<String>) -> Result<Self, NameError> {
        Ok(Self::with_tag(TagName::new(tag)?))
    }

    /// Creates an element from an already validated tag name.
    pub fn with_tag(tag: TagName) -> Self {
        Self {
            tag,
            attrs: Vec::new(),
            children: Vec::new(),
        }
    }

    /// Sets an attribute whose name is known to be valid.
    ///
    /// # Panics
    ///
    /// Panics if `name` is not a valid attribute name. Use
    /// [`Element::try_attr`] for names that come from user input.
    #[must_use]
    #[track_caller]
    pub fn attr(self, name: &'static str, value: impl Into<String>) -> Self {
        self.try_attr(name, value)
            .expect("static attribute name must be valid")
    }

    /// Sets an attribute, validating its name.
    pub fn try_attr(
        mut self,
        name: impl Into<String>,
        value: impl Into<String>,
    ) -> Result<Self, NameError> {
        self.set_attr(AttrName::new(name)?, value);
        Ok(self)
    }

    /// Sets an attribute, replacing an existing one with the same name.
    pub fn set_attr(&mut self, name: AttrName, value: impl Into<String>) {
        let value = value.into();
        match self.attrs.iter_mut().find(|(n, _)| *n == name) {
            Some((_, v)) => *v = value,
            None => self.attrs.push((name, value)),
        }
    }

    /// Appends a child node.
    #[must_use]
    pub fn child(mut self, node: impl Into<Node>) -> Self {
        self.children.push(node.into());
        self
    }

    /// Appends child nodes.
    #[must_use]
    pub fn children(mut self, nodes: impl IntoIterator<Item = Node>) -> Self {
        self.children.extend(nodes);
        self
    }

    /// Appends a text child.
    #[must_use]
    pub fn text(self, text: impl Into<String>) -> Self {
        self.child(Node::Text(text.into()))
    }

    /// The tag name.
    pub fn tag(&self) -> &TagName {
        &self.tag
    }

    /// The attributes in insertion order.
    pub fn attrs(&self) -> &[(AttrName, String)] {
        &self.attrs
    }

    /// The value of an attribute, if set.
    pub fn get_attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(n, _)| n.as_str() == name)
            .map(|(_, v)| v.as_str())
    }

    /// The child nodes.
    pub fn child_nodes(&self) -> &[Node] {
        &self.children
    }

    /// The child nodes, mutably.
    pub fn child_nodes_mut(&mut self) -> &mut Vec<Node> {
        &mut self.children
    }

    /// Whether this is a void element, which never has children or an end tag.
    pub fn is_void(&self) -> bool {
        is_void(self.tag.as_str())
    }
}

/// Void elements per the HTML standard.
pub(crate) fn is_void(tag: &str) -> bool {
    matches!(
        tag,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "source"
            | "track"
            | "wbr"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_attr_replaces_existing_value() {
        let el = Element::new("a").attr("href", "/a").attr("href", "/b");
        assert_eq!(el.attrs().len(), 1);
        assert_eq!(el.get_attr("href"), Some("/b"));
    }

    #[test]
    fn try_new_rejects_invalid_tag() {
        assert!(Element::try_new("script onload").is_err());
    }

    #[test]
    fn try_attr_rejects_invalid_name() {
        assert!(Element::new("div").try_attr("onclick=x", "").is_err());
    }

    #[test]
    #[should_panic(expected = "static tag name must be valid")]
    fn new_panics_on_invalid_static_tag() {
        let _ = Element::new("Not Valid");
    }
}
