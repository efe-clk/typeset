// Helpers for the pages of a documentation site:
//
//   #import "@typeset/theme:0.1.0": note, tip, warning
//   #warning(title: [Before you start])[Back up your files.]
#import "@typeset/web:0.1.0": class

#let callout(kind, title, body) = class(kind)[
  #if title != none [*#title*]

  #body
]

/// Something worth knowing.
#let note(title: none, body) = callout("note", title, body)

/// A shorter or better way.
#let tip(title: none, body) = callout("tip", title, body)

/// Something that can go wrong.
#let warning(title: none, body) = callout("warning", title, body)
