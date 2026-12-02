#grid(columns: 2, gutter: 4pt)[First *cell*][Second cell][Third][Fourth]

#grid(
  columns: (1fr, 2fr, 1fr),
  grid.cell(colspan: 2)[Wide],
  [Narrow],
  grid.cell(rowspan: 2)[Tall], [b], [c],
  [d], [e],
)

#grid[Only one column]

#columns(2)[
  Text in two columns.

  A second paragraph.
]
