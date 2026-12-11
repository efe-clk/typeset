#import "@typeset/web:0.1.0": collection, page-link

#metadata((
  title: "Typeset Guide",
  summary: "The guide to Typeset, which turns Typst files into a static website, written with every feature it describes.",
  template: "home.html",
))<frontmatter>

*Typeset* turns the files you write in Typst into a fast, accessible website. This is the English side of its guide: languages live in their own folders (`content/en/`), get their own collections, feeds and term pages, and link to their translations.

= Guide

#for chapter in collection("guide") [
  - #page-link(chapter.path)[#chapter.title]
]
