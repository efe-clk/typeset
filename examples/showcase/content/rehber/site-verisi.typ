#import "@tfw/web:0.1.0": site, page, pages, collection, terms, page-link

#metadata((
  title: "Site verisi",
  weight: 9,
  date: datetime(year: 2026, month: 11, day: 24),
  summary: "Sayfalar @tfw/web ile siteyi okur: başlık, sayfalar, koleksiyonlar, terimler.",
  tags: ("site verisi", "Typst"),
  categories: "içerik",
  series: "İleri konular",
))<frontmatter>

Bu sayfa kendisini ve siteyi `@tfw/web` paketinden okur; aşağıdaki her değer derlemede hesaplanır.

= Bu sayfa

#let me = page()
- Adres: `#me.url`
- Kaynak: `#me.path`
- Dil: #me.lang, yazar: #me.authors.join(", ")
- Etiketler: #me.terms.tags.join(", ")

= Site

- Başlık: #site.title, diller: #site.languages.join(", ")
- Toplam sayfa: #pages().len()
- Taksonomiler: #site.taxonomies.join(", ")

= Son haberler

// In the build's first pass every date is still `none`: a page that fails
// there is left out of the lists the other pages see, so check it.
#let news = collection("haberler")
#for item in news.slice(0, calc.min(3, news.len())) [
  - #page-link(item.path)[#item.title]#if item.date != none [ (#item.date.display("[day].[month].[year]"))]
]

= Etiketler

#table(
  columns: 2,
  table.header[Etiket][Sayfa sayısı],
  ..terms("tags").map(tag => (link(tag.url, tag.name), str(tag.pages.len()))).flatten()
)
