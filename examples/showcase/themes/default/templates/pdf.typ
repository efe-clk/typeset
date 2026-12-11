// The PDF of a page: tfw's own layout (`pdf-template` of `@typeset/web`) with
// the theme's colour for headings and links, and the page's address at the
// end. A site can replace it with its own `templates/pdf.typ`.

#import "@typeset/web:0.1.0" as tfw

#let accent = rgb("#0b5cad")

#let template(body) = {
  show heading: set text(fill: accent)
  show link: set text(fill: accent)
  tfw.pdf-template({
    body
    let address = tfw.site.base_url.trim("/", at: end) + tfw.page().url
    v(2em)
    align(center, text(size: 8.5pt, fill: luma(110), link(address)))
  })
}
