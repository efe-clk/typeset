#table(
  columns: 3,
  table.header[Name][Age][City],
  [Ada], [36], [London],
  table.cell(colspan: 2)[Spanning two], [x],
  table.cell(rowspan: 2)[Tall], [a], [b],
  [c], [d],
  table.footer[Sum][72][--],
)

#table(columns: 2, [plain], [*no header*])
