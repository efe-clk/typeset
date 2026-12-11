#import "@typeset/web:0.1.0": site, collection, terms, page-link, class
#import "@local/guide-kit:0.1.0": callout

#metadata((
  title: "Typeset Rehberi",
  summary: "Typst dosyalarından statik web sitesi üreten Typeset'in rehberi; Typeset ile, anlattığı bütün özellikleri kullanarak yazıldı.",
  // The site's own template, templates/home.html.
  template: "home.html",
))<frontmatter>

*Typeset*, Typst ile yazdığınız dosyaları hızlı, erişilebilir ve arama motorlarına hazır bir web sitesine çevirir. Bu sitenin kendisi de öyle yapıldı: her bölüm, anlattığı özelliği kendisi kullanır. Kaynağı depodaki `examples/showcase/` klasöründedir.

#callout(title: "Nereden başlamalı")[
  #page-link("rehber/kurulum.typ")[Kurulum] bölümüyle başlayın; on dakikada ilk siteniz yayında olur.
]

= Rehber

#let chapters = collection("rehber")
#for chapter in chapters [
  + #page-link(chapter.path)[#chapter.title]: #chapter.summary
]

= Konular

#for tag in terms("tags") [
  #link(tag.url)[#tag.name] (#tag.pages.len())
  #h(0.6em)
]

= Neler var?

#class("feature-grid")[
  #grid(
    columns: 3,
    [*Anlamlı HTML* \ Başlıklar, listeler, tablolar, dipnotlar, kaynakça; matematik MathML olarak.],
    [*Site motoru* \ Koleksiyonlar, etiketler, sayfalama, beslemeler, çok dil, arama.],
    [*Yayına hazır* \ Paylaşım görselleri, PDF sürümleri, site haritası, Docker ile yayın.],
  )
]
