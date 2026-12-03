#metadata((
  title: "Atıflar ve kaynakça",
  date: datetime(year: 2026, month: 11, day: 17),
  summary: "Typst'in kaynakça motoruyla atıflar; atıf ile kaynak arasında iki yönlü bağlantı.",
  tags: ("Typst", "kaynakça"),
  categories: "rehber",
))<frontmatter>

#set text(lang: "tr")

Dizgi sistemlerinin klasiği @knuth1984'tür. Hesaplanabilirlik kavramı ise @turing1936 ile başlar. Yan yana atıflar gruplanır @knuth1984 @turing1936.

Her atıf kaynakçadaki girdiye, her girdi ilk atfa bağlanır.

#bibliography("kaynaklar.bib", title: "Kaynakça", style: "apa")
