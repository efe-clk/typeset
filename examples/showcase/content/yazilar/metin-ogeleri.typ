#import "@local/showcase-kit:0.1.0": callout

#metadata((
  title: "Metin öğeleri",
  date: datetime(year: 2026, month: 11, day: 2),
  updated: datetime(year: 2026, month: 11, day: 20),
  summary: "Başlıklar, vurgular, listeler, alıntılar ve dipnotlar HTML'de nasıl görünür.",
  tags: ("Typst", "metin"),
  categories: "rehber",
  series: "Temeller",
  author: ("Ada Yılmaz", "Can Demir"),
  aliases: "/eski/metin-ogeleri/",
  translation_key: "text-elements",
  toc: true,
))<frontmatter>

#set text(lang: "tr")
#set heading(numbering: "1.")

Typst'in metin öğeleri anlamlarını koruyarak HTML'e çevrilir. Bu sayfanın içindekiler kutusu, frontmatter'daki `toc: true` alanını okuyan temadan gelir.

= Vurgular

Metin _eğik_, *kalın*, #underline[altı çizili], #strike[üstü çizili] ya da #overline[üst çizgili] olabilir. Kimyada H#sub[2]O, matematikte x#super[2] yazılır. Önemli yerler #highlight[vurgulanır]; #smallcaps[küçük büyük harfler] de desteklenir.

Tırnaklar dile göre akıllıdır: "Merhaba" ve 'dünya'. \
Bu satır bir satır sonuyla bölündü.

= Listeler

== Madde ve numara <listeler>

- Birinci madde
- İkinci madde
  - İç içe madde
- Üçüncü madde

#enum(start: 5)[Beşten başlayan][Numaralı liste]

== Tanımlar

/ HTML: Web sayfalarının dili.
/ Typst: Dizgi sistemi ve programlama dili.

= Alıntılar

Satır içi bir alıntı: #quote[Az, çoktur.]

#quote(block: true, attribution: [Ludwig Mies van der Rohe])[
  Az, çoktur.
]

= Dipnotlar ve bağlantılar

Dipnotlar sayfanın sonunda toplanır#footnote[Bu bir dipnottur; geri dönüş bağlantısı vardır.] ve iki yönlü bağlantılıdır#footnote[İkinci dipnot.].

Bağlantılar dış adreslere (#link("https://typst.app")[Typst]) ve site içine (#link("/hakkinda/")[hakkında]) gidebilir; @listeler gibi başlık başvuruları da çalışır.

#callout(kind: "warning", title: "Dikkat")[Altıncı düzey ve sonraki başlıklar HTML'de yoktur; tfw bunlar için uyarır.]

#line(length: 100%)

Tam genişlikte bir `line` yatay çizgi (`<hr>`) olur.
