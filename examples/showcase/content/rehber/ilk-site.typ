#import "@typeset/web:0.1.0": page-link
#import "../_ortak.typ": gosterir

#metadata((
  title: "Bir sitenin yapısı",
  weight: 2,
  date: datetime(year: 2026, month: 12, day: 4),
  summary: "Klasörler, adresler, frontmatter ve sayfalar arası bağlantılar.",
  tags: ("başlangıç", "Typst"),
  categories: "başlangıç",
  series: "İlk adımlar",
))<frontmatter>

#gosterir[tablo][`page-link`][başlığa bağlantı]

= Klasörler

```text
sitem/
├── site.toml        ayarlar
├── content/         sayfalar (.typ)
├── templates/       şablonlar (isteğe bağlı)
├── assets/          CSS ve görseller
├── static/          olduğu gibi kopyalanan dosyalar
└── themes/          temalar
```

= Dosyadan adrese <adresler>

#table(
  columns: 2,
  table.header[Dosya][Adres],
  [`content/index.typ`], [`/`],
  [`content/hakkinda.typ`], [`/hakkinda/`],
  [`content/rehber/index.typ`], [`/rehber/`],
  [`content/rehber/kurulum.typ`], [`/rehber/kurulum/`],
  [`content/en/about.typ`], [`/en/about/`],
)

= Sayfalar arası bağlantı

Bir sayfaya dosyasıyla bağlanın: #page-link("kurulum.typ")[kurulum], #page-link("../hakkinda.typ")[hakkında] ya da bir başlığa: #page-link("yazmak.typ#dipnotlar")[dipnotlar]. Adres değişse de bağlantı çalışır; olmayan sayfaya bağlantı derleme hatasıdır. Aynı sayfadaki bir başlığa etiketiyle bağlanılır: #link(<adresler>)[dosyadan adrese].
