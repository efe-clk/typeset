//! Property tests: no input string can produce markup through text or attributes.

use proptest::prelude::*;
use typeset_html::{Element, Node, escape_attr, escape_text, serialize};

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&amp;", "&")
}

proptest! {
    #[test]
    fn escaped_text_contains_no_markup(s in any::<String>()) {
        let escaped = escape_text(&s);
        prop_assert!(!escaped.contains('<') && !escaped.contains('>'));
        prop_assert_eq!(unescape(&escaped), s);
    }

    #[test]
    fn escaped_attr_cannot_close_the_quote(s in any::<String>()) {
        let escaped = escape_attr(&s);
        prop_assert!(!escaped.contains('"') && !escaped.contains('<') && !escaped.contains('>'));
        prop_assert_eq!(unescape(&escaped), s);
    }

    #[test]
    fn element_with_arbitrary_text_and_attr_has_one_tag_pair(text in any::<String>(), value in any::<String>()) {
        let el = Element::new("p").attr("title", value).text(text);
        let html = serialize(&[Node::Element(el)]);
        prop_assert_eq!(html.matches('<').count(), 2);
        prop_assert_eq!(html.matches('>').count(), 2);
        prop_assert!(html.starts_with("<p title=\"") && html.ends_with("</p>"));
    }
}
