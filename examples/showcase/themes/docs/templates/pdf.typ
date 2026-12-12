// The PDF of a page: Typeset's own layout (`pdf-template` of `@typeset/web`) with
// the theme's colour for headings and links, and the page's address at the
// end. A site can replace it with its own `templates/pdf.typ`.

#import "@typeset/web:0.1.0" as typeset

#let accent = rgb(typeset.site.theme.options.accent)

#let template(body) = {
  show heading: set text(fill: accent)
  show link: set text(fill: accent)
  typeset.pdf-template({
    body
    let address = typeset.site.base_url.trim("/", at: end) + typeset.page().url
    v(2em)
    align(center, text(size: 8.5pt, fill: luma(110), link(address)))
  })
}
