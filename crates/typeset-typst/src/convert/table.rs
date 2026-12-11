//! Tables and grids, using the cell grid Typst itself resolves (positions,
//! spans, header and footer rows).

use std::ops::Range;

use typeset_html::Element;
use typst_library::diag::SourceResult;
use typst_library::foundations::{Packed, Smart, StyleChain};
use typst_library::introspection::SplitLocator;
use typst_library::layout::resolve::{Entry, Header};
use typst_library::layout::{Alignment, GridCell, GridElem, HAlignment};
use typst_library::model::{TableCell, TableElem};

use super::{Converter, Mode};

impl Converter<'_, '_> {
    pub(super) fn table(
        &mut self,
        locator: &mut SplitLocator<'_>,
        elem: &Packed<TableElem>,
        styles: StyleChain<'_>,
    ) -> SourceResult<Element> {
        let Some(grid) = elem.grid.as_deref() else {
            // Only missing if the table was never prepared; render nothing.
            return Ok(Element::new("table"));
        };
        let columns = grid.non_gutter_column_count();
        let rows: Vec<&[Entry]> = grid.entries.chunks(columns.max(1)).collect();
        let header_range = |header: &Header| -> Range<usize> {
            if grid.has_gutter {
                header.range.start / 2..header.range.end.div_ceil(2)
            } else {
                header.range.clone()
            }
        };

        // Consecutive headers at the very top form the <thead>.
        let mut thead_end = 0;
        let leading_headers = grid
            .headers
            .iter()
            .take_while(|header| {
                let range = header_range(header);
                let consecutive = range.start == thead_end;
                if consecutive {
                    thead_end = range.end;
                }
                consecutive
            })
            .count();

        // The footer forms the <tfoot>.
        let tfoot_start = grid
            .footer
            .as_ref()
            .map(|footer| {
                if grid.has_gutter {
                    footer.start.div_ceil(2)
                } else {
                    footer.start
                }
            })
            .unwrap_or(rows.len())
            .max(thead_end);

        let mut thead = Element::new("thead");
        let mut tbody = Element::new("tbody");
        let mut tfoot = Element::new("tfoot");
        let mut next_header = leading_headers;

        for (y, row) in rows.iter().enumerate() {
            if y < thead_end {
                thead = thead.child(self.row(locator, row, "th", true, styles)?);
            } else if y >= tfoot_start {
                tfoot = tfoot.child(self.row(locator, row, "td", false, styles)?);
            } else {
                // Repeated headers in the middle of the table stay header cells.
                let in_header = grid
                    .headers
                    .get(next_header)
                    .map(|header| header_range(header))
                    .is_some_and(|range| {
                        let inside = range.contains(&y);
                        if inside && y + 1 == range.end {
                            next_header += 1;
                        }
                        inside
                    });
                let tag = if in_header { "th" } else { "td" };
                tbody = tbody.child(self.row(locator, row, tag, false, styles)?);
            }
        }

        let mut table = Element::new("table");
        if !thead.child_nodes().is_empty() {
            table = table.child(thead);
        }
        table = table.child(tbody);
        if !tfoot.child_nodes().is_empty() {
            table = table.child(tfoot);
        }
        Ok(table)
    }

    fn row(
        &mut self,
        locator: &mut SplitLocator<'_>,
        row: &[Entry],
        tag: &'static str,
        column_header: bool,
        styles: StyleChain<'_>,
    ) -> SourceResult<Element> {
        let mut tr = Element::new("tr");
        // Merged entries (covered by a span) have no cell of their own.
        for cell in row.iter().filter_map(Entry::as_cell) {
            let body = match cell.body.to_packed::<TableCell>() {
                Some(table_cell) => &table_cell.body,
                None => &cell.body,
            };
            let children =
                self.block_children(locator.next(&body.span()), body, styles, Mode::Fragment)?;
            let mut td = Element::new(tag);
            if column_header {
                td = td.attr("scope", "col");
            }
            if cell.colspan.get() > 1 {
                td = td.attr("colspan", cell.colspan.to_string());
            }
            if cell.rowspan.get() > 1 {
                td = td.attr("rowspan", cell.rowspan.to_string());
            }
            if let Some(table_cell) = cell.body.to_packed::<TableCell>()
                && let Some(style) = cell_align(table_cell.align.get(styles))
            {
                td = td.attr("style", style);
            }
            tr = tr.child(td.children(children));
        }
        Ok(tr)
    }

    /// `<div class="grid" data-columns="N">` with a `<div>` per cell, in
    /// reading order. A grid is layout, so the theme lays it out with CSS
    /// (`.grid[data-columns="2"]`); spans become `data-colspan` and
    /// `data-rowspan`.
    pub(super) fn grid(
        &mut self,
        locator: &mut SplitLocator<'_>,
        elem: &Packed<GridElem>,
        styles: StyleChain<'_>,
    ) -> SourceResult<Element> {
        let mut div = Element::new("div").attr("class", "grid");
        let Some(grid) = elem.grid.as_deref() else {
            // Only missing if the grid was never prepared; render nothing.
            return Ok(div);
        };
        div = div.attr("data-columns", grid.non_gutter_column_count().to_string());
        // Merged entries (covered by a span) have no cell of their own.
        for cell in grid.entries.iter().filter_map(Entry::as_cell) {
            let body = match cell.body.to_packed::<GridCell>() {
                Some(grid_cell) => &grid_cell.body,
                None => &cell.body,
            };
            let children =
                self.block_children(locator.next(&body.span()), body, styles, Mode::Fragment)?;
            let mut item = Element::new("div");
            if cell.colspan.get() > 1 {
                item = item.attr("data-colspan", cell.colspan.to_string());
            }
            if cell.rowspan.get() > 1 {
                item = item.attr("data-rowspan", cell.rowspan.to_string());
            }
            if let Some(grid_cell) = cell.body.to_packed::<GridCell>()
                && let Some(style) = cell_align(grid_cell.align.get(styles))
            {
                item = item.attr("style", style);
            }
            div = div.child(item.children(children));
        }
        Ok(div)
    }
}

/// `text-align` for a cell's resolved alignment, unless it is the start.
fn cell_align(align: Smart<Alignment>) -> Option<String> {
    match align.custom()?.x()? {
        HAlignment::Start => None,
        align => Some(super::style::text_align(align)),
    }
}
