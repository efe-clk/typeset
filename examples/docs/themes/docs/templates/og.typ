// The theme's Open Graph image: the preview shown when a page is shared.
// Typeset lays it out on a 600 × 315 pt page and saves a 1200 × 630 px PNG.
// It reads the page like any page does, through `@typeset/web`. (Imported
// under a name: `page` would hide Typst's own `page` function.)

#import "@typeset/web:0.1.0" as typeset

#let this = typeset.page()
#let title = this.at("title", default: none)
#let title = if title == none { typeset.site.title } else { title }
#let summary = this.at("summary", default: none)
#let date = this.at("date", default: none)
#let tags = this.at("terms", default: (:)).at("tags", default: ())

#let bg = rgb("#111716")
#let text-colour = rgb("#e4e9e8")
#let muted = rgb("#9fadaa")
#let accent = rgb(typeset.site.theme.options.accent_dark)

#set page(fill: bg, margin: (x: 40pt, y: 34pt))
#set text(fill: text-colour, size: 14pt)

#grid(
  rows: (auto, 1fr, auto),
  row-gutter: 12pt,
  grid(
    columns: (auto, 1fr),
    column-gutter: 8pt,
    align: horizon,
    image("../assets/images/favicon.svg", height: 18pt),
    text(fill: accent, weight: "bold", typeset.site.title),
  ),
  align(horizon, stack(
    spacing: 16pt,
    text(
      weight: "bold",
      size: if title.clusters().len() > 60 { 26pt } else { 34pt },
      title,
    ),
    if summary != none { text(fill: muted, summary) },
  )),
  grid(
    columns: (1fr, auto),
    align: (left + horizon, right + horizon),
    stack(dir: ltr, spacing: 6pt, ..tags.map(tag => box(
      fill: rgb("#1b2322"),
      inset: (x: 7pt, y: 4pt),
      radius: 4pt,
      text(fill: accent, size: 11pt, "#" + tag),
    ))),
    if date != none { text(fill: muted, size: 12pt, date.display("[day].[month].[year]")) },
  ),
)
