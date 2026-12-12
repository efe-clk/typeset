# Public Surface: What You Can Rely On

This page inventories everything Typeset exposes externally: sites, themes, and hooks depend on these contracts. Detailed usage lives in the linked guides; this page is the complete reference.

Every row has a stability status:

- **stable:** part of the frozen 1.0 public surface. No breaking changes in minor (`1.x`) or patch (`1.x.y`) releases; breaking changes occur only in a new major release (`2.0`) with a migration guide and at least one major release of deprecation warnings ([Compatibility policy](../compatibility.md)).
- **internal:** Typeset's implementation detail; may change without notice. Do not rely on it in templates, CSS, or hooks.

Snapshot tests verify that `site.toml`, `theme.toml`, `_collection.toml`, and `_from_data.toml` keys, frontmatter fields, `@typeset/web` exports, stable surface rows, and all subcommand `--help` outputs stay intact (`crates/typeset-site/tests/surface.rs`, `crates/typeset-cli/tests/surface.rs`).

## Commands

Details: [Commands](../commands.md).

| Command | Purpose | Status |
|---|---|---|
| `typeset create <dir> [--lang] [--theme]` | Create a new site | stable |
| `typeset dev` | Local dev server with live reload | stable |
| `typeset build` | Build site into `dist/` | stable |
| `typeset check` | Build and validate without writing output | stable |
| `typeset preview` | Serve `dist/` with production-like rules | stable |
| `typeset new page <path>`, `typeset new collection <path>` | Create a page or collection | stable |
| `typeset theme add <source>`, `theme list`, `theme remove <name>` | Install, list, and remove themes | stable |
| `typeset theme upgrade <name>`, `theme eject <name> <file>` | Upgrade a theme, copy/extend a theme file | stable |
| `typeset theme new <name>`, `theme check [theme]`, `theme info [theme] [--format md\|json]` | Theme authoring tools: scaffold, validate, options table | stable |
| `typeset add`, `remove`, `install`, `vendor` | Manage npm and Typst packages | stable |
| `typeset info [--format json]` | Versions, target, caches | stable |
| `typeset doctor`, `typeset clean` | Diagnostics and cache cleanup | stable |
| `typeset util render`, `typeset util highlight-css` | Utilities | stable |
| Fields of `--format json` output | Machine-readable output | stable |
| Human-readable message phrasing | Error and warning wording | internal |

## Exit Codes

| Code | Meaning | Status |
|---|---|---|
| `0` | Success | stable |
| `1` | Build error (or warning with `--strict`) | stable |
| `2` | Configuration or CLI usage error | stable |

## Environment Variables

| Name | Purpose | Status |
|---|---|---|
| `TYPESET_ENV` | Active build profile | stable |
| `TYPESET_<KEY>` | Override a `site.toml` key (`TYPESET_BUILD__MINIFY`) | stable |
| `SOURCE_DATE_EPOCH` | Fixed build timestamp | stable |
| `NO_COLOR` | Disable ANSI colors | stable |

## Directory Layout

| Path | Contents | Status |
|---|---|---|
| `site.toml` | Site configuration | stable |
| `content/` | Typst pages (`.typ`) and colocated images | stable |
| `content/**/_collection.toml` | Collection settings and schemas | stable |
| `content/**/_from_data.toml`, `_item.typ` | Data-driven generated pages | stable |
| `templates/` | Site templates (override theme templates) | stable |
| `assets/` | CSS, TypeScript, fonts; processed and fingerprinted | stable |
| `static/` | Copied verbatim | stable |
| `data/` | Data files (`.toml`, `.json`, `.yaml`, `.yml`, `.csv`) | stable |
| `data/**/<name>.schema.toml` | Validation schema for a matching data file | stable |
| `i18n/` | Localized interface strings | stable |
| `themes/<name>/` | Themes (`theme.toml`, `templates/`, `assets/`, `i18n/`, `static/`, `data/`, `typst/lib.typ`) | stable |
| `typeset.lock` | Installed theme sources, versions, and hashes (managed by `typeset theme`) | stable |
| `fonts/` | Custom fonts available to Typst | stable |
| `vendor/packages/` | Vendored Typst packages for offline builds | stable |
| `package.json`, `package-lock.json`, `node_modules/` | npm dependencies for scripts | stable |
| `tsconfig.json` | TypeScript configuration | stable |
| `dist/` | Built site output | stable |
| `.typeset/` | Caches and scratch files | internal |

