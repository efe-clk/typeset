# Templates and Themes

Typst produces the page **content**; templates wrap it in an HTML shell (header, navigation, footer); CSS defines the visual style. A site works even without custom templates because `typeset` ships with clean, accessible built-in templates.

## Built-in Themes

Typeset includes two ready-to-use themes—`default` (blogs and guides) and `docs` (documentation sites)—requiring no network access to install:

```sh
typeset create mysite --theme docs    # when creating a new site
typeset theme add default             # into an existing site
```

Both support light and dark color schemes, meet WCAG AA contrast requirements, and include English and Turkish UI strings. See [Themes](themes.md#built-in-themes) for options.

## Template Lookup Order

Templates are searched in the following order; the first match wins:

1. Site `templates/` directory,
2. Active theme `themes/<name>/templates/` directory,
3. `typeset`'s built-in templates.

To override a single template from a theme, place a file with the same path inside `templates/`. For example, `templates/partials/footer.html` replaces only the footer.

| Template | Used for |
|---|---|
| `page.html` | Regular pages (unless frontmatter specifies a different `template`) |
| `collection.html` | Collection listing pages |
| `taxonomy.html` | All terms of a taxonomy (`/tags/`) |
| `term.html` | Pages belonging to one term (`/tags/typst/`) |
| `404.html` | Generated 404 pages |
| `og.typ` | Share images (Typst; [below](#share-images-ogtyp)) |
| `base.html` | Base layout extended by the other templates |

## Extending Templates

These supported extension points are part of the frozen [public surface](reference/surface.md#templates):

**Full override.** Place a file with the same name in `templates/`. The theme's or built-in template is completely bypassed.

**Extend the theme's template.** Rather than copying a theme file, extend it via `@theme/` and override only the blocks you need, keeping the original content with `{{ super() }}`:

```jinja
{# templates/page.html #}
{% extends "@theme/page.html" %}
{% block main %}
<p class="announcement">New release out now!</p>
{{ super() }}
{% endblock %}
```

Your site keeps receiving theme updates automatically. `@theme/<name>` refers to the active theme's template (nearest layer when a theme extends another); `@theme:<theme>/<name>` targets a specific ancestor theme ([Themes](themes.md#extending-another-theme)); `@typeset/<name>` refers to `typeset`'s built-in template (`@typeset/page.html`).

**Wrap built-in partials.** `typeset/head.html` (SEO metadata) and `typeset/search.html` (search widget) can be overridden by the same path. Include the original via `@typeset/` so you keep receiving future additions:

```jinja
{# templates/typeset/head.html #}
{% include "@typeset/typeset/head.html" %}
<meta name="theme-color" content="#1a1a2e">
```

The internal markup of built-in partials may evolve across releases (for example, new SEO tags). Wrapping instead of copying ensures your site stays up to date.

**Blocks.** The built-in `base.html` guarantees two stable blocks:

| Block | Location |
|---|---|
| `head` | End of `<head>`, after `typeset/head.html` |
| `main` | Inside `<main>`, filled by `page.html`, `collection.html`, `taxonomy.html`, `term.html`, and `404.html` |

**Macros and partials.** Put reusable HTML in a macro file and load it with `import`. Macro and partial files follow the same lookup order as templates:

```jinja
{# themes/mytheme/templates/macros.html #}
{% macro card(p) %}<a class="card" href="{{ p.url }}">{{ p.title }}</a>{% endmacro %}

{# themes/mytheme/templates/collection.html #}
{% extends "base.html" %}
{% import "macros.html" as m %}
{% block main %}{% for p in collection.pages %}{{ m.card(p) }}{% endfor %}{% endblock %}
```

Overriding a macro requires providing the whole `templates/macros.html` file; small `{% include "partials/footer.html" %}` files are easier for sites to override piecemeal.

**Internal variables.** Names starting with `__` (such as `__typeset_assets`) are internal plumbing for built-in partials and may change without notice. Referencing them in a site or theme template emits a warning; use `asset()`, `script()`, and documented variables instead. Directories and files starting with `@` are reserved by `typeset`.

## Template Syntax

Templates use [Jinja](https://jinja.palletsprojects.com/en/stable/templates/) syntax (powered by `minijinja`).

```jinja
{% extends "base.html" %}
{% block main %}
<article>
  <h1>{{ page.title }}</h1>
  {% if page.date %}
  <time datetime="{{ page.date }}">{{ page.date | date("[day].[month].[year]") }}</time>
  {% endif %}
  {{ page.content }}
</article>
{% endblock %}
```

- Values are auto-escaped for HTML (`<` → `&lt;`). `page.content` is marked safe HTML.
- Accessing an undefined variable is an error so typos fail loudly. Guard optional fields with `{% if page.summary %}`, `x is defined`, or `x | default("...")`.
- Template syntax errors are reported up front with file and line numbers.

### Writing Your Own `base.html`

Include `typeset/head.html` inside `<head>` so `typeset` emits SEO metadata (description, canonical URL, Open Graph, Twitter cards, JSON-LD, feed links, `hreflang`) and math fonts when needed:

```jinja
<head>
<meta charset="utf-8">
<title>{{ page.title }} · {{ site.title }}</title>
<link rel="stylesheet" href="{{ asset('css/main.css') }}">
{% include "typeset/head.html" %}
</head>
```

## Available Variables

| Name | Contents |
|---|---|
| `site` | `title`, `author`, `base_url`, `default_lang`, `languages`, `menus`, `extra`, `taxonomies`, `theme`; `title` and `menus` are localized for the page's language (see [Menus](#menus)) |
| `theme` | Active theme's `name`, `version`, `options` (`theme.options.accent`), and `css` (generated option stylesheet URL, loaded automatically by `typeset/head.html`); empty if no theme ([Themes](themes.md#using-options)) |
| `page` | `title`, `url`, `path` (`/content/posts/first.typ`), `permalink` (full URL), `date`, `updated`, `summary`, `authors`, `lang`, `terms`, `term_links` (`page.term_links.tags` → `name`, `slug`, `url`), `reading_time`, `word_count`, `related`, `series`, `previous`, `next`, `backlinks` ([relationships](content.md#related-pages-and-relationships)), `translation_key`, `translations` (`lang`, `url`, `title`), `alternates` (`hreflang` entries), `frontmatter`, `content` (HTML), `toc`, `canonical`, `seo`, `json_ld`, `pdf` (PDF URL if enabled), `math` (`font`, `css` when the page contains MathML) |
| `pages` | All pages (own fields and `frontmatter`; `content`, `word_count`, and relationships exist only on `page`). Callable for [queries](#queries-pages-and-group_by) |
| `lang` | Current page's language code |
| `home` | Home URL for the current language (`/tr/`); `/` if that language has no home page |
| `collections` | Sorted pages of collections in the current language: `{% for p in collections.posts %}` |
| `sections` | Tree of collections in the current language for navigation sidebars: `name`, `title`, `url`, `pages`, `sections`. Sorted by listing page `weight`, then title |
| `taxonomies` | Taxonomies: `taxonomies.tags.title` (localized) and `taxonomies.tags.terms` (`name`, `slug`, `url`, `count`) |
| `feeds` | Feeds relevant to this page: `title`, `type`, `format`, `url` |
| `data` | Data files from `data/`: `data.team` ([below](#data-files-data)) |
| `collection` | On collection listing pages: `name`, `title`, `url`, `pages` |
| `paginator` | On paginated listings: `number`, `total`, `pages`, `previous`, `next`, `urls` |
| `taxonomy`, `term` | On taxonomy and term pages |

`page.toc` is a nested heading tree where each node has `level`, `id`, `title`, `number`, and `children`.

### Functions and Filters

| Expression | Behavior |
|---|---|
| `url("/about/")` | Prepends the site's subpath if deployed under one (`/blog/about/`) |
| `url("/about/", absolute=true)` | Full URL with `base_url` |
| `asset("css/main.css")` | Fingerprinted asset URL (`/assets/css/main.d784ff6b8f.css`). Missing files fail the build |
| `x \| date("[day].[month].[year]")` | Formats dates using Typst's `display` pattern. Without a format: `2026-12-01` |
| `x \| date("[day padding:none] [month repr:long] [year]")` | `3 December 2026`: `padding:none` strips leading zeros; `[month repr:long]` and `[month repr:short]` localize month names |
| `t("next")` | Looks up a localized UI string (below) |
| `pages(collection="posts", limit=3)` | Filters, sorts, and slices pages (below) |
| `x \| group_by("year")` | Groups pages (below) |

### Menus

`site.menus.main` merges [`site.toml` entries](configuration.md#menu) with [pages that added themselves](content.md#adding-a-page-to-a-menu) in order.

| Field | Contents |
|---|---|
| `title`, `url` | Label and URL; pass through `url(item.url)` |
| `children` | Submenu items (empty list if none) |
| `current` | `true` when this item points to the current page |
| `active` | `true` when this item is the current page or an ancestor of it (`/posts/` is `active` on `/posts/first/`). Home (`/`, `/tr/`) is `active` only on itself |

```html
{% for item in site.menus.main | default([]) %}
<li><a href="{{ url(item.url) }}"{% if item.current %} aria-current="page"{% elif item.active %} aria-current="true"{% endif %}>{{ item.title }}</a>
  {% if item.children %}<ul>{% for child in item.children %}<li><a href="{{ url(child.url) }}">{{ child.title }}</a></li>{% endfor %}</ul>{% endif %}
</li>
{% endfor %}
```

### Queries: `pages(…)` and `group_by`

`pages` is both a list (`pages[:3]`, `{% for p in pages %}`) and a function taking the same options as Typst's [`pages`](content.md#queries-pages-and-group-by): `collection`, `lang`, `taxonomy`, `term`, `where`, `sort`, `limit`, `offset`.

```jinja
{% for p in pages(collection="posts", sort=["-date", "title"], limit=3) %}…{% endfor %}
{% for p in pages(where={"level": "intro", "tags": "typst"}) %}…{% endfor %}

{% for year in pages(collection="posts") | group_by("year") %}
<h2>{{ year.name }}</h2>
<ul>{% for p in year.pages %}<li><a href="{{ p.url }}">{{ p.title }}</a></li>{% endfor %}</ul>
{% endfor %}
```

- The only difference is `where`: in templates, pass a dictionary of expected field values instead of a closure. When a page field is a list, matching any element suffices; `none` matches missing fields. For more complex filters, use Jinja's `selectattr` and `rejectattr`.
- `group_by` gives each group `name`, `date`, `url`, and `pages`: `{{ month.date | date("[month repr:long] [year]") }}`. Pages without a value appear in a trailing group with `name = none`.

### Data Files: `data`

[Data files](content.md#data-files-data-file) in `data/` are exposed by name:

```jinja
{% for member in data.team.members %}
  <li>{{ member.name }}, {{ member.joined | date("[month repr:long] [year]") }}</li>
{% endfor %}
```

- Subdirectories become nested objects: `data/org/units.yaml` → `data.org.units`. Use bracket syntax for hyphenated names: `data["side-menu"]`.
- Iterating a folder (`{% for name in data.org %}`) yields the file names inside it.
- Reading a missing file is an error; guard optional files with `{% if data.banner is defined %}`.
- Dates are ISO strings (`"2024-03-01"`) ready for the `date` filter. Without a [schema](content.md#data-file-schemas), CSV values remain strings.
- In `typeset dev`, editing a data file rebuilds only the pages whose templates read it.

### Interface Strings: `i18n/`

Static UI labels ("Next", "Table of contents") live in per-language TOML files under `i18n/`:

```toml
# i18n/en.toml
next = "Next"
count = "{n} posts"
date = "[day padding:none] [month repr:long] [year]"

[nav]
home = "Home"
```

```jinja
{{ t("next") }}  {{ t("nav.home") }}  {{ t("count", n=3) }}  {{ page.date | date(t("date")) }}
```

- Lookups check the site's `i18n/<lang>.toml` first, then `themes/<theme>/i18n/<lang>.toml`. Override a single theme string by writing just that key in the site file.
- Regional codes like `en-GB` fall back to `en.toml`.
- A missing key fails the build and tells you which file to add it to.
- Month names (`months.long`, `months.short`) and default 404 strings (`not_found.title`, `not_found.text`, `not_found.home`) are built in for English and Turkish. For other languages, define all twelve month names: `months.long = ["Januar", "Februar", …]`.

## Site Search

`typeset build` builds a client-side [Pagefind](https://pagefind.app) search index automatically (disable with `[build] search = false`). Search runs entirely in the browser with no server required.

- **Search widget:** `{% include "typeset/search.html" %}` inserts the search box (included in the `default` and `docs` headers). Labels localize automatically. When search is disabled, the partial outputs nothing and `search` is empty.
- **What gets indexed:** Regular `.typ` pages. Listing, taxonomy, 404, `noindex: true`, and externally canonicalized pages are skipped.
- **Per-language indexes:** Each language searches only its own pages, with stemming support.
- **Indexing scope:** The element marked `data-pagefind-body` (`<main>` in built-in and official themes), or the full `<body>` if absent. Add `data-pagefind-ignore` to elements like tables of contents.
- **Styling:** Customize via `--pf-*` CSS custom properties (`--pf-text`, `--pf-background`, `--pf-border`, …).

## Share Images: `og.typ`

Generate a custom Open Graph preview image for every page using Typst. Enable in `site.toml`:

```toml
[build]
og_images = true
```

- **Which pages:** Every page without an explicit frontmatter `image`. Listing, taxonomy, and 404 pages use `[seo] image`.
- **Template lookup:** Site `templates/og.typ`, then theme `templates/og.typ`, then `typeset`'s built-in card template.
- **Authoring:** A standard Typst file that reads page data via `@typeset/web`. Default canvas is 600 × 315 pt rendered at 2× into a 1200 × 630 PNG. Only the first page is used.

  ```typst
  // Import with an alias so `page` does not shadow Typst's `#set page(...)`.
  #import "@typeset/web:0.1.0" as typeset

  #set page(fill: rgb("#16181d"))
  #set text(fill: white, size: 14pt)

  #text(weight: "bold", typeset.site.title)
  #v(1fr)
  #text(size: 34pt, weight: "bold", typeset.page().title)
  ```

  `og.typ` can also read files such as `image("../assets/images/logo.svg")`.
- **Output:** Written under `/og/` with a content hash (`/og/posts/math.03088be430.png`) for long-term caching.
- **Caching:** Cached in `.typeset/cache/og/` and regenerated only when page metadata, site config, or referenced files change.

## PDF Versions: `pdf.typ`

Generate a PDF version of every page using Typst's native PDF backend. While web pages follow theme CSS, PDFs honor Typst typography (`#set text(...)`, `#set page(...)`). Enable in `site.toml`:

```toml
[build]
pdf = true
```

- **Which pages:** Every page except 404 pages. Opt individual pages out with `pdf: false`, or opt in with `pdf: true` while `[build] pdf = false`. Listing and taxonomy pages do not generate PDFs.
- **Output:** Placed beside the page (`/posts/first/` → `/posts/first/first.pdf`, home → `/index.pdf`). Access the URL via `page.pdf`:

  ```jinja
  {% if page.pdf %}<a href="{{ page.pdf }}" type="application/pdf">{{ t("pdf.link") }}</a>{% endif %}
  ```

- **Layout:** Site `templates/pdf.typ`, then theme `templates/pdf.typ`, then `typeset`'s built-in layout (A4, title, date, summary, page numbers). `pdf.typ` exports a `template(body)` function:

  ```typst
  #import "@typeset/web:0.1.0" as typeset

  #let template(body) = {
    set page(paper: "a5", numbering: "1")
    set text(font: "New Computer Modern", size: 10pt)
    text(size: 18pt, weight: "bold", typeset.page().title)
    body
  }
  ```

  Call `typeset.pdf-template(body)` to build on top of the built-in layout.
- **Links:** `page-link` and internal `/` links become full URLs (`https://example.com/about/`). Links to unpublished pages render as plain text.
- **Metadata & accessibility:** PDF title, authors, keywords, and date come from page metadata; PDFs are tagged and deterministic.
- **Web markers:** `@typeset/web` markers (`class`, `raw-html`, `as-svg`) render only their inner content (`raw-html` HTML is omitted).
- **Caching:** Cached in `.typeset/cache/pdf/`.

## CSS and Assets: `assets/`

Files in `themes/<name>/assets/` and site `assets/` are processed and published:

- Filenames are content-hashed (`css/main.css` → `/assets/css/main.d784ff6b8f.css`) for immutable caching.
- `@import "_layout.css";` in CSS is bundled into a single file, autoprefixed, and minified.
- Files starting with `_` are partials only and are not emitted standalone.
- Relative `url(../images/logo.svg)` references in CSS are rewritten to fingerprinted URLs; missing assets fail the build.
- **Site wins:** a site file at `assets/css/_variables.css` overrides the theme's file at the same path. The `default` theme includes an empty `_site.css` hook for custom rules.

### TypeScript

`.ts` and `.tsx` files under `assets/` are compiled and bundled; include them in templates by their `.ts` path:

```jinja
{{ script('js/main.ts') }}
```

This emits the `<script type="module" src="/assets/js/main.4f1c2a9b7d.js">` tag along with `<link rel="modulepreload">` for shared chunks. See [TypeScript scripts](scripts.md) for page-specific scripts, npm packages, and typechecking.

Embed an interactive component in a template with `{{ island("islands/search.tsx", load="idle") }}`: see [Interactive islands](islands.md).

Files in `static/` are copied verbatim without hashing: `static/favicon.ico` → `/favicon.ico`.

## Syntax Highlighting Colors

Code blocks emit semantic classes styled by CSS. Generate another light/dark theme pair with:

```sh
typeset util highlight-css --list
typeset util highlight-css --light InspiredGitHub --dark OneHalfDark > assets/css/_code.css
```

The dark palette applies automatically via `prefers-color-scheme: dark`.

## HTML Class Names

Elements your theme CSS can style:

| HTML | Source |
|---|---|
| `<div class="math">`, `<span class="math">` | Math |
| `<div class="frame">` | Drawings and SVG-fallback elements |
| `<div class="grid" data-columns="2">` | `grid` |
| `<div class="columns" data-count="2">` | `columns` |
| `<section class="footnotes">` | Footnotes |
| `<section class="bibliography">` | Bibliography |
| `<nav class="toc">` | `outline()` |
| `<pre class="hl-code">`, `hl-keyword`, … | Code blocks |
| `<span class="smallcaps">`, `underline`, `overline` | Text decorations |
| `#class("name")` | `@typeset/web` |
