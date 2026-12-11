//! Citations and bibliographies.
//!
//! Typst renders both with CSL. Citations link forward to their bibliography
//! entry and each entry's prefix links back to the first citation of it, so
//! both get anchors.

use typeset_html::{AttrName, Element, Node};
use typst_library::diag::SourceResult;
use typst_library::foundations::{Packed, StyleChain};
use typst_library::introspection::SplitLocator;
use typst_library::model::{BibliographyElem, CiteGroup, Works};

use super::{Converter, Mode};

impl Converter<'_, '_> {
    /// `<span class="citation">` around the rendered citation, e.g. `[1, 2]`.
    pub(super) fn cite_group(
        &mut self,
        locator: &mut SplitLocator<'_>,
        elem: &Packed<CiteGroup>,
        styles: StyleChain<'_>,
    ) -> SourceResult<Element> {
        let realized = elem.realize(self.engine)?;
        let mut children = self.children(
            locator.next(&elem.span()),
            &realized,
            styles,
            Mode::Fragment,
        )?;
        set_link_role(&mut children, "doc-biblioref");
        let mut span = Element::new("span").attr("class", "citation");
        if let Some(location) = elem.location() {
            self.citations += 1;
            let id = self.anchor(location, &format!("cite-{}", self.citations));
            span = span.attr("id", id);
        }
        Ok(span.children(children))
    }

    /// `<section class="bibliography">` with one `<li>` per entry.
    pub(super) fn bibliography(
        &mut self,
        locator: &mut SplitLocator<'_>,
        elem: &Packed<BibliographyElem>,
        styles: StyleChain<'_>,
    ) -> SourceResult<Element> {
        let span = elem.span();
        let mut class = "bibliography";
        let mut list = Element::new("ul");
        // Only missing if the element was never located; render it empty.
        if let Some(location) = elem.location() {
            let works = Works::generate(self.engine, span)?;
            let bibliography = works.bibliography(location, span)?;
            if bibliography.hanging_indent {
                class = "bibliography hanging-indent";
            }
            for (i, entry) in bibliography.entries.iter().enumerate() {
                let id = self.anchor(entry.backlink, &format!("bib-{}", i + 1));
                let mut item = Element::new("li").attr("id", id);
                if let Some(prefix) = &entry.prefix {
                    let mut nodes =
                        self.block_children(locator.next(&span), prefix, styles, Mode::Fragment)?;
                    set_link_role(&mut nodes, "doc-backlink");
                    item = item
                        .child(Element::new("span").attr("class", "prefix").children(nodes))
                        .text(" ");
                }
                let body =
                    self.children(locator.next(&span), &entry.body, styles, Mode::Fragment)?;
                list = list.child(item.children(body));
            }
        }

        let mut section = Element::new("section")
            .attr("class", class)
            .attr("role", "doc-bibliography");
        if let Some(title) = elem.realize_title(styles) {
            let title = self.block_children(locator.next(&span), &title, styles, Mode::Fragment)?;
            section = section.children(title);
        }
        Ok(section.child(list))
    }
}

/// Gives the top-level links in `nodes` an ARIA role.
fn set_link_role(nodes: &mut [Node], role: &str) {
    for node in nodes {
        if let Node::Element(element) = node
            && element.tag().as_str() == "a"
        {
            element.set_attr(AttrName::new("role").expect("valid attribute name"), role);
        }
    }
}
