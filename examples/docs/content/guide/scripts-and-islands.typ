#metadata((
  title: "Scripts & Islands",
  summary: "Zero-config TypeScript bundling, typed page data, npm packages, and interactive islands.",
  weight: 40,
  translation_key: "scripts-and-islands",
))<frontmatter>

#import "@typeset/theme:0.1.0": note

= Bundled TypeScript

Put browser code in `assets/` as `.ts` or `.tsx` files and attach it in templates (`{{ script('js/main.ts') }}`) or per-page in Typst:

```typst
#import "@typeset/web:0.1.0": data, script

#data("chart", (labels: ("Q1", "Q2", "Q3"), values: (12, 19, 27)))
#script("js/chart.ts")
```

Typeset bundles imports, splits shared chunks, typechecks with `tsc`, and strips dead code—with no Node.js required for pure TypeScript, Preact, React, or Web Components.

Install npm dependencies directly from the CLI:

```sh
typeset add preact
```

= Interactive Islands

Mount an interactive widget anywhere in a Typst page with `island()`:

```typst
#import "@typeset/web:0.1.0": island

#island("islands/quiz.tsx", props: (level: 2), load: "visible")[
  Interactive quiz loads when scrolled into view.
]
```

Supported `load` triggers:

- `"load"`: immediately when the page loads.
- `"idle"`: once the browser is idle (capped by `timeout`).
- `"visible"`: when scrolled within `margin` of the viewport.
- `"interaction"`: on hover, focus, or click (first click is replayed).
- `"media(...)"`: when a CSS media query matches.
- `"manual"`: triggered explicitly via `hydrate(el)`.

#note[
  `typeset check` and `typeset build` verify `props` passed from Typst against your island's TypeScript types, reporting mismatches directly on the `island()` call line.
]
