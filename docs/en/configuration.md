# Configuration: `site.toml`

All site settings live in `site.toml` at the site root, written in [TOML](https://toml.io). Unknown or misspelled keys fail the build immediately rather than being silently ignored.

## Full Example

```toml
schema_version = 1
title = "My Site"
author = "Jane Doe"
base_url = "https://example.com"
default_lang = "en"
languages = ["en", "tr"]
theme = "default"

[menu]
main = [
  { title = "Posts", url = "/posts/" },
  { title = "About", url = "/about/" },
]

[taxonomies]
tags = { feed = true, paginate = 20 }
categories = {}
series = {}

[build]
minify = true
drafts = false
future = false
sitemap = true
robots = true
not_found = true

[images]
widths = [480, 800, 1200, 1600, 2000]
avif = true
quality = 70

[feeds]
formats = ["atom", "rss", "json"]
limit = 20

[seo]
image = "/images/card.png"
twitter = "@handle"

[scripts]
minify = true
typecheck = "auto"
env = { API_URL = "https://api.example.com" }

[extra]
github = "https://github.com/handle"

[env.development]
build = { drafts = true, future = true }
```

## Site Metadata

| Key | Required | Purpose |
|---|---|---|
| `schema_version` | yes | Config schema version; currently `1` |
| `title` | yes | Site name used in titles, feeds, and share cards |
| `base_url` | yes | Full public URL: `https://example.com` or subpath `https://example.com/blog/`. All absolute URLs derive from this |
| `author` | no | Fallback author for pages without `author`. Falls back to `title` where an author is required |
| `default_lang` | no | Default site language (`en`, `tr`, `en-US`). Defaults to `en` |
| `languages` | no | All languages in a multilingual site; must include `default_lang`. See [Writing Content](content.md#multilingual-sites) |
| `theme` | no | Directory name under `themes/`; can also be a table to pass theme options (below) |

## Theme Options: `[theme.options]`

When a theme declares options (`[options]` in `theme.toml`; see [Themes](themes.md#theme-options)), write `theme` as a table:

```toml
[theme]
name = "default"

[theme.options]
accent = "#0F766E"
list = "cards"
```

- Omitted options use the theme's defaults.
- Unknown or mistyped options fail the build with the exact line number and a suggestion for typos.
- To override options in a profile (`[env.<name>]`), write `theme` as a table and put only the overrides in `[env.development.theme.options]`.

## `[menu]`

Navigation menus rendered by templates. Each menu is a list of links under any name (`main`, `footer`).

```toml
[menu]
main = [
  { title = "Posts", url = "/posts/" },
  { title = "Guide", url = "/guide/", children = [
    { title = "Installation", url = "/guide/install/" },
  ] },
  { title = "Source", url = "https://example.org/code", weight = 100 },
]
```

| Key | Default | Description |
|---|---|---|
| `title` | — | Link label |
| `url` | — | Site path starting with `/` or full URL |
| `weight` | `0` | Sort order (smaller first). Equal weights preserve declaration order |
| `children` | none | Nested submenu items using the same keys |

Pages can also add themselves to a menu via `menu: "main"` in frontmatter ([Writing Content](content.md#adding-a-page-to-a-menu)), without touching `site.toml`.

The built-in `default` and `docs` themes render the `main` menu; items with `children` open as accessible dropdowns. Per-language menus go under `[lang.<lang>]` below.

## Language-Specific Settings: `[lang.<lang>]`

Override site title and menus per language in multilingual sites:

```toml
default_lang = "en"
languages = ["en", "tr"]

[menu]
main = [{ title = "Posts", url = "/posts/" }]

[lang.tr]
title = "Sitem"
menu.main = [{ title = "Yazılar", url = "/tr/yazilar/" }]
```

- Pages in that language use its `title` (HTML titles, feeds, share cards) and `menu` entries.
- A menu defined under `[lang.<lang>]` replaces the menu of the same name from `[menu]`; other menus (like `footer`) inherit from `[menu]`.
- `<lang>` must be listed in `languages`.

## `[taxonomies]`

Classifications that group pages. Omitting this section enables `tags` and `categories`; defining it enables only the listed taxonomies.

```toml
[taxonomies]
tags = { feed = true, paginate = 20, title = "Tags" }
series = { title = { en = "Series", tr = "Seriler" } }
```

- Each taxonomy name matches the frontmatter key: `series = {}` → `series: "Fundamentals"`.
- `feed = true`: generates feeds for every term (`/tags/typst/atom.xml`).
- `paginate = N`: paginates term pages at `N` posts per page.
- `title`: display name on `/tags/`, breadcrumbs, and language links. A string applies to all languages; a table (`{ en = "…", tr = "…" }`) sets per-language names. Defaults to the taxonomy key.
- Generated pages: `/<taxonomy>/` (all terms) and `/<taxonomy>/<term>/`.

## `[build]`

| Key | Default | Purpose |
|---|---|---|
| `minify` | `true` | Minify HTML and CSS |
| `drafts` | `false` | Include `draft: true` pages |
| `future` | `false` | Include pages dated in the future |
| `sitemap` | `true` | Generate `sitemap.xml` |
| `robots` | `true` | Generate `robots.txt` (unless `static/robots.txt` exists or `base_url` uses a subpath) |
| `not_found` | `true` | Generate a clean 404 page for any language without `content/404.typ` or `static/404.html` |
| `search` | `true` | Generate a client-side Pagefind search index under `/pagefind/` ([Templates](templates.md#site-search)) |
| `math` | `"mathml"` | Math rendering mode: `"mathml"` (native, selectable, accessible; pages with math load the bundled math font) or `"svg"` (every equation as SVG) ([Writing Content](content.md#math)) |
| `og_images` | `false` | Render Open Graph share images from `og.typ` for pages without an explicit `image` ([Templates](templates.md#share-images-ogtyp)) |
| `pdf` | `false` | Emit a PDF alongside every page (`/posts/first/first.pdf`). Pages can override individually with `pdf: true`/`false` ([Templates](templates.md#pdf-versions-pdftyp)) |
| `related` | `{ limit = 3 }` | [Related pages](content.md#related-pages): `by` selects taxonomies (defaults to all except `series`), `limit` caps results (`0` disables) |
| `reading_speed` | `200` | Words per minute for reading time. Either a single integer or a per-language table (`{ en = 230, tr = 180 }`) |

## `[images]`

Responsive image variants generated for JPEG and PNG images used in pages.

| Key | Default | Purpose |
|---|---|---|
| `widths` | `[480, 800, 1200, 1600, 2000]` | Target widths in pixels (16–8192); widths larger than the source image are skipped |
| `avif` | `true` | Also generate AVIF variants (significantly smaller) |
| `quality` | `70` | AVIF quality (1–100) |

Generated images are cached in `.typeset/cache/images/` so subsequent builds stay fast.

## `[feeds]`

Syndication feeds for collections (`feed = true` in `_collection.toml`) and taxonomies (`feed = true`).

| Key | Default | Purpose |
|---|---|---|
| `formats` | `["atom", "rss", "json"]` | Formats to generate: `atom.xml`, `rss.xml`, `feed.json` |
| `limit` | `20` | Maximum number of recent items per feed |

## `[seo]`

Defaults for link previews (WhatsApp, X, LinkedIn, Slack).

| Key | Purpose |
|---|---|
| `image` | Fallback preview image for pages without `image`: site path (`/images/card.png`, e.g., `static/images/card.png`) or full URL. Recommended size: 1200×630 px. When `[build] og_images` is enabled, used for listing, taxonomy, and 404 pages |
| `twitter` | Site's X (Twitter) handle, e.g., `@handle` |

Titles, descriptions (`summary`), authors, dates, tags, and JSON-LD structured data are emitted automatically.

## `[scripts]`

Settings for TypeScript scripts under `assets/` (see [TypeScript scripts](scripts.md)).

| Key | Default | Purpose |
|---|---|---|
| `minify` | `[build] minify` | Minify bundled JS; defaults to `[build] minify` |
| `env` | `{}` | Build-time constants exposed as `import.meta.env.<KEY>`. Strings, numbers, and booleans only; keys use letters, digits, and `_` |
| `integrity` | `false` | When `true`, `script()` and page scripts include `integrity="sha384-…"` (Subresource Integrity) on entry scripts and preloaded chunks |
| `budget_kb` | none | Warn when any page's gzipped script payload exceeds this KB limit (fails under `--strict`). Ignored in `typeset dev`. See [`--report`](commands.md#script-report) |
| `typecheck` | `"auto"` | When type errors fail the build. `"auto"`: errors in `typeset check` and `typeset build`, warnings in `typeset dev`. `"always"`: errors in `typeset dev` too. `"off"`: skip typechecking (syntax only) |

Typeset automatically provides three built-in env constants: `import.meta.env.TYPESET_ENV` (active profile name), `import.meta.env.DEV` (`true` in `development`), and `import.meta.env.BASE_URL` (subpath such as `/` or `/docs/`). These names are reserved. Values are inlined at build time so dead branches like `if (import.meta.env.DEV) { … }` are stripped in production.

Override per profile:

```toml
[env.development.scripts.env]
API_URL = "http://localhost:8080"
```

TypeScript compiler options live in `tsconfig.json` at the site root so editors read the same settings.

## `[hooks]`

Build hooks: external programs you run before or after a build (a shell script, compiled tool, or JS/TS/Python script). Each hook runs as a separate process—no shell (`sh`) is invoked and nothing is loaded inside Typeset. Hooks communicate only through files and `TYPESET_*` environment variables ([full list](reference/surface.md#hooks)).

```toml
[hooks]
pre_build = ["scripts/fetch-data.sh"]
post_build = ["hooks/stats.ts", "scripts/check-links"]
timeout = 60
runtime = "auto"
```

| Key | Default | Purpose |
|---|---|---|
| `pre_build` | `[]` | Hooks executed in order before pages compile |
| `post_build` | `[]` | Hooks executed after a clean build, before files are written to output. The built site is available at `TYPESET_DIST` |
| `timeout` | `60` | Maximum seconds a single hook may run before being killed and failing the build |
| `runtime` | `"auto"` | Runtime for `.ts`/`.js` hooks: `"auto"` searches Node.js, Bun, then Deno; or pick `"node"`, `"bun"`, or `"deno"` |

Each hook entry is either a program string (`"scripts/build.sh"`) or a program-and-arguments array (`["node", "scripts/stats.mjs"]`). Paths containing `/` resolve relative to the site root; bare names (`node`) search `PATH`. Direct scripts must be executable (`chmod +x`).

- Anything a hook writes to `TYPESET_OUT` is merged into the site output (`TYPESET_OUT/stats.json` → `dist/stats.json`). `.html` files are treated as pages and link-checked (not minified). Overwriting a file produced by Typeset or an earlier hook—or colliding a file with a directory—fails the build. Files are merged deterministically (hook order, then path).
- A non-zero exit code or timeout aborts the build without writing output, displaying the tail of the hook's `stderr`. Subsequent hooks do not run.
- Any background child processes spawned by a hook are terminated when the hook exits. A hook crash fails the build cleanly without crashing Typeset.
- In `typeset dev`, hooks run on each rebuild and receive `TYPESET_CHANGED` listing changed paths. Files written by a hook during execution do not trigger a rebuild loop.
- `--no-hooks` skips all hooks. Use `[env.development.hooks]` to customize hooks during `typeset dev`.
- `typeset doctor` and `typeset vendor` never run hooks.

### TypeScript and JavaScript Hooks

A hook ending in `.ts` or `.mts` is bundled and typechecked by Typeset, then executed with the installed Node.js, Bun, or Deno runtime (`runtime`). `.js`, `.mjs`, and `.cjs` hooks run directly without bundling. The Docker image (`ghcr.io/efe-clk/typeset`) ships with Node.js preinstalled.

```ts
// hooks/stats.ts
import { distFiles, readDist, write } from "typeset/hooks";

const pages = distFiles().filter((file) => file.endsWith(".html"));
write("stats.json", { pages: pages.length });
```

`typeset/hooks` is a small built-in helper module that works identically on Node, Bun, and Deno:

| Export | Behavior |
|---|---|
| `write(path, data)` | Adds a file to the site (writes under `TYPESET_OUT`). Strings and bytes are written verbatim; other values are serialized as JSON |
| `distFiles()` | All files in the built site (`post_build` only) |
| `readDist(path)` | Reads a built site file as UTF-8 text (`post_build` only) |
| `changed()` | Changed file paths in `typeset dev`; `null` on full builds |
| `root`, `outDir`, `distDir`, `baseUrl`, `env`, `dev` | Parsed values of the `TYPESET_*` environment variables |

- Hooks can import sibling `.ts` modules via relative paths (`import { count } from "./lib.ts"`), bundled into a single file. npm packages installed with `typeset add` and runtime built-ins like `node:fs` resolve at runtime.
- Types are checked with `tsc` using Typeset's hook compiler settings (not the browser `tsconfig.json`). Install `typeset add -D @types/node` (or `@types/bun`) for runtime built-in types. Type errors respect `[scripts] typecheck`.
- For editor support on `typeset/hooks`, place a `tsconfig.json` in `hooks/`:

```jsonc
// hooks/tsconfig.json
{
  "compilerOptions": {
    "target": "es2022",
    "lib": ["es2023"],
    "module": "esnext",
    "moduleResolution": "bundler",
    "allowImportingTsExtensions": true,
    "noEmit": true,
    "strict": true,
    "types": ["node"]
  },
  "include": [".", "../.typeset/cache/hooks/typeset-hooks.d.ts"]
}
```

## `[extra]`

Arbitrary key-value settings available in templates (`{{ site.extra.github }}`) and Typst (`site.extra.github`).

## Profiles: `[env.<name>]`

When active, a profile overrides keys from the root config. Overrides merge deeply—`build = { drafts = true }` does not erase other `[build]` keys.

```toml
[env.development]
base_url = "http://localhost:1111"
build = { drafts = true, future = true }

[env.staging]
base_url = "https://staging.example.com"
```

- `typeset build` uses `production` by default; `typeset dev` uses `development`. Neither profile needs to be declared in `site.toml`.
- Select another profile with `typeset build --env staging` or `TYPESET_ENV=staging typeset build`.
- Selecting a nonexistent profile is an error, and inactive profiles are still validated on every build.
- In `typeset dev`, `base_url` always points to the local dev server.

## Environment Variables

Any setting can be overridden via a `TYPESET_`-prefixed environment variable, separating nested tables with `__` (double underscore):

```sh
TYPESET_BASE_URL=https://staging.example.com typeset build
TYPESET_BUILD__MINIFY=false typeset build
```

Values are parsed as TOML literals (`true`, `3`, `["a", "b"]`) and fall back to plain strings.

## Precedence

CLI flags (`--base-url`, `--drafts`) > environment variables > active profile > `site.toml` > defaults.

Configuration errors identify their exact source: `site.toml:7:1`, `[env.staging] in site.toml`, `environment variable TYPESET_BASE_URL`, or `option --base-url`.

## Collection Config: `_collection.toml`

`_collection.toml` inside a collection directory is covered in [Writing Content](content.md#collections-blogs-news-notes). Supported keys: `title`, `sort_by` (`date`, `weight`, `title`), `order` (`asc`, `desc`), `paginate`, `template`, `feed`, and `[schema]` ([Schemas](content.md#schemas-validating-fields)).

Placing `_from_data.toml` in a directory generates one page per record in a data file ([Pages from data](content.md#pages-from-data-_from_datatoml)).
