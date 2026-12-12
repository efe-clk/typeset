#metadata((
  title: "Typeset Documentation",
  summary: "Static websites built from Typst: fast, accessible, and ready for production.",
  translation_key: "home",
  toc: false,
))<frontmatter>

#import "@typeset/web:0.1.0": page-link
#import "@typeset/theme:0.1.0": tip

Typeset turns Typst (`.typ`) documents into fast, semantic, accessible static websites with a single binary—no JavaScript bundler setup required.

```sh
typeset create mysite --theme docs
cd mysite
typeset dev --open
typeset build
```

#tip(title: [Built with Typeset])[
  This documentation site itself is compiled by Typeset using the built-in `docs` theme, bilingual English/Turkish content, client-side Pagefind search, and shared `data/` files.
]

= Where to Start

- #page-link("guide/getting-started.typ")[Getting Started]: install Typeset, scaffold your first site, and preview live edits.
- #page-link("guide/content.typ")[Content & Data]: frontmatter, collections, schemas, data files, queries, menus, and math.
- #page-link("guide/templates-and-themes.typ")[Templates & Themes]: MiniJinja templates, built-in `default` and `docs` themes, and theme inheritance.
- #page-link("guide/scripts-and-islands.typ")[Scripts & Islands]: bundled TypeScript, typed page data, and interactive islands.
- #page-link("guide/deployment.typ")[Deployment]: Docker + Caddy, Coolify, and offline builds.

= Reference

- #page-link("reference/configuration.typ")[Configuration (`site.toml`)]: every config section, profiles, environment variables, and build hooks.
- #page-link("reference/commands.typ")[Commands]: complete CLI reference and exit codes.
- #page-link("reference/compatibility.typ")[Compatibility Policy]: the frozen 1.0 public surface and SemVer guarantees.
