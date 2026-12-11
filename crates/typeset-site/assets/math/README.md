# Math font

`math.woff2` is New Computer Modern Math 4.0 (`NewCMMath-Regular.otf`, the
math font Typst uses by default, from `typst-assets` 0.15.1), converted to
WOFF2 without other changes:

```sh
python3 -c "from fontTools.ttLib import TTFont; \
f = TTFont('NewCMMath-Regular.otf'); f.flavor = 'woff2'; f.save('math.woff2')"
```

(fontTools 4.67.0 with `brotli`.) Its license is in `LICENSE.txt`.

typeset publishes it, with a small stylesheet, only when a page of the site has
MathML, and those pages alone load it (see `src/math.rs`).
