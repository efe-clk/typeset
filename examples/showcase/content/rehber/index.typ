#import "@typeset/web:0.1.0": collection, page-link

#metadata((
  title: "Rehber",
  summary: "Typeset'i kurmaktan siteyi yayına almaya kadar, bölüm bölüm.",
  translation_key: "guide",
))<frontmatter>

Bölümler okuma sırasıyla dizilidir: koleksiyon `sort_by = "weight"` ile sıralanır, her sayfa sırasını frontmatter'daki `weight` ile verir.

#for chapter in collection("rehber") [
  + #page-link(chapter.path)[*#chapter.title*] \ #chapter.summary
]
