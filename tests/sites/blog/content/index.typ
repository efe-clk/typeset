#import "@typeset/web:0.1.0": collection, page-link, site

#metadata((title: "Ana sayfa"))<frontmatter>
#set text(lang: "tr")

#site.title sitesine hoş geldiniz. Bu site #link("https://typst.app")[Typst] ile yazıldı.

= Son haberler

#for item in collection("haberler").slice(0, 2) [
  - #link(item.url, item.title) (#item.date.display("[day].[month].[year]"))
]

Ayrıntılar için #page-link("hakkinda.typ")[hakkında sayfasına] bakın.
