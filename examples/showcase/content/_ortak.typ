// Code shared by the guide's pages. Its name starts with `_`, so it is not
// a page: pages import it with `#import "../_ortak.typ": ...`.

/// A shell command with what it does, as a definition-list entry.
#let komut(cmd, body) = terms.item(raw(cmd), body)

/// "Bu sayfa şunları gösteriyor" box at the top of a guide chapter.
#let gosterir(..items) = block[
  *Bu sayfada kullanılanlar:* #items.pos().join(", ").
]
