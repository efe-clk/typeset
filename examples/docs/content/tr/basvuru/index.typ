#metadata((
  title: "Başvuru",
  summary: "Yapılandırma anahtarları, komutlar ve 1.0 uyumluluk güvencesi.",
  weight: 2,
  translation_key: "reference",
))<frontmatter>

#import "@typeset/web:0.1.0": pages, page-link

Typeset 1.0 teknik başvuru belgeleri:

#for p in pages(collection: "basvuru") [
  - #page-link(p.path)[*#p.title*] — #p.summary
]
