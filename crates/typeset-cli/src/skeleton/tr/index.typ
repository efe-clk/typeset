#import "@typeset/web:0.1.0": collection, site

#metadata((title: "Ana sayfa"))<frontmatter>
#set text(lang: "tr")

#site.title sitesine hoş geldiniz.

= Son yazılar

#let posts = collection("yazilar")
#for post in posts.slice(0, calc.min(5, posts.len())) [
  - #link(post.url, post.title)#if post.date != none [ — #post.date.display("[day].[month].[year]")]
]
