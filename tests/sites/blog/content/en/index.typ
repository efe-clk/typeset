#import "@typeset/web:0.1.0": collection

#metadata((title: "Home"))<frontmatter>

Welcome. Latest news:

#for item in collection("news") [
  - #link(item.url, item.title)
]
