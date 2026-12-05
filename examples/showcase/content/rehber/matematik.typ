#metadata((
  title: "Matematik",
  weight: 4,
  date: datetime(year: 2026, month: 11, day: 10),
  summary: "Denklemler MathML olarak; MathML'in karşılayamadığı yapılar SVG.",
  tags: ("Typst", "matematik"),
  categories: "içerik",
))<frontmatter>

#set math.equation(numbering: "(1)")

Satır içi matematik metnin çizgisine oturur: $a^2 + b^2 = c^2$ ve $sum_(k=1)^n k = (n(n+1))/2$.

Blok denklemler ortalanır ve numaralanabilir:

$ integral_0^infinity e^(-x^2) dif x = sqrt(pi) / 2 $ <gauss>

$ mat(1, 2; 3, 4) vec(x, y) = vec(5, 6) $ <matris>

@gauss Gauss integralidir; @matris ise bir doğrusal denklem sistemidir. Denklemler MathML'dir: seçilebilir, yazıyla büyür, ekran okuyucular okur.

= Açıklamalı denklem

#math.equation(
  block: true,
  alt: "e üzeri i pi artı bir eşittir sıfır",
  $ e^(i pi) + 1 = 0 $,
)

`alt` verilen denklemi ekran okuyucular bu açıklamayla okur.

= Denklemde metin

Denklem içindeki kalın, renkli ya da vurgulu yazı, bağlantılar, kutular ve eğik kesirler de MathML'de kalır:

$ #text(fill: rgb("#1d6fa5"))[$F$] = #strong[m] dot a quad "burada" #link("https://tr.wikipedia.org/wiki/Kuvvet")[kuvvet] quad #box(fill: rgb("#fde68a"), inset: 2pt, radius: 2pt)[özet] quad frac(1, 2, style: "skewed") $

= SVG'ye düşen denklem

`cancel` gibi MathML'de karşılığı olmayan bir yapı içeren denklemin tamamı SVG çizimi olur; sayfanın geri kalanı MathML kalır:

$ (x dot cancel(y)) / cancel(y) = x $
