# Typeset User Guide

`typeset` turns pages written in Typst (`.typ`) into a fast, accessible, search-ready static website. This guide is written for site authors and theme authors; basic familiarity with Typst is enough.

1. [Getting Started](getting-started.md): installation, creating your first site, working with `typeset dev`, and building for production.
2. [Writing Content](content.md): pages and URLs, frontmatter, collections, schemas, pages from data files, queries, related pages, series, menus, taxonomies, drafts, images, math, code, packages, `@typeset/web`, and multilingual sites.
3. [Configuration](configuration.md): every setting in `site.toml`, profiles, environment variables, and `_collection.toml`.
4. [Templates and Styling](templates.md): page layouts, template inheritance, CSS, assets, Open Graph images, PDFs, and template variables.
   [Themes](themes.md): installing, configuring, upgrading, authoring, and publishing themes (`theme.toml`, `typeset.lock`).
5. [TypeScript Scripts](scripts.md): site and page scripts, passing data from Typst, data files in TypeScript, npm packages, and type checking.
6. [Interactive Islands](islands.md): mounting interactive components (`island()` for TypeScript, Preact, React, Solid, Vue, Svelte, and Web Components) and loading strategies.
7. [Deployment](deploy.md): `dist/`, Docker and Caddy, Coolify, offline builds (`typeset vendor`), and reproducible builds.
8. [Commands](commands.md): every CLI command, flag, exit code, and environment variable.
9. [Extending Typeset](extending.md): build hooks (shell or TypeScript), template extension rules, and choosing the right tool.
10. [Public Surface](reference/surface.md): the frozen 1.0 contract (`stable` vs `internal`).
11. [Compatibility Policy](compatibility.md): SemVer 1.0+ guarantees, Typst upgrades, and supported platforms.

For a live site exercising every feature, see [`examples/showcase/`](../../examples/showcase/) and the bilingual documentation site built with Typeset's `docs` theme in [`examples/docs/`](../../examples/docs/).

For Turkish documentation, see [`docs/README.md`](../README.md). For architecture and design decisions, see [`docs/ARCHITECTURE.md`](../ARCHITECTURE.md).
