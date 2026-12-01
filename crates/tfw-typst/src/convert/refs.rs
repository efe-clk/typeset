//! Anchors (`id`s), internal links, footnotes, outlines and references.
//!
//! Every element that can be linked to gets an `id` and its location is
//! recorded. Links look up the id assigned in the previous compile iteration
//! through the introspector, so even forward links resolve once
//! introspection converges.

use comemo::Track;
use tfw_html::{AttrName, Element, Node};
use typst_library::diag::{At, SourceResult, warning};
use typst_library::foundations::{Content, Context, NativeElement, Packed, StyleChain};
use typst_library::introspection::{Introspector, Location, QueryIntrospection, SplitLocator};
use typst_library::model::{
    FigureElem, FootnoteElem, FootnoteEntry, OutlineElem, OutlineNode, RefElem,
};
use typst_syntax::Span;

use super::{Converter, Mode};

impl Converter<'_, '_> {
    /// Assigns an id to `location` (once), derived from `base` and unique on
    /// the page.
    pub(super) fn anchor(&mut self, location: Location, base: &str) -> String {
        if let Some(id) = self.anchors.get(&location) {
            return id.to_string();
        }
        let base = if base.is_empty() { "section" } else { base };
        let mut id = base.to_owned();
        let mut n = 2;
        while !self.used_ids.insert(id.clone()) {
            id = format!("{base}-{n}");
            n += 1;
        }
        self.anchors.insert(location, id.clone().into());
        id
    }

    /// The `href` for a location on this page, if it has an anchor (as of the
    /// previous compile iteration).
    pub(super) fn href(&mut self, location: Location) -> Option<String> {
        self.engine
            .introspector
            .into_raw()
            .anchor(location)
            .map(|id| format!("#{id}"))
    }

    /// Gives a labelled element an `id`: on the element it produced if it
    /// produced exactly one, otherwise on an empty `<span>` placed before it.
    pub(super) fn label_anchor(&mut self, content: &Content, out: &mut Vec<Node>, start: usize) {
        let (Some(label), Some(location)) = (content.label(), content.location()) else {
            return;
        };
        let name = label.resolve();
        if name.as_str().starts_with("tfw-") || self.anchors.contains_key(&location) {
            return;
        }
        let id = self.anchor(location, name.as_str());
        let id_attr = AttrName::new("id").expect("valid attribute name");
        match &mut out[start..] {
            [Node::Element(element)] if element.get_attr("id").is_none() => {
                element.set_attr(id_attr, id);
            }
            _ => out.insert(start, Element::new("span").attr("id", id).into()),
        }
    }

    /// `<a>` to a location on this page.
    pub(super) fn internal_link(&mut self, location: Location, span: Span) -> Element {
        match self.href(location) {
            Some(href) => Element::new("a").attr("href", href),
            None => {
                self.engine
                    .sink
                    .warn(warning!(span, "the link target has no anchor on this page"));
                Element::new("a")
            }
        }
    }

    /// The footnote marker in the text: `<sup id="fnref-N"><a href="#fn-N">N</a></sup>`.
    pub(super) fn footnote(
        &mut self,
        locator: &mut SplitLocator<'_>,
        elem: &Packed<FootnoteElem>,
        styles: StyleChain<'_>,
    ) -> SourceResult<Element> {
        let link = elem.realize(self.engine, styles)?;
        let children = self.children(locator.next(&elem.span()), &link, styles, Mode::Fragment)?;
        let mut sup = Element::new("sup").children(children);
        if !elem.is_ref()
            && let Some(location) = elem.location()
        {
            let n = self.footnote_number(location);
            sup = sup.attr("id", self.anchor(location, &format!("fnref-{n}")));
        }
        Ok(sup)
    }

    fn footnote_number(&mut self, location: Location) -> usize {
        let next = self.footnotes.len() + 1;
        *self.footnotes.entry(location).or_insert(next)
    }

    /// All footnotes of the page, for the end of the document.
    pub(super) fn footnote_section(
        &mut self,
        locator: &mut SplitLocator<'_>,
        styles: StyleChain<'_>,
    ) -> SourceResult<Option<Element>> {
        let notes = self.engine.introspect(QueryIntrospection(
            FootnoteElem::ELEM.select(),
            Span::detached(),
        ));
        let mut list = Element::new("ol");
        for note in notes {
            let Ok(note) = note.into_packed::<FootnoteElem>() else {
                continue;
            };
            let Some(location) = note.location() else {
                continue;
            };
            if note.is_ref() {
                continue;
            }
            let n = self.footnote_number(location);
            let id = self.anchor(location.variant(1), &format!("fn-{n}"));
            let entry = FootnoteEntry::new(note).pack();
            let entry = entry.to_packed::<FootnoteEntry>().expect("just packed");
            let (number, body) = entry.realize(self.engine, styles)?;

            // The entry belongs to the footnote's place in the document.
            self.introspector.start_insertion();
            let number =
                self.block_children(locator.next(&location), &number, styles, Mode::Fragment)?;
            let body = self.children(locator.next(&location), &body, styles, Mode::Fragment)?;
            self.introspector.end_insertion(location);

            let mut item = Element::new("li").attr("id", id).children(number);
            item = item.text(" ").children(body);
            list = list.child(item);
        }
        if list.child_nodes().is_empty() {
            return Ok(None);
        }
        Ok(Some(
            Element::new("section")
                .attr("class", "footnotes")
                .attr("role", "doc-endnotes")
                .child(list),
        ))
    }

