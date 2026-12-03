#import "@tfw/web:0.1.0": site, page, pages, collection, terms, page-link

#metadata((
  title: "Site verisi",
  date: datetime(year: 2026, month: 11, day: 24),
  summary: "Sayfalar @tfw/web ile siteyi okur: başlık, sayfalar, koleksiyonlar, terimler.",
  tags: ("site verisi", "Typst"),
  categories: "rehber",
  series: "Temeller",
))<frontmatter>

#set text(lang: "tr")

Bu sayfa kendisini ve siteyi `@tfw/web` paketinden okur.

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

= Notlar koleksiyonu

Ağırlığa (`weight`) göre sıralı:

#for note in collection("notlar") [
  + #page-link(note.path)[#note.title]
]

= Etiketler

#table(
  columns: 2,
  table.header[Etiket][Yazı sayısı],
  ..terms("tags").map(tag => (link(tag.url, tag.name), str(tag.pages.len()))).flatten()
)

= Sayfa bağlantıları

`page-link` kaynak dosyaya bağlanır; adres derlemede bulunur ve kırık bağlantı derleme hatasıdır: #page-link("metin-ogeleri.typ#vurgular")[Metin öğeleri → Vurgular].
