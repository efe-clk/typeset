// Elements of the standard library that no other element test uses by name
// (see src/convert/coverage.rs). Some outputs here are known gaps, fixed in
// later steps of phase 7; this snapshot shows each change.
#set document(title: [Coverage], author: "typeset")
#set par.line(numbering: "1")
#show footnote.entry: set text(size: 0.9em)
#show outline.entry: set text(weight: "bold")
#show raw.line: set text(fill: blue)

#title()

= Text <text>

#par[An explicit paragraph.]
#parbreak()
Line one#linebreak()line two, #smartquote()quoted#smartquote().

Before #hide[hidden] after.

Before #pdf.attach("note.txt", bytes("note")) after.

#pdf.artifact[Decorative text]

#v(1em) #h(1em)

#divider()

= Lists

#list(list.item[one], list.item[two])
#enum(enum.item(5)[five], enum.item[six])
#terms(terms.item[Term][Description])

= Layout

#grid(
  columns: 2,
  grid.header[H1][H2],
  grid.hline(),
  grid.vline(x: 1),
  [a], [b],
  grid.footer[F1][F2],
)

#table(columns: 2, table.hline(), table.vline(x: 1), [a], [b])

#columns(2)[Left #colbreak() right]

#place(top + right)[Placed]
#place.flush()

#stack(dir: ltr, [A], [B])

#repeat[.]

#move(dx: 2pt)[Moved] #scale(50%)[Scaled] #skew(ax: 10deg)[Skewed]

= Drawings

#ellipse(width: 10pt, height: 5pt)
#polygon((0pt, 0pt), (10pt, 0pt), (5pt, 8pt))
#curve(
  curve.move((0pt, 0pt)),
  curve.line((10pt, 10pt)),
  curve.quad((15pt, 0pt), (20pt, 10pt)),
  curve.cubic(none, (25pt, 0pt), (30pt, 10pt)),
  curve.close(),
)

= Math
#set math.equation(numbering: "(1)")

$ accent(x, arrow) + frac(1, 2) + limits(sum)_1 + op("lim") + x' + scripts(sum)_1 $ <eq>
$ { x mid(|) x > 0 } + stretch(->)^"f" $
$ overbrace(x, 1) + overbracket(x, 2) + overparen(x, 3) + overshell(x, 4) $
$ underbrace(x, 1) + underbracket(x, 2) + underparen(x, 3) + undershell(x, 4) $

= References

See #link(<text>)[text], #ref(<eq>) and #outline(title: none, depth: 1).

```py
print("x")
```

Text with a footnote.#footnote[The note.]
