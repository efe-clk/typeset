#import "../_ortak.typ": gosterir
#import "@typeset/web:0.1.0": data-file, group-by, page, page-link, pages

#metadata((
  title: "Veri ve sorgular",
  weight: 10,
  date: datetime(year: 2026, month: 11, day: 24),
  summary: "Veri dosyaları, veriden üretilen sayfalar, sorgular ve birbiriyle ilişkili sayfalar.",
  tags: ("site verisi", "Typst"),
  categories: "içerik",
  series: "İleri konular",
))<frontmatter>

#gosterir[veri dosyası][veriden sayfa][sorgular][seriler]

= Veri dosyası

`data/` klasöründeki bir dosya her sayfadan adıyla okunur. Bu tablo `data/team.toml`'dan geliyor:

#let team = data-file("team").members
#table(
  columns: 3,
  table.header[Ad][Görev][Katıldı],
  ..team.map(m => (m.name, m.role.tr, m.joined.display("[day].[month].[year]"))).flatten()
)

Yanındaki `data/team.schema.toml` her kayıtta ne olacağını söyler; eksik ya da yanlış bir alan satırıyla gösterilir.

= Her kayda bir sayfa

`content/ekip/_from_data.toml` aynı dosyadaki her kişi için bir sayfa üretir: #team.map(m => page-link("/content/ekip/" + m.code + ".typ")[#m.name]).join(", "). Sayfanın içi `_item.typ`'dedir.

= Sorgular

`pages(…)` sayfaları süzer ve sıralar, `group-by` gruplar. Rehberin en uzun üç bölümü:

#for chapter in pages(collection: "rehber", sort: "-reading_time", limit: 3) [
  + #page-link(chapter.path)[#chapter.title]
]

Haberler yıllara göre: #group-by(pages(collection: "haberler"), "year").map(y => [#y.name (#y.pages.len())]).join(", "). Tamamı #page-link("../haber-arsivi.typ")[haber arşivinde].

= İlişkili sayfalar

Bu bölüm bir serinin parçası: #page().series.name, #page().series.position. sırada. Serinin öteki bölümlerini, ilgili sayfaları, önceki ve sonraki bölümü tema kendiliğinden gösterir.
