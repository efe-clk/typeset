//! A conservative HTML minifier for finished pages (`build.minify`).
//!
//! It only removes what a browser would not show:
//!
//! - comments;
//! - runs of white space in text become one space;
//! - text of nothing but white space next to a tag around which white space
//!   is never rendered (`<p>`, `<div>`, `<li>`'s list, `<head>`'s content,
//!   ...) is dropped.
//!
//! The content of `pre`, `code`, `textarea`, `script` and `style` is left
//! exactly as it is, and so is everything inside tags (attributes). Text
//! between inline elements keeps one space, so `<a>x</a> <a>y</a>` stays
//! apart.

/// Elements whose content is copied unchanged.
const VERBATIM: &[&str] = &["pre", "code", "textarea", "script", "style"];

/// Elements around which white space is never rendered (block and metadata
/// elements, table parts, lists). An element styled `display: inline-block`
/// would show such white space as a gap; themes use flex or grid instead.
const BLOCK: &[&str] = &[
    "html",
    "head",
    "body",
    "meta",
    "link",
    "title",
    "base",
    "script",
    "style",
    "template",
    "br",
    "hr",
    "p",
    "div",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "ul",
    "ol",
    "li",
    "dl",
    "dt",
    "dd",
    "table",
    "thead",
    "tbody",
    "tfoot",
    "tr",
    "td",
    "th",
    "caption",
    "colgroup",
    "col",
    "header",
    "footer",
    "main",
    "nav",
    "article",
    "section",
    "aside",
    "figure",
    "figcaption",
    "blockquote",
    "pre",
    "form",
    "fieldset",
    "details",
    "summary",
    "address",
    "source",
    "hgroup",
];

/// A tag: its lowercase name and whether it closes an element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Tag<'a> {
    name: &'a str,
    closing: bool,
}

/// Minifies a finished HTML page or fragment.
pub fn minify(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    // The last tag written, to decide about white space after it.
    let mut previous: Option<String> = None;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("<!--") {
            rest = after.find("-->").map_or("", |end| &after[end + 3..]);
            continue;
        }
        if rest.starts_with('<')
            && let Some((tag, length)) = parse_tag(rest)
        {
            out.push_str(&rest[..length]);
            rest = &rest[length..];
            let name = tag.name.to_ascii_lowercase();
            if !tag.closing && VERBATIM.contains(&name.as_str()) {
                let end = find_closing(rest, &name);
                out.push_str(&rest[..end]);
                rest = &rest[end..];
            }
            previous = Some(name);
            continue;
        }
        // Text up to the next tag or comment (a `<` that starts neither is
        // text).
        let end = next_markup(rest);
        let text = &rest[..end];
        rest = &rest[end..];
        if text.chars().all(char::is_whitespace) {
            let next = parse_tag(rest).map(|(tag, _)| tag.name.to_ascii_lowercase());
            let at_block =
                |name: &Option<String>| name.as_deref().is_some_and(|name| BLOCK.contains(&name));
            if previous.is_none() || rest.is_empty() || at_block(&previous) || at_block(&next) {
                continue;
            }
        }
        collapse(text, &mut out);
    }
    out
}

/// Writes `text` with every run of white space as one space.
fn collapse(text: &str, out: &mut String) {
    let mut space = false;
    for c in text.chars() {
        if c.is_ascii_whitespace() {
            space = true;
        } else {
            if space {
                out.push(' ');
                space = false;
            }
            out.push(c);
        }
    }
    if space {
        out.push(' ');
    }
}

/// Where the next tag or comment starts in `text`.
fn next_markup(text: &str) -> usize {
    let mut from = 0;
    while let Some(at) = text[from..].find('<') {
        let at = from + at;
        if text[at..].starts_with("<!--") || parse_tag(&text[at..]).is_some() {
            return at;
        }
        from = at + 1;
    }
    text.len()
}

