#import "@typeset/web:0.1.0": collection, page-link

#metadata((
  title: "Guide",
  summary: "From installing Typeset to publishing a site.",
  translation_key: "guide",
))<frontmatter>

Most chapters are in Turkish only; translated ones link to each other.

#for chapter in collection("guide") [
  + #page-link(chapter.path)[#chapter.title]
]
