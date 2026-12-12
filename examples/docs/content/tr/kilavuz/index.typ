#metadata((
  title: "Kılavuz",
  summary: "Bir Typeset sitesini yazma, biçimlendirme, betikleme ve yayına alma adımları.",
  weight: 1,
  translation_key: "guide",
))<frontmatter>

#import "@typeset/web:0.1.0": pages, page-link

Boş bir klasörden yayındaki bir siteye adım adım ilerleyin:

#for p in pages(collection: "kilavuz") [
  - #page-link(p.path)[*#p.title*] — #p.summary
]
