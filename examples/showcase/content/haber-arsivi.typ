#import "@typeset/web:0.1.0": group-by, page-link, pages

#metadata((
  title: "Haber arşivi",
  summary: "Bütün haberler, yıllara ve aylara göre.",
  menu: (name: "main", title: "Arşiv", parent: "/haberler/"),
))<frontmatter>

#let news = pages(collection: "haberler", sort: "-date")

#for year in group-by(news, "year") [
  = #year.name

  #for month in group-by(year.pages, "month") [
    == #month.date.display("[month].[year]")

    #for item in month.pages [
      - #page-link(item.path)[#item.title]
    ]
  ]
]
