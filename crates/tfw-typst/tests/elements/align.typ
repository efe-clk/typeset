// Alignment (7.5): what differs from the page's outside alignment.
#align(right)[Right aligned]

#align(center + horizon)[
  = Centered heading
  Centered paragraph.
]

#align(bottom)[Vertical alignment only: no style.]

#figure(rect(width: 1em), caption: [Figures are centered by Typst: the theme's job.])

#table(
  columns: 3,
  align: (left, center, right),
  [Left], [Center], [Right],
  table.cell(align: end)[End], [x], table.cell(align: start)[Start],
)

#grid(columns: 2, align: (start, right), [a], [b])

#show heading.where(level: 2): set align(center)
== Centered by a show rule

#set par(justify: true)
A justified paragraph.

#set align(center)
Centered from here on.
