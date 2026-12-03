#metadata((
  title: "Matematik",
  date: datetime(year: 2026, month: 11, day: 10),
  summary: "Satır içi ve numaralı denklemler, MathML olarak.",
  tags: ("Typst", "matematik"),
  categories: "rehber",
))<frontmatter>

#set math.equation(numbering: "(1)")

Satır içi matematik metnin taban çizgisine oturur: $a^2 + b^2 = c^2$ ve $sum_(k=1)^n k = (n(n+1))/2$.

Blok denklemler numaralanabilir:

$ integral_0^infinity e^(-x^2) dif x = sqrt(pi) / 2 $ <gauss>

$ mat(1, 2; 3, 4) vec(x, y) = vec(5, 6) $ <matris>

@gauss Gauss integralidir; @matris ise bir doğrusal denklem sistemidir. Numaralar HTML metnidir; denklemler MathML'dir: seçilebilir, büyütülebilir ve ekran okuyucularla okunabilir.
