// Built into tfw. Marks work through reserved labels that the HTML converter
// recognizes; in paged output (PDF) they have no effect beyond their content.

// Wraps `body` in an element with the given CSS classes: `<div>`, or
// `<span>` with `inline: true`. Several classes are separated by spaces.
#let class(name, body, inline: false) = {
  assert(
    type(name) == str and name.trim() != "",
    message: "class: the class name must be a non-empty string",
  )
  let wrapped = if inline { box(body) } else { block(body) }
  [#wrapped#label("tfw-class:" + name.trim())]
}

// Puts `code` into the page as HTML, unchecked and unescaped. Between
// blocks by default; with `inline: true`, inside a line of text.
#let raw-html(code, inline: false) = {
  assert(type(code) == str, message: "raw-html: the HTML must be a string")
  let wrapped = if inline { box(metadata(code)) } else { block(metadata(code)) }
  [#wrapped<tfw-raw-html>]
}

// Shows `body` as an SVG image, laid out exactly like in the PDF. Between
// blocks by default; with `inline: true`, inside a line of text. `alt` is
// the text alternative for screen readers; without it, the body's text is
// used.
#let as-svg(body, inline: false, alt: none) = {
  assert(alt == none or type(alt) == str, message: "as-svg: alt must be a string")
  let wrapped = if inline { box(body) } else { block(body) }
  [#wrapped#label(if alt == none { "tfw-svg" } else { "tfw-svg:" + alt })]
}
