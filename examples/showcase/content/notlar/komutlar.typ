#metadata((title: "Komutlar", weight: 2, summary: "En çok kullanılan komutlar."))<frontmatter>

#set text(lang: "tr")

#table(
  columns: 2,
  table.header[Komut][Ne yapar],
  [`tfw build`], [Siteyi `dist/` klasörüne derler.],
  [`tfw dev`], [Değişiklikte yenilenen yerel sunucu.],
  [`tfw check`], [Derler ve denetler, yazmaz.],
  [`tfw vendor`], [Paketleri `vendor/packages/`'a kopyalar.],
  [`tfw doctor`], [Kurulumu denetler.],
)
