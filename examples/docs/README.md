# Typeset Documentation Site (`examples/docs/`)

A bilingual (English + Turkish) documentation site for Typeset built with Typeset itself using the built-in `docs` theme (dogfood).

## Local Preview

```sh
cd examples/docs
typeset dev --open
```

## Production Build

```sh
cd examples/docs
typeset build --offline --strict
```

The built site is written to `examples/docs/dist/`.

## Docker Deployment

```sh
docker build --build-arg SITE=examples/docs -t typeset-docs .
docker run -p 8080:80 typeset-docs
```

## What It Demonstrates

- Built-in `docs` theme installed cleanly via `typeset theme add docs` with a verified `typeset.lock`.
- Sidebar navigation ordered via `[theme.options] sections` and page `weight`.
- Top dropdown submenus (`children`), repository link, and per-page "Edit this page" links (`edit_url`).
- Bilingual English (`/` default) and Turkish (`/tr/`) documentation linked with `translation_key` and `hreflang`.
- Theme Typst helpers (`@typeset/theme:0.1.0`: `note`, `tip`, `warning`), shared structured data (`data/commands.toml`), native MathML, syntax highlighting, and Pagefind client-side search.
