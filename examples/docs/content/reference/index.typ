#metadata((
  title: "Reference",
  summary: "Configuration keys, CLI commands, and 1.0 compatibility guarantees.",
  weight: 2,
  translation_key: "reference",
))<frontmatter>

#import "@typeset/web:0.1.0": pages, page-link

Technical reference for Typeset 1.0:

#for p in pages(collection: "reference") [
  - #page-link(p.path)[*#p.title*] — #p.summary
]