    /// `<nav class="toc">` with nested `<ol>`s.
    pub(super) fn outline(
        &mut self,
        locator: &mut SplitLocator<'_>,
        elem: &Packed<OutlineElem>,
        styles: StyleChain<'_>,
    ) -> SourceResult<Element> {
        let mut nav = Element::new("nav")
            .attr("class", "toc")
            .attr("role", "doc-toc");
        if let Some(title) = elem.realize_title(styles) {
            let children =
                self.block_children(locator.next(&elem.span()), &title, styles, Mode::Fragment)?;
            nav = nav.children(children);
        }
        let tree = elem.realize_tree(self.engine, styles)?;
        Ok(nav.child(self.outline_list(locator, tree, styles)?))
    }

    fn outline_list(
        &mut self,
        locator: &mut SplitLocator<'_>,
        nodes: Vec<OutlineNode>,
        styles: StyleChain<'_>,
    ) -> SourceResult<Element> {
        let mut list = Element::new("ol");
        for node in nodes {
            let entry = &node.entry;
            let span = entry.span();
            let location = entry.element_location().at(span)?;
            let mut link = self.internal_link(location, span);

            let context = Context::new(None, Some(styles));
            if let Some(prefix) = entry.prefix(self.engine, context.track(), span)? {
                let prefix = self.children(locator.next(&span), &prefix, styles, Mode::Fragment)?;
                link = link.child(
                    Element::new("span")
                        .attr("class", "prefix")
                        .children(prefix),
                );
                let separator = match entry.element.to_packed::<FigureElem>() {
                    Some(figure) => figure.resolve_separator(styles),
                    None => Content::empty(),
                };
                let separator =
                    self.children(locator.next(&span), &separator, styles, Mode::Fragment)?;
                link = if separator.is_empty() {
                    link.text(" ")
                } else {
                    link.children(separator)
                };
            }
            let body = entry.body().at(span)?;
            let body = self.children(locator.next(&span), &body, styles, Mode::Fragment)?;

            let mut item = Element::new("li").child(link.children(body));
            if !node.children.is_empty() {
                item = item.child(self.outline_list(locator, node.children, styles)?);
            }
            list = list.child(item);
        }
        Ok(list)
    }

    /// A reference (`@label`), as produced by Typst ("Figure 2", "Section 1.1").
    pub(super) fn reference(
        &mut self,
        locator: &mut SplitLocator<'_>,
        elem: &Packed<RefElem>,
        styles: StyleChain<'_>,
    ) -> SourceResult<Vec<Node>> {
        let realized = elem.realize(self.engine, styles)?;
        self.children(
            locator.next(&elem.span()),
            &realized,
            styles,
            Mode::Fragment,
        )
    }
}

/// A URL-friendly id from heading text: lowercase, Turkish letters mapped to
/// ASCII, other letters and digits kept, everything else collapsed into `-`.
pub(super) fn slug(text: &str) -> String {
    let mut out = String::new();
    let mut pending_dash = false;
    for c in text.chars() {
        let mapped = match c {
            'ç' | 'Ç' => Some('c'),
            'ğ' | 'Ğ' => Some('g'),
            'ı' | 'I' | 'İ' => Some('i'),
            'ö' | 'Ö' => Some('o'),
            'ş' | 'Ş' => Some('s'),
            'ü' | 'Ü' => Some('u'),
            _ => None,
        };
        if let Some(m) = mapped {
            push_slug_char(&mut out, &mut pending_dash, m);
        } else if c.is_alphanumeric() {
            for lower in c.to_lowercase() {
                push_slug_char(&mut out, &mut pending_dash, lower);
            }
        } else {
            pending_dash = true;
        }
    }
    out
}

fn push_slug_char(out: &mut String, pending_dash: &mut bool, c: char) {
    if *pending_dash && !out.is_empty() {
        out.push('-');
    }
    *pending_dash = false;
    out.push(c);
}

#[cfg(test)]
mod tests {
    use super::slug;

    #[test]
    fn slugs() {
        assert_eq!(slug("Giriş Bölümü"), "giris-bolumu");
        assert_eq!(slug("İstanbul ve IĞDIR"), "istanbul-ve-igdir");
        assert_eq!(slug("  Hello, World!  "), "hello-world");
        assert_eq!(slug("Café 2.0"), "café-2-0");
        assert_eq!(slug("日本語"), "日本語");
        assert_eq!(slug("!!!"), "");
    }
}
