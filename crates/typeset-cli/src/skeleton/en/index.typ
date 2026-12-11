#import "@typeset/web:0.1.0": collection, site

#metadata((title: "Home"))<frontmatter>

Welcome to #site.title.

= Latest posts

#let posts = collection("posts")
#for post in posts.slice(0, calc.min(5, posts.len())) [
  - #link(post.url, post.title)#if post.date != none [ — #post.date.display("[year]-[month]-[day]")]
]
