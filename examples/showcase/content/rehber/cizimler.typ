#import "@typeset/web:0.1.0": class, raw-html, as-svg
#import "@local/guide-kit:0.1.0": callout, badge

#metadata((
  title: "Çizimler ve işaretler",
  weight: 7,
  date: datetime(year: 2026, month: 11, day: 21),
  summary: "Şekiller SVG olur; @typeset/web ile sınıf, ham HTML ve zorla SVG; sitenin kendi paketi.",
  tags: ("Typst", "görsel", "paketler"),
  categories: "içerik",
))<frontmatter>

= Şekiller

Typst'in çizim öğeleri satır içi SVG olarak yazılır; siyah renk temanın metin rengini alır, koyu temada da görünür.

#figure(
  stack(
    dir: ltr,
    spacing: 12pt,
    rect(width: 60pt, height: 40pt, radius: 4pt, stroke: 1.5pt),
    circle(radius: 20pt, fill: rgb("#0b5cad")),
    polygon(fill: rgb("#e0a33a"), (0pt, 40pt), (25pt, 0pt), (50pt, 40pt)),
  ),
  caption: [Dikdörtgen, daire ve üçgen.],
)

= `@typeset/web` işaretleri

#class("note")[`class` bir bloğu `<div class="note">` yapar; görünümü temadan gelir.]

Satır içinde de çalışır: #class("badge", inline: true)[yeni] ya da paketteki #badge[kısayol].

`raw-html` HTML'i olduğu gibi yazar:

#raw-html("<details><summary>Ayrıntılar</summary><p>Bu kutu tarayıcının kendi açılır öğesidir.</p></details>")

`as-svg` bir içeriği, metin olarak yazılabilecek olsa bile, SVG'ye çevirir:

#as-svg(alt: "Kutulu ve döndürülmüş Typeset yazısı")[
  #box(stroke: 1pt, inset: 6pt, rotate(-8deg)[*Typeset*])
]

= Sitenin kendi paketi

#callout(title: "Paket")[Bu kutu, sitenin `vendor/packages/` klasöründeki `@local/guide-kit` paketinden gelir. Paketler siteyle saklanınca derleme ağ olmadan çalışır (`typeset vendor`).]
