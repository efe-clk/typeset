#import "@typeset/web:0.1.0": script, data

Before.

#script("js/chart.ts")

#data("chart", (
  points: (1, 2.5, -3),
  label: [*Sales* & </script> <!-- x -->],
  when: datetime(year: 2026, month: 12, day: 1),
  nothing: none,
  nested: (ok: true),
))

#data("empty", ())

After.
