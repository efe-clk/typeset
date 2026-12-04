#metadata((
  title: "Atıflar ve kaynakça",
  weight: 8,
  date: datetime(year: 2026, month: 11, day: 17),
  summary: "Typst'in kaynakça motoruyla atıflar; atıf ile kaynak arasında iki yönlü bağlantı.",
  tags: ("Typst", "kaynakça"),
  categories: "içerik",
))<frontmatter>

Typst'in tasarımı @maedje2022'de, artımlı derlemesi @haug2022'de anlatılır. Dizgi sistemlerinin klasiği ise @knuth1984'tür. Yan yana atıflar gruplanır @maedje2022 @haug2022.

Her atıf kaynakçadaki girdiye, her girdi ilk atfa bağlanır.

#bibliography("kaynaklar.bib", title: "Kaynakça", style: "apa")
