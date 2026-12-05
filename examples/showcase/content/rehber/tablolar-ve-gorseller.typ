#metadata((
  title: "Tablolar ve görseller",
  weight: 6,
  date: datetime(year: 2026, month: 11, day: 6),
  summary: "Birleşik hücreli tablolar, numaralı şekiller, ızgaralar ve farklı boyutlarda üretilen görseller.",
  tags: ("Typst", "görsel"),
  categories: "içerik",
  // This page's sharing image: its own photo, not a drawn one.
  image: "manzara.jpg",
))<frontmatter>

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
  caption: [480, 800 ve 1200 piksel genişlikte, AVIF ve JPEG olarak yayınlanır.],
) <manzara>

@manzara aynı zamanda bu sayfanın paylaşım görselidir (frontmatter `image`).

Bir PDF dosyası da görsel olarak kullanılabilir: ilk sayfası (ya da `page` ile seçilen sayfa) SVG'ye çevrilip yayınlanır.

#image("diyagram.pdf", alt: "Typst'ten PDF'e, PDF'ten SVG'ye giden üç kutulu bir akış")

= Izgara ve sütunlar

#grid(
  columns: 2,
  [*Sol hücre* \ Izgaralar `<div class="grid">` olur; düzeni tema kurar.],
  [*Sağ hücre* \ Küçük ekranlarda tek sütuna iner.],
  grid.cell(colspan: 2)[*İki sütunluk hücre*],
)

#columns(2)[
  Sütunlar `<div class="columns">` olur ve metin aranabilir kalır. Bu paragraf geniş ekranda iki sütuna yayılır, telefonda tek sütunda okunur. Metin uzadıkça ikinci sütuna akar.
]
