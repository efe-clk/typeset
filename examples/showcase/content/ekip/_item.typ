#import "@typeset/web:0.1.0": item, page, page-link, pages

#let member = item()

#eval(member.about.tr, mode: "markup")

Ekibe #member.joined.display("[day].[month].[year]") tarihinde katıldı.

// The news that name this member as their editor.
#let edited = pages(
  collection: "haberler",
  where: p => p.frontmatter.at("editor", default: none) == member.code,
  sort: "-date",
)
#if edited.len() > 0 [
  = Hazırladığı haberler

  #for news in edited [
    - #page-link(news.path)[#news.title]
  ]
]
