// Helpers for the Typeset guide. A vendored package: it lives in the site's
// `vendor/packages/` folder, so the site builds without network access.
#import "@typeset/web:0.1.0": class

/// A box with a bold title: `kind` is the CSS class (`note`, `warning`).
#let callout(kind: "note", title: none, body) = class(kind)[
  #if title != none [*#title:* ]#body
]

/// A small label inside a line of text.
#let badge(body) = class("badge", inline: true, body)

/// A key on the keyboard: `#key[Ctrl]`.
#let key(body) = class("key", inline: true, body)