## Hooks

Details: [Configuration: `[hooks]`](../configuration.md#hooks). Hooks see only these environment variables and directories.

| Name | Contents | Status |
|---|---|---|
| `TYPESET_ROOT` | Absolute path to site root (hook working directory) | stable |
| `TYPESET_OUT` | Empty directory whose files are merged into site output | stable |
| `TYPESET_DIST` | `post_build` only: read-only snapshot of built site | stable |
| `TYPESET_BASE_URL` | Configured `base_url` | stable |
| `TYPESET_ENV` | Active profile name | stable |
| `TYPESET_DEV` | `1` in `typeset dev`, `0` otherwise | stable |
| `TYPESET_CHANGED` | Changed file paths in `typeset dev` (newline-separated); empty on full builds | stable |
| `--no-hooks` | Skip all hooks for a command | stable |
| `typeset/hooks` module: `write`, `distFiles`, `readDist`, `changed`, `root`, `outDir`, `distDir`, `baseUrl`, `env`, `dev` | Helper module for TypeScript hooks ([details](../configuration.md#typescript-and-javascript-hooks)) | stable |
| `.typeset/cache/hooks/` | Compiled hooks and `typeset-hooks.d.ts` | internal (only the path to `typeset-hooks.d.ts` is stable) |

## `site.toml`

Details: [Configuration](../configuration.md). Every key can also be set via `[env.<name>]` or environment variables.

| Key | Type | Purpose | Status |
|---|---|---|---|
| `schema_version` | int | Config schema version (`1`) | stable |
| `title` | string | Site title | stable |
| `author` | string | Default author | stable |
| `base_url` | URL | Public base URL | stable |
| `default_lang` | string | Default language | stable |
| `languages` | string[] | All site languages | stable |
| `theme` | string or table | Theme under `themes/`; table form holds `name` and `options` | stable |
| `theme.name` | string | Theme name (table form) | stable |
| `theme.options` | table | Theme options validated against `theme.toml` | stable |
| `menu` | table | Named menus | stable |
| `menu.<name>[].title` | string | Link label | stable |
| `menu.<name>[].url` | string | Link URL | stable |
| `menu.<name>[].weight` | int | Sort order (smaller first) | stable |
| `menu.<name>[].children` | array | Nested submenu items | stable |
| `lang` | table | Per-language overrides | stable |
| `lang.<lang>.title` | string | Site title for that language | stable |
| `lang.<lang>.menu` | table | Menus for that language | stable |
| `taxonomies` | table | Taxonomies | stable |
| `taxonomies.<name>.feed` | bool | Term feeds | stable |
| `taxonomies.<name>.paginate` | int | Items per term page | stable |
| `taxonomies.<name>.title` | string or lang → string | Display name | stable |
| `build` | table | Build switches | stable |
| `build.minify` | bool | Minify HTML and CSS | stable |
| `build.pdf` | bool | Generate page PDFs | stable |
| `build.search` | bool | Generate search index | stable |
| `build.og_images` | bool | Generate Open Graph images | stable |
| `build.drafts` | bool | Include drafts | stable |
| `build.future` | bool | Include future-dated pages | stable |
| `build.sitemap` | bool | Generate `sitemap.xml` | stable |
| `build.robots` | bool | Generate `robots.txt` | stable |
| `build.not_found` | bool | Generate fallback 404 pages | stable |
| `build.math` | `"mathml"`/`"svg"` | Math output format | stable |
| `build.related` | table | Related pages: `by`, `limit` | stable |
| `build.reading_speed` | int or lang → int | Words per minute for reading time | stable |
| `images` | table | Responsive image variants | stable |
| `images.widths` | int[] | Target widths | stable |
| `images.avif` | bool | Generate AVIF variants | stable |
| `images.quality` | 1–100 | AVIF quality | stable |
| `feeds` | table | Syndication feeds | stable |
| `feeds.formats` | array | `atom`, `rss`, `json` | stable |
| `feeds.limit` | int | Maximum items per feed | stable |
| `seo` | table | Share preview defaults | stable |
| `seo.image` | string | Default preview image | stable |
| `seo.twitter` | string | X (Twitter) handle | stable |
| `scripts` | table | TypeScript script settings | stable |
| `scripts.minify` | bool | Minify scripts | stable |
| `scripts.env` | table | `import.meta.env` constants | stable |
| `scripts.typecheck` | `"auto"`/`"always"`/`"off"` | Typecheck mode | stable |
| `scripts.budget_kb` | int | Per-page gzip script budget warning (KB) | stable |
| `scripts.integrity` | bool | Emit SRI attributes | stable |
| `hooks` | table | Build hooks | stable |
| `hooks.pre_build` | command[] | Hooks before compilation | stable |
| `hooks.post_build` | command[] | Hooks after compilation | stable |
| `hooks.timeout` | int (seconds) | Per-hook timeout | stable |
| `hooks.runtime` | `"auto"`/`"node"`/`"bun"`/`"deno"` | JS/TS hook runtime | stable |
| `extra` | table | Custom key-value data | stable |
| `env` | table | Profiles: `[env.<name>]` | stable |

## `theme.toml`

Details: [Themes](../themes.md#themetoml).

| Key | Type | Purpose | Status |
|---|---|---|---|
| `schema_version` | int | Schema version (`1`) | stable |
| `name` | string | Theme name matching directory name | stable |
| `version` | SemVer | Theme version (`1.2.0`) | stable |
| `typeset` | SemVer req | Supported Typeset version range | stable |
| `description`, `license`, `authors`, `homepage` | string | Metadata | stable |
| `extends` | string | Parent theme name | stable |
| `languages` | string[] | Supported `i18n/` languages | stable |
| `npm` | table | Required npm packages and ranges | stable |
| `options` | table | Option definitions: `[options.<name>]` | stable |

Option definition keys (`[options.<name>]`; details: [Theme options](../themes.md#theme-options)):

| Key | Purpose | Status |
|---|---|---|
| `type` | `string`, `int`, `float`, `bool`, `color`, `url`, `date`, `datetime`, `enum`, `image`, `list`, `object` | stable |
| `default`, `required` | Default value; whether required | stable |
| `min`, `max`, `pattern` | Bounds and regex | stable |
| `values`, `items`, `fields` | `enum` choices, `list` element schema, `object` fields | stable |
| `label`, `description` | Human-readable label and description | stable |
| `deprecated`, `renamed_from` | Deprecation warning and previous option name | stable |
| `css` | Generated CSS custom property name | stable |

## `typeset.lock`

Written by `typeset theme` commands; safe to read, do not edit by hand. Details: [Themes](../themes.md#typesetlock).

| Key | Contents | Status |
|---|---|---|
| `version` | Format version (`1`) | stable |
| `[[theme]]` | One entry per installed theme, sorted by name | stable |
| `name`, `version` | Theme name and installed version | stable |
| `source` | Source locator; `typeset:<name>` for built-in themes | stable |
| `ref`, `commit` | Requested git ref and resolved commit hash | stable |
| `hash` | File digest (`blake3:…`); hash algorithm details are internal | stable |

## `_collection.toml`

Details: [Writing Content](../content.md#collections-blogs-news-notes).

| Key | Type | Purpose | Status |
|---|---|---|---|
| `title` | string | Generated listing page title | stable |
| `sort_by` | `"date"`/`"weight"`/`"title"` | Sort field | stable |
| `order` | `"asc"`/`"desc"` | Sort direction | stable |
| `paginate` | int | Pages per listing page | stable |
| `template` | string | Listing page template | stable |
| `feed` | bool | Generate collection feeds | stable |
| `schema` | table | Frontmatter validation schema (below) | stable |

## `_from_data.toml`

Details: [Writing Content](../content.md#pages-from-data-_from_datatoml).

| Key | Type | Purpose | Status |
|---|---|---|---|
| `data` | string | Data file name (`{lang}` selects per-language files) | stable |
| `items` | string | Path to list inside the data file | stable |
| `slug` | string | Field or `{field}` template for URL slug | stable |
| `lang` | string | Field providing page language | stable |
| `template` | string | Typst item template (defaults to `_item.typ`) | stable |
| `draft` | string | Field marking a record as draft | stable |
| `filter` | table | Required record field values | stable |
| `fields` | table | Mapping from frontmatter fields to record fields or `{field}` templates | stable |

## Schemas

Used by `[schema]` in `_collection.toml`, `data/<name>.schema.toml`, and `[options]` in `theme.toml`. Details: [Writing Content](../content.md#schemas-validating-fields), [Themes](../themes.md#theme-options).

| Item | Status |
|---|---|
| Types: `string`, `int`, `float`, `bool`, `date`, `datetime`, `enum`, `color`, `url`, `image`, `markup`, `list`, `object` | stable |
| Content-schema-only types: `page`, `ref` | stable |
| Field keys: `type`, `required`, `default`, `min`, `max`, `pattern`, `values`, `items`, `fields`, `to`, `key`, `label`, `description`, `deprecated`, `renamed_from` | stable |
| Content-schema-only `strict`; theme-option-only `css` | stable |
| Exact wording of validation error messages | internal |

## Frontmatter

Details: [Writing Content](../content.md#frontmatter-fields). Extra fields are allowed and accessible via `page.frontmatter`.

| Field | Type | Purpose | Status |
|---|---|---|---|
| `title` | string | Page title | stable |
| `summary` | string | Short description | stable |
| `date` | `datetime` | Publication date | stable |
| `updated` | `datetime` | Update date | stable |
| `draft` | bool | Draft flag | stable |
| `noindex` | bool | Exclude from search engines, sitemap, and site search | stable |
| `weight` | int | Sort weight | stable |
| `series_order` | int | Order within series | stable |
| `menu` | string, dict, or list | Menu registrations (`name`, `weight`, `title`, `parent`) | stable |
| `tags` | string(s) | Tags | stable |
| `categories` | string(s) | Categories | stable |
| `aliases` | string(s) | Old URLs redirecting here | stable |
| `author` | string(s) | Author(s) | stable |
| `template` | string | Custom template | stable |
| `slug` | string | Custom URL slug | stable |
| `lang` | string | Page language | stable |
| `translation_key` | string | Translation linking key | stable |
| `image` | string | Share card image | stable |
| `canonical` | string | Canonical URL | stable |
| `pdf` | bool | Generate page PDF | stable |
| `scripts` | string(s) | Page-only TypeScript scripts | stable |
| `islands_load` | string | Default `load` strategy for `island()` calls on this page | stable |
| Configured taxonomy names (`series`, …) | string(s) | Taxonomy terms | stable |

## `@typeset/web`

`#import "@typeset/web:0.1.0": …`. Details: [Writing Content](../content.md#typesetweb-accessing-site-data-from-pages).

| Export | Kind | Purpose | Status |
|---|---|---|---|
| `site` | dict | Site metadata from `site.toml`; `site.theme` holds name, version, and options | stable |
| `page` | function | Current page metadata: `page()` | stable |
| `pages` | function | Query pages: `pages(collection, lang, taxonomy, term, where, sort, limit, offset)` | stable |
| `group-by` | function | Group pages by year, month, taxonomy, field, or closure: `name`, `date`, `url`, `pages` | stable |
| `menu` | function | Menu items: `menu("main")`, `lang`; each item has `title`, `url`, `children`, `current`, `active` | stable |
| `collection` | function | Sorted pages of a collection | stable |
| `terms` | function | Terms of a taxonomy | stable |
| `page-link` | function | Cross-page link by source path | stable |
| `class` | function | Classed wrapper (`<div>` or `<span>`) | stable |
| `raw-html` | function | Unsanitized raw HTML | stable |
| `as-svg` | function | Render content as SVG | stable |
| `script` | function | Attach TypeScript script to page | stable |
| `data` | function | Pass JSON payload to page scripts | stable |
| `data-file` | function | Read a data file from `data/` | stable |
| `item` | function | Current record inside `_item.typ` | stable |
| `island` | function | Interactive island (`props`, `load`, `margin`, `timeout`, `inline`, `id`, `class`, `tag`) | stable |
| `pdf-template` | function | Built-in PDF layout (for `pdf.typ`) | stable |
| Names starting with `_` | | Internal helpers | internal |

### Theme Typst Helpers

| Package | Provides | Status |
|---|---|---|
| `@typeset/theme:0.1.0` | Active theme's `typst/lib.typ` (or nearest ancestor theme providing one) | stable |
| `@typeset/theme-<theme>:0.1.0` | Specific theme's `typst/lib.typ` within the active theme chain | stable |

## Templates

Details: [Templates and Themes](../templates.md), extension rules: [Extending Templates](../templates.md#extending-templates).

### Variables

| Name | Contents | Status |
|---|---|---|
| `site` | Site metadata localized for the page's language | stable |
| `theme` | Theme `name`, `version`, `options`, and generated `css` URL | stable |
| `page` | Page metadata, HTML, TOC, SEO, and relationships (`related`, `series`, `previous`, `next`, `backlinks`) | stable |
| `pages` | All pages; callable for queries: `pages(collection, lang, taxonomy, term, where, sort, limit, offset)` | stable |
| `lang` | Current language | stable |
| `home` | Current language's home URL | stable |
| `collections` | Collections in the current language | stable |
| `sections` | Collection tree in the current language: `name`, `title`, `url`, `pages`, `sections` | stable |
| `taxonomies` | Taxonomies and terms | stable |
| `feeds` | Feeds relevant to this page | stable |
| `collection` | Collection object on listing pages | stable |
| `paginator` | Pagination info on paginated listings | stable |
| `taxonomy`, `term` | Taxonomy and term objects on taxonomy pages | stable |
| `data` | Data files from `data/` by name (`data.team`, `data.org.units`) | stable |
| `search` | Search asset prefix; empty when search is disabled | stable |
| Variables starting with `__` | Internal plumbing for built-in partials; referencing them emits a warning | internal |

### Functions and Filters

| Name | Purpose | Status |
|---|---|---|
| `url(path, absolute=false)` | Site-relative or absolute URL | stable |
| `asset(path)` | Fingerprinted URL for an asset in `assets/` | stable |
| `script(path)` | Script and modulepreload tags | stable |
| `island(path, props={}, load="load", margin, timeout, id, class, tag, body)` | Interactive island (mirrors `@typeset/web` `island`) | stable |
| `t(key)` | Localized interface string | stable |
| `date(format)` filter | Date formatter | stable |
| `group_by(key)` filter | Group pages (mirrors `@typeset/web` `group-by`) | stable |
| minijinja built-in filters and functions | `length`, `items`, `default`, … | stable (per minijinja) |

### Built-in Templates and Partials

| Name | Purpose | Status |
|---|---|---|
| `base.html`, `page.html`, `collection.html`, `taxonomy.html`, `term.html`, `404.html` | Built-in templates overridable by site or theme | stable (names & blocks); markup internal |
| `typeset/head.html` | SEO metadata for `<head>` | stable (name); markup internal |
| `typeset/search.html` | Search widget | stable (name); markup internal |
| `@theme/<name>` | Active theme chain's template | stable |
| `@theme:<theme>/<name>` | Named ancestor theme's own template | stable |
| `@typeset/<name>` | Built-in template or partial (`@typeset/typeset/head.html`) | stable |
| Blocks of `base.html`: `head`, `main` | Extension points | stable |
| Template names starting with `@` | Reserved by `typeset` | stable |

### Built-in Interface String Keys

| Key | Status |
|---|---|
| `not_found.title`, `not_found.text`, `not_found.home` | stable |
| `pdf.link` | stable |
| `months.long`, `months.short` | stable |

## Output

| Item | Status |
|---|---|
| Page URLs (`/posts/first/`), feed, sitemap, and PDF output paths | stable |
| [HTML class names](../templates.md#html-class-names) (`math`, `frame`, `footnotes`, `hl-*`, …) | stable |
| `_redirects.caddy` format | stable |
| Content-hashed filenames under `/assets/` | internal (always use `asset()`) |
| `/assets/typeset/` (math font), `data-typeset-script`, `typeset-data-<name>` | internal |
| `"typeset"` JS module: `data`, `theme`, `hydrate`, `channel`; types `Island`, `IslandContext`, `Channel`, `PageData`, `Collections`, `CollectionPage` | stable |
| `"typeset/data/<name>"` JS modules: default export typed from schema or data | stable |
| `"typeset/islands/preact"`, `react`, `solid`, `vue`, `svelte`: `mount(component, mapProps?)`; `"typeset/islands/element"`: `mount(tag, mapProps?)`, `define(tag, init)` | stable |
| `.vue` and `.svelte` files under `assets/` (not starting with `_`): island modules | stable |
| Island attributes `data-island`, `data-island-ready`, `data-island-error` (for CSS selectors) | stable (names); value of `data-island` is internal |
| `data-load`, `data-margin`, `data-timeout`, `data-props`, `typeset-props-…` | internal |