/// The tag at the start of `text` (`<name ...>`, `</name>`, `<!doctype>`)
/// and its length, if it is one.
fn parse_tag(text: &str) -> Option<(Tag<'_>, usize)> {
    let bytes = text.as_bytes();
    let mut i = 1;
    let closing = bytes.get(i) == Some(&b'/');
    if closing {
        i += 1;
    }
    let start = i;
    let first = *bytes.get(i)?;
    if !(first.is_ascii_alphabetic() || (first == b'!' && !closing)) {
        return None;
    }
    i += 1;
    while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-') {
        i += 1;
    }
    let name = &text[start..i];
    // Attributes: up to `>`, skipping quoted values.
    let mut quote = None;
    while i < bytes.len() {
        match (quote, bytes[i]) {
            (None, b'>') => {
                return Some((Tag { name, closing }, i + 1));
            }
            (None, q @ (b'"' | b'\'')) => quote = Some(q),
            (Some(q), c) if c == q => quote = None,
            _ => {}
        }
        i += 1;
    }
    None
}

/// Where the closing tag of the verbatim element `name` starts in `text`
/// (the end of `text` if there is none).
fn find_closing(text: &str, name: &str) -> usize {
    let lower = text.to_ascii_lowercase();
    let mut from = 0;
    while let Some(at) = lower[from..].find("</") {
        let at = from + at;
        let after = &lower[at + 2..];
        if after.starts_with(name)
            && after[name.len()..]
                .chars()
                .next()
                .is_none_or(|c| c == '>' || c.is_ascii_whitespace())
        {
            return at;
        }
        from = at + 2;
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_what_is_not_shown() {
        assert_eq!(
            minify(
                "<!doctype html>\n<html lang=\"tr\">\n<head>\n  <meta charset=\"utf-8\">\n\
                 <!-- a comment -->\n  <title>T</title>\n</head>\n<body>\n<ul>\n  <li>A</li>\n  \
                 <li>B</li>\n</ul>\n<p>Some   text\n  over lines <a href=\"/\">link</a> \
                 <em>x</em></p>\n</body>\n</html>\n"
            ),
            "<!doctype html><html lang=\"tr\"><head><meta charset=\"utf-8\"><title>T</title>\
             </head><body><ul><li>A</li><li>B</li></ul><p>Some text over lines \
             <a href=\"/\">link</a> <em>x</em></p></body></html>"
        );
    }

    #[test]
    fn keeps_verbatim_content_and_attributes() {
        let html = "<pre>  a\n\n  b </pre>\n<p><code>x  =  1</code> and <CODE>y  </CODE></p>\
                    <script>if (a < b) { x = \"  \"; }</script>\
                    <style>p > a { }</style><textarea>  t\n</textarea>\
                    <p title=\"a  >  b\" data-x='<p>'>q</p>";
        assert_eq!(
            minify(html),
            "<pre>  a\n\n  b </pre><p><code>x  =  1</code> and <CODE>y  </CODE></p>\
             <script>if (a < b) { x = \"  \"; }</script>\
             <style>p > a { }</style><textarea>  t\n</textarea>\
             <p title=\"a  >  b\" data-x='<p>'>q</p>"
        );
    }

    #[test]
    fn text_that_looks_like_markup() {
        assert_eq!(minify("<p>1 < 2 and  3 <4</p>"), "<p>1 < 2 and 3 <4</p>");
        assert_eq!(minify("a <!-- never closed"), "a ");
        assert_eq!(minify("<pre>unclosed  "), "<pre>unclosed  ");
    }

    #[test]
    fn spaces_between_inline_elements_stay() {
        assert_eq!(
            minify("<span>a</span>\n  <span>b</span>"),
            "<span>a</span> <span>b</span>"
        );
        assert_eq!(minify("<p>\n  text\n</p>"), "<p> text </p>");
    }

    #[test]
    fn is_idempotent() {
        let html = "<div>\n <p> a  <b>b</b>\n</p> <!-- c --> <pre> x </pre>\n</div>";
        let once = minify(html);
        assert_eq!(minify(&once), once);
    }
}
