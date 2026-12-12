#metadata((
  title: "Her sayfanın PDF sürümü",
  date: datetime(year: 2026, month: 11, day: 30),
  editor: "ada",
  summary: "Sayfalar Typst'in kendi dizgisiyle PDF olarak da yayınlanabiliyor.",
  tags: ("PDF", "duyuru"),
  categories: "özellik",
  series: "Yol haritası",
))<frontmatter>

`site.toml`'da `[build] pdf = true` yazınca her sayfanın yanına PDF'i yazılır: bu sayfanınki `/haberler/pdf-surumleri/pdf-surumleri.pdf`. Düzen `templates/pdf.typ`'den gelir.

#set par(justify: true)

PDF'te sayfanın `#set` ayarları geçerlidir; web sayfasında görünüş temanın CSS'idir.
