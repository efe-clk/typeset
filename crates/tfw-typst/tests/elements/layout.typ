// The look of layout containers (7.5): background, border, padding, size.
#block(fill: luma(235), inset: 8pt, radius: 4pt)[A shaded block.]

#block(stroke: 1pt, inset: (x: 1em, y: 4pt), width: 50%)[A black border follows the text colour.]

#block(stroke: (left: 3pt + rgb("#36c")), inset: (left: 1em))[A coloured left border.]

#block(stroke: (paint: red, thickness: 0.5pt, dash: "dashed"), width: 50% + 1em, height: 2cm)[Dashed.]

A #box(fill: yellow, inset: 2pt)[highlighted box] and a #box(width: 3em)[sized] one.

#stack(dir: ltr, spacing: 1em, [One], [Two], [Three])

#stack([Top], v(1em), [Bottom])

#place(right, float: true, scope: "parent")[A placed note stays in the flow.]

#pad(left: 2em)[Padded on the left.]
