#metadata((
  title: "Elements",
  date: datetime(year: 2026, month: 1, day: 15),
  updated: datetime(year: 2026, month: 2, day: 1),
  summary: "Every kind of element a page can have.",
  author: ("Ada Example", "Can Example"),
  tags: ("sample", "elements"),
  toc: true,
))<frontmatter>

#set heading(numbering: "1.")
#set math.equation(numbering: "(1)")

#outline()

= Text

_Emphasis_, *strong*, #underline[underlined], #overline[overlined], #strike[struck], #highlight[highlighted], #smallcaps[small capitals], H#sub[2]O, x#super[2], `raw text` and #text(fill: rgb("#b5179e"))[coloured]. \
A new line, a #link("https://typst.app")[link], a footnote#footnote[The footnote's text.] and "quotes".

A quotation in a line: #quote[Less is more.]

#quote(block: true, attribution: [Ludwig Mies van der Rohe])[Less is more.]

#line(length: 100%)

== Lists

- One
- Two
  - Nested
- Three

+ First
+ Second

/ Typst: A typesetting system.
/ HTML: The language of web pages.

=== A third level

Text below a third level heading.

= Code

```rust
fn main() {
    println!("Hello, {}!", "world"); // A comment that is long enough to make a narrow screen scroll sideways.
}
```

= Mathematics

In a line, $a^2 + b^2 = c^2$, and on its own:

$ integral_0^infinity e^(-x^2) dif x = sqrt(pi) / 2 $ <gauss>

@gauss is a numbered equation. One that becomes a drawing:

$ cancel(x) + 1 $

= Tables and figures

#figure(
  table(
    columns: 3,
    table.header[Name][Value][Note],
    [One], [1], [first],
    table.cell(colspan: 2)[Two columns], [second],
    table.footer[Total][2][],
  ),
  caption: [A table.],
) <table>

#figure(
  image("picture.svg", alt: "A circle on a square"),
  caption: [An image.],
)

#figure(
  rect(width: 60pt, height: 30pt, radius: 4pt),
  alt: "A rounded rectangle",
  caption: [A drawing.],
)

@table has a caption.

= Layout

#grid(columns: 2, [Left cell], [Right cell])

#columns(2)[Text in two columns. It goes on for a while, so that there is something to flow into the second column.]

#html.details[
  #html.summary[Details]
  Text that opens and closes.
]
