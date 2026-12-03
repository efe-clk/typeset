#import "@tfw/web:0.1.0": site, collection, terms, page-link, class
#import "@local/showcase-kit:0.1.0": callout

#metadata((
  title: "tfw Vitrin",
  summary: "Typst dosyalarından statik web sitesi üreten tfw'nin bütün özelliklerini gösteren örnek site.",
  translation_key: "home",
))<frontmatter>

#set text(lang: "tr")

Bu site *tfw* ile Typst dosyalarından üretildi. Her sayfa bir özelliği gösterir; kaynağı `examples/showcase/` klasöründedir.

#callout(title: "Nasıl okunur")[
  Her yazının altındaki etiketlerden aynı konudaki yazılara, sayfanın altındaki beslemelerden Atom ve RSS'e ulaşabilirsiniz.
]

= Son yazılar

#for post in collection("yazilar").slice(0, 3) [
  - #page-link(post.path)[#post.title] — #post.date.display("[day].[month].[year]")
]

#page-link("yazilar/index.typ")[Bütün yazılar →]

= Konular

#for tag in terms("tags") [
  #link(tag.url)[#tag.name] (#tag.pages.len())
  #h(0.5em)
]

= Neler var?

#class("feature-grid")[
  #grid(
    columns: 3,
    [*Typst öğeleri* \ Başlıklar, listeler, tablolar, dipnotlar, kaynakça.],
    [*Matematik ve çizim* \ Denklemler ve şekiller erişilebilir SVG olarak.],
    [*Site motoru* \ Koleksiyonlar, etiketler, sayfalama, beslemeler.],
  )
]
