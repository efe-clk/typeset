#metadata((
  title: "Guide",
  summary: "Step-by-step guides for writing, styling, scripting, and deploying a Typeset site.",
  weight: 1,
  translation_key: "guide",
))<frontmatter>

#import "@typeset/web:0.1.0": pages, page-link

Follow the guide in order to go from an empty folder to a deployed production site:

#for p in pages(collection: "guide") [
  - #page-link(p.path)[*#p.title*] — #p.summary
]
