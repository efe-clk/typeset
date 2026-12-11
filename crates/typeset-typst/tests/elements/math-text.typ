// Text elements inside equations stay MathML (7.6): their look becomes CSS
// on the tokens, boxes and other content are embedded in `<mtext>`.
= Target <target>

Styles: $a + #strong[b] + #strong[$x$] + #emph[c] + #text(fill: red)[d] + #text(red)[$y$]$.

Decorations: $#underline[a] + #strike[b] + #overline[c] + #highlight[d] + #smallcaps[e]$.

Links: $#link("https://example.org")[two words] + #link(<target>)[$y$]$.

A box: $#box(fill: yellow, inset: 2pt)[text] + 1$.

A shape: $x + #rect(width: 6pt, height: 6pt)$.

A skewed fraction: $frac(1, 2, style: "skewed")$.

#text(fill: blue)[Blue text with $x + 1$ in it.]

A link around an equation: #link("https://example.org")[$z + 1$].

Cancel is still drawn: $cancel(x) + #strong[b]$.
