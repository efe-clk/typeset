#import "@typeset/web:0.1.0": class, raw-html, as-svg

#class("note")[A *block* with a class.]

Text with #class("badge new", inline: true)[an inline class] inside.

#class("box")[
  = Heading inside

  Two paragraphs.
]

#raw-html("<iframe src=\"https://example.com/\"></iframe>")

Inline #raw-html("<kbd>Ctrl</kbd>", inline: true) HTML.

#as-svg[Laid out *exactly*.]

#as-svg(alt: "A square", inline: true)[#rect(width: 1em, height: 1em)] in text.
