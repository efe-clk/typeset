#metadata((
  title: "Tablolar, şekiller ve görseller",
  date: datetime(year: 2026, month: 11, day: 6),
  summary: "Birleşik hücreli tablolar, numaralı şekiller ve farklı boyutlarda üretilen görseller.",
  tags: ("Typst", "görsel"),
  categories: "rehber",
  series: "Temeller",
  image: "manzara.jpg",
))<frontmatter>

#set text(lang: "tr")

= Tablo

#figure(
  table(
    columns: 3,
    table.header[Öğe][HTML][Not],
    [`table`], [`<table>`], [başlık ve alt satırla],
    table.cell(colspan: 2)[İki sütunluk hücre], [`colspan`],
    table.cell(rowspan: 2)[İki satırlık], [`rowspan`], [birinci],
    [`rowspan`], [ikinci],
    table.footer[Toplam][3 öğe][],
  ),
  caption: [Typst tablosu HTML tablosu olur.],
) <tablo>

@tablo gibi şekillere numarasıyla başvurulabilir.

= Görsel

#figure(
  image("manzara.jpg", alt: "Güneşli bir gökyüzünün altında yeşil tepeler"),
  caption: [Bu görsel 480, 800 ve 1200 piksel genişliklerde, AVIF ve JPEG olarak yayımlanır.],
) <manzara>

@manzara aynı zamanda bu yazının paylaşım görselidir (frontmatter `image`).

= Izgara ve sütunlar

#grid(
  columns: 2,
  [*Sol hücre* \ Izgaralar `<div class="grid">` olur; düzeni tema CSS'i kurar.],
  [*Sağ hücre* \ Küçük ekranlarda tek sütuna iner.],
  grid.cell(colspan: 2)[*İki sütunluk hücre*],
)

#columns(2)[
  Sütunlar `<div class="columns">` olur ve metin aranabilir kalır. Bu paragraf geniş ekranda iki sütuna yayılır, telefonda tek sütunda okunur. Metin uzadıkça ikinci sütuna akar.
]
