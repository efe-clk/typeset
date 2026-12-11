#import "@local/guide-kit:0.1.0": callout

#metadata((
  title: "Metin yazmak",
  weight: 3,
  date: datetime(year: 2026, month: 11, day: 2),
  updated: datetime(year: 2026, month: 12, day: 1),
  summary: "Başlıklar, vurgular, listeler, alıntılar ve dipnotlar HTML'de nasıl görünür.",
  tags: ("Typst", "metin"),
  categories: "içerik",
  series: "İlk adımlar",
  author: ("Ada Yılmaz", "Can Demir"),
  // The old address redirects here.
  aliases: "/belgeler/metin/",
  // A free field: the theme shows a table of contents.
  toc: true,
))<frontmatter>

#set heading(numbering: "1.")

Typst'in metin öğeleri anlamlarını koruyarak HTML'e çevrilir. Bu sayfanın içindekiler kutusu frontmatter'daki `toc: true` alanından gelir; yazarları iki kişidir; eski adresi `/belgeler/metin/` buraya yönlendirir.

= Vurgular

Metin _eğik_, *kalın*, #underline[altı çizili], #strike[üstü çizili] ya da #overline[üst çizgili] olabilir. Kimyada H#sub[2]O, matematikte x#super[2] yazılır. Önemli yerler #highlight[vurgulanır]; #smallcaps[küçük büyük harfler] de vardır.

Tırnaklar sayfanın diline göredir: "Merhaba" ve 'dünya'. \
Bu satır bir satır sonuyla bölündü.

Typst'te verilen yazı biçimleri de web sayfasına taşınır: #text(fill: rgb("#b5179e"))[renkli], #text(size: 1.3em)[büyük], #text(weight: "bold")[kalın] ve #text(style: "italic")[eğik] yazı, #text(font: "DejaVu Sans Mono")[eş aralıklı yazı tipi]. Başka dildeki sözcükler o dille işaretlenir: #text(lang: "en")[typesetting], böylece ekran okuyucular doğru okur.

= Listeler

== Madde ve numara <listeler>

- Birinci madde
- İkinci madde
  - İç içe madde
- Üçüncü madde

#enum(start: 5)[Beşten başlayan][numaralı liste]

#enum(numbering: "a)")[Harfle][numaralanan liste]

#list(marker: [→])[Kendi işaretiyle][madde listesi]

== Tanımlar

/ HTML: Web sayfalarının dili.
/ Typst: Dizgi sistemi ve programlama dili.

= Alıntılar

Satır içi bir alıntı: #quote[Az, çoktur.]

#quote(block: true, attribution: [Ludwig Mies van der Rohe])[
  Az, çoktur.
]

= Dipnotlar <dipnotlar>

Dipnotlar sayfanın sonunda toplanır#footnote[Bu bir dipnottur; geri dönüş bağlantısı vardır.] ve iki yönlü bağlantılıdır#footnote[İkinci dipnot.].

Bağlantılar dış adreslere (#link("https://typst.app")[Typst]) ve site içine (#link("/hakkinda/")[hakkında]) gidebilir; @listeler gibi başlık başvuruları da çalışır.

#callout(kind: "warning", title: "Dikkat")[Altıncı düzeyden derin başlıkların HTML'de karşılığı yoktur; Typeset bunlar için uyarır.]

#line(length: 100%)

Tam genişlikte bir `line` yatay çizgi (`<hr>`) olur.

= HTML öğeleri

Typst'in `html` modülüyle bir HTML öğesi doğrudan yazılabilir; içi yine Typst içeriğidir:

#html.details[
  #html.summary[Ayrıntıları göster]
  Bu metin `html.details` ile açılır kapanır bir kutunun içinde. Kısayol: #html.elem("kbd")[Ctrl] + #html.elem("kbd")[K].
]
