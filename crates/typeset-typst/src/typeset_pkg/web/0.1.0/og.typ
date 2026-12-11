// Built into typeset: the Open Graph image of a page, when neither the site
// nor its theme has a `templates/og.typ`. typeset gives the page a default size
// of 600 × 315 pt and turns it into a 1200 × 630 pixel PNG.

#import "lib.typ": page as current-page, site

#let page-data = current-page()
#let title = page-data.at("title", default: none)
#let title = if title == none { site.at("title", default: "") } else { title }
#let summary = page-data.at("summary", default: none)
#let domain = site.at("base_url", default: "").replace(regex("^https?://"), "").trim("/", at: end)
#let site-title = site.at("title", default: "")
#let accent = rgb("#2f5d8a")

#set page(fill: rgb("#fbfaf7"), margin: (x: 44pt, y: 36pt))
#set text(fill: rgb("#1d1d1f"), size: 15pt)
#set par(leading: 0.5em)

#place(left + top, dx: -44pt, dy: -36pt, rect(width: 10pt, height: 315pt, fill: accent))

#grid(
  rows: (auto, 1fr, auto),
  row-gutter: 14pt,
  text(fill: accent, weight: "bold", size: 15pt, site-title),
  align(horizon, stack(
    spacing: 14pt,
    text(
      weight: "bold",
      size: if title.clusters().len() > 70 { 26pt } else if title.clusters().len() > 40 { 32pt } else { 40pt },
      title,
    ),
    if summary != none and summary != title {
      text(fill: rgb("#55575c"), size: 15pt, if summary.clusters().len() > 160 {
        summary.clusters().slice(0, 150).join() + "…"
      } else { summary })
    },
  )),
  text(fill: rgb("#55575c"), size: 12pt, domain),
)
