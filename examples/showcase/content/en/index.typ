#import "@tfw/web:0.1.0": collection, page-link

#metadata((
  title: "tfw Showcase",
  summary: "An example site showing every feature of tfw, which turns Typst files into a static website.",
  translation_key: "home",
))<frontmatter>

This is the English side of the showcase. Languages live in their own folders (`content/en/`), get their own collections, feeds and term pages, and link to their translations.

= Posts

#for post in collection("posts") [
  - #page-link(post.path)[#post.title]
]
