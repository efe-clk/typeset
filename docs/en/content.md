# Writing Content

Every page is a Typst file. Everything you know in Typst works; `typeset` converts the result into semantic HTML instead of PDF. The site's overall appearance (fonts, spacing, heading sizes) comes from the theme's CSS; Typst's own defaults and page layout settings (`#set page(...)`) do not carry over to the web page, though they do apply in the page's [PDF version](templates.md#pdf-versions-pdftyp). Formatting you apply directly to text (weight, color, size, alignment) does appear on the web page; see the [table below](#typst-elements-in-html).

## Structure of a Page

```typst
#metadata((
  title: "First post",
  date: datetime(year: 2026, month: 12, day: 1),
  summary: "Short description shown in search results and listings.",
  tags: ("announcement", "typst"),
))<frontmatter>

The page body starts here.

= A section

Section headings are written with `=`.
```

- **Frontmatter** (`#metadata((...))<frontmatter>`): the page's title, date, and other metadata. At most one per page; completely optional.
- **Page language** is passed to Typst automatically (the site's default language or the page's own language; see [Multilingual sites](#multilingual-sites)); quotation marks and hyphenation follow that language's rules. You do not need `#set text(lang: ...)`.
- **Heading levels:** The page `title` is rendered at the top by the template (`<h1>`). Headings written with `=` in Typst become sections underneath it (`<h2>`, `<h3>`, …).

## Pages and URLs

| File | URL |
|---|---|
| `content/index.typ` | `/` |
| `content/about.typ` | `/about/` |
| `content/posts/index.typ` | `/posts/` |
| `content/posts/first-post.typ` | `/posts/first-post/` |
| `content/Famous Posts/First.typ` | `/famous-posts/first/` |

- File and directory names are slugified into ASCII when converted to URLs (`ü` → `u`, spaces → `-`).
- `index.typ` is the page for its directory.
- Files and directories starting with `_` (`_lib.typ`, `_partials/`) are not pages. Put shared Typst helpers there and import them with `#import "_lib.typ": note`.
- Non-`.typ` files (images, PDFs) are published when referenced by a page.
- If two pages resolve to the same URL (e.g., `posts.typ` and `posts/index.typ`), the build fails and reports both files.
- To decouple a page's URL from its filename, set `slug` in frontmatter (below).

## Frontmatter Fields

| Field | Type | Purpose |
|---|---|---|
| `title` | string | Page title: `<title>`, listings, feeds, share cards |
| `date` | `datetime` | Publication date. Collections sort by this; a future date keeps the page unpublished until that date |
| `updated` | `datetime` | Last updated date (feeds, sitemap) |
| `summary` | string | Short description: search engines, share cards, listings, feeds |
| `author` | string or array of strings | Author(s). Falls back to `author` in `site.toml` |
| `tags`, `categories` | string or array of strings | Tags and categories; any custom taxonomies defined in `site.toml` (e.g., `series`) also work here |
| `draft` | `true`/`false` | Draft: excluded from production builds, shown in `typeset dev` |
| `weight` | integer | Sort order when a collection uses `sort_by = "weight"` (smaller first) |
| `series_order` | integer | Order of the post within its [series](#series) (smaller first) |
| `menu` | string, dict, or array | [Menus](#adding-a-page-to-a-menu) the page joins: `"main"` or `(name: "main", weight: 10)` |
| `slug` | string | Last segment of the URL: `slug: "hello"` → `/posts/hello/`. Cannot be used on `index.typ` |
| `template` | string | Template for this page (e.g., `"wide.html"`); defaults to `page.html` |
| `image` | string | Share card image: file relative to the page (`cover.jpg`), site path (`/images/card.png`), or full URL |
| `canonical` | string | Canonical URL if the post was originally published elsewhere |
| `noindex` | `true`/`false` | Ask search engines not to index this page; also omits it from the sitemap and site search |
| `pdf` | `true`/`false` | Whether to generate a PDF version of this page; falls back to `[build] pdf` ([Templates](templates.md#pdf-versions-pdftyp)) |
| `aliases` | string or array of strings | Old URLs that redirect here (e.g., `"/old/post/"`) |
| `lang` | string | Page language (in a multilingual site; below) |
| `translation_key` | string | Links translations of the same page across languages |
| `scripts` | string or array of strings | Page-only TypeScript scripts (`"js/chart.ts"`), appended at the end of the page. See [Scripts and data](#scripts-and-data-script-and-data) |

- Dates use Typst's `datetime`: `datetime(year: 2026, month: 12, day: 1)`. Times are optional (`hour: 9, minute: 30, second: 0`); there is no timezone offset, and times are treated as UTC.
- A single value works anywhere an array is expected: `tags: "typst"` is identical to `tags: ("typst",)`.
- A field with the wrong type fails the build and points to the exact line.
- Extra fields not listed above are allowed freely (e.g., `toc: true`, `accent: "blue"`); templates and `@typeset/web` can read them. The `default` theme shows a table of contents box when `toc: true`. To validate fields in a collection, see [Schemas](#schemas-validating-fields).

## Collections (Blogs, News, Notes)

Placing a `_collection.toml` file inside a directory turns it into a collection. Pages inside it (including subdirectories) are sorted and receive a listing page.

```toml
# content/posts/_collection.toml
title = "Posts"       # listing page title
sort_by = "date"      # date (default), weight, or title
order = "desc"        # defaults to desc for date (newest first), asc otherwise
paginate = 10         # posts per listing page; omit for a single page
feed = true           # generate Atom, RSS, and JSON feeds
template = "collection.html"
```

- The listing page lives at `/posts/`; paginated pages live at `/posts/page/2/`, `/posts/page/3/`, …
- If the directory contains `index.typ`, that file becomes the listing page: you can write custom prose and render the list via the template or `@typeset/web`. Otherwise the listing page is generated automatically.
- Feeds are placed beside the listing page: `/posts/atom.xml`, `/posts/rss.xml`, `/posts/feed.json`.
- Pages missing a date or title sort to the end.
- Titles follow the alphabet of the collection's language: `ç` comes right after `c` in Turkish, `å` after `z` in Swedish. Case is ignored.

## Schemas: Validating Fields

Defining a schema for a collection or data file catches typos, missing fields, and broken references before publishing, pointing directly to the offending line. Schemas are optional; collections without one keep accepting arbitrary fields.

### Collection Schemas

```toml
# content/posts/_collection.toml
title = "Posts"

[schema]
strict = true
title = { type = "string", required = true, max = 70 }
date = { type = "date", required = true }
level = { type = "enum", values = ["intro", "advanced"], default = "intro" }
cover = "image"
editor = { type = "ref", to = "data:team.members", key = "id" }
related_posts = { type = "list", items = { type = "ref", to = "collection:posts" } }
```

```text
error: frontmatter field `level`: expected one of `intro`, `advanced`, found `"advnced"`; did you mean `advanced`?
 --> content/posts/first-post.typ:4:3
```

- Each entry defines a field: either a shorthand type (`cover = "image"`) or a rule table. See [Types and rules](#types-and-rules) below.
- The schema applies to every page in the collection except the directory's `index.typ` listing page. In nested collections, each page uses its innermost collection's schema. In multilingual sites, a `_collection.toml` inside a language directory applies only to that language.
- `strict = true` rejects unknown frontmatter fields. [Built-in frontmatter fields](#frontmatter-fields) (`summary`, `draft`, …) and configured taxonomies remain allowed even when omitted from `[schema]`. Without `strict`, extra fields are left alone.
- Built-in fields can also appear in `[schema]` to make them required or constrain their length/values, though their underlying type cannot be changed (`title` cannot become an `int`).
- Missing optional fields receive their `default` (or `none` if no default is set). Templates and pages see resolved values directly: `page.frontmatter.level`.
- `typeset check` reports all schema errors across all pages at once.
- [`typeset new page posts/new-post`](commands.md#typeset-new-page-path--typeset-new-collection-path) pre-fills required schema fields automatically.

### Data File Schemas

A [data file's](#data-files-data-file) schema sits beside it: `data/team.schema.toml` for `data/team.toml`.

```toml
# data/team.schema.toml
[members]
type = "list"
required = true

[members.items]
type = "object"

[members.items.fields]
id = { type = "string", required = true }
name = { type = "string", required = true }
role = { type = "string", default = "Author" }
joined = "date"
bio = "markup"
```

- If the data file itself is a list (CSV, or JSON starting with `[`), the schema describes each item; otherwise it describes the top-level fields.
- **CSV:** columns declared as `int`, `float`, or `bool` are coerced from strings into real numbers or booleans (`#row.price * 2`). Empty cells count as omitted.
- **JSON and YAML dates:** strings declared as `date` or `datetime` become Typst `datetime` values.
- Defaults are present in pages, templates, and TypeScript scripts even when omitted from the data file.
- Errors point to the line in the data file: `data/team.toml:7:1: `members.1.name`: is required`.
- Themes can also ship data schemas (`themes/<name>/data/team.schema.toml`): the site's `data/team.…` is validated against it unless the site provides its own schema. A schema without a matching data file is an error.

### Types and Rules

| `type` | Value |
|---|---|
| `string` | Text. `min`/`max` bound length; `pattern` checks a regex |
| `int`, `float` | Integer or floating-point number. `min`/`max` bound value |
| `bool` | `true` or `false` |
| `date`, `datetime` | `date` for calendar dates only, `datetime` when times are allowed. Use `datetime` if posts include timestamps. In frontmatter: `datetime(…)`; in data files: `2026-12-01` or `2026-12-01T09:30:00` |
| `enum` | One of the strings listed in `values` |
| `color` | `#rgb`, `#rrggbb`, or `#rrggbbaa` |
| `url` | `https://…` URL |
| `image` | Existing image: a file in `assets/` (`"img/cover.jpg"`), a file beside the page, a `/` site path, or a full URL |
| `page` | Existing page on the site: URL (`"/about/"`) or source path (`"/content/about.typ"`) |
| `ref` | Existing item referenced by `to` (below) |
| `markup` | String containing Typst markup; syntax is checked at build time |
| `list` | List whose elements follow `items`. `min`/`max` bound item count. A single scalar is treated as a one-element list |
| `object` | Nested fields described in `fields` |

Every field supports `required`, `default`, `deprecated`, and `renamed_from` with the same semantics as [theme options](themes.md#theme-options).

**References (`ref`):**

- `to = "collection:posts"`: a page in that collection, identified by path within the collection (`"first-post"`, `"2026/summary"`), slug, or source path (`"/content/posts/first-post.typ"`).
- `to = "data:team.members"`: an entry in a data list, matched by `slug` by default or by `key = "id"`. If the data file itself is a list, omit the field path: `to = "data:prices"`.
- Referencing a missing target is a build error. If the target page is a draft or future-dated, the error explains why.
- The field keeps its string value; look up the referenced record in your page or template:

  ```jinja
  {% for member in data.team.members if member.id == page.frontmatter.editor %}
    {{ member.name }}
  {% endfor %}
  ```

- `author` can also be a `ref`, but Typeset writes the raw field string into feeds and share cards—if you store author IDs, use a separate field like `editor`.

**Rich text (`markup`):** evaluated into Typst content with `eval` in pages; remains a plain string in templates and scripts:

```typst
#import "@typeset/web:0.1.0": data-file

#for member in data-file("team").members [
  *#member.name:* #eval(member.bio, mode: "markup")
]
```

## Pages from Data: `_from_data.toml`

Every record in a [data file](#data-files-data-file) can automatically generate a page—for example, a profile page for every team member or a detail page for every product. Place two files in a content directory:

```toml
# data/team.toml
[[members]]
id = "ada"
name = "Ada Lovelace"
role = "Editor"
joined = 2024-03-01
bio = "Writer and *editor*."
```

```toml
# content/team/_from_data.toml
data = "team"        # data/team.toml
items = "members"    # list inside the data file
slug = "id"          # last URL segment: /team/ada/

[fields]             # page frontmatter field = record field
title = "name"
date = "joined"
summary = "{name}, {role}"
```

```typst
// content/team/_item.typ
#import "@typeset/web:0.1.0": item

*Role:* #item().role

#eval(item().bio, mode: "markup")
```

`_item.typ` renders each record's page; `item()` returns that record (dates are Typst `datetime` values).

| Key | Purpose |
|---|---|
| `data` | Name of the data file (required) |
| `items` | Path to the list inside the data file (`"org.members"`). Omit if the file itself is a list (CSV) |
| `slug` | Field providing the URL slug; defaults to `slug`. Values are slugified (`"Ada Lovelace"` → `ada-lovelace`) |
| `[fields]` | Mapping from [frontmatter fields](#frontmatter-fields) to record fields |
| `[filter]` | Only include records matching these values: `role = "Editor"`, `city = ["Izmir", "Ankara"]` (matches any) |
| `draft` | Boolean field marking a generated page as a draft when `true` |
| `lang` | Field specifying the page's language (below) |
| `template` | Typst template file; defaults to `_item.typ`. Relative to the directory (`"../_person.typ"`) or `/` for site root |

- Values in `slug` and `[fields]` accept nested paths (`"address.city"`) and brace interpolation (`slug = "{year}-{id}"`).
- Generated pages behave identically to hand-written pages: they participate in taxonomies, collections, feeds, search, sitemaps, OG images, and PDFs. If the directory has a `_collection.toml`, they join the collection and are checked against its [schema](#schemas-validating-fields).
- `_item.typ` can have its own `#metadata(…)<frontmatter>` (e.g., a shared `template`); values from `[fields]` override it.
- Hand-written pages can coexist in the same directory. Link to generated pages as if their `.typ` file existed: `#page-link("/content/team/ada.typ")`.
- If records are a map of named tables (`[ada]`, `[grace]`), the table key becomes the default `slug`.
- Editing a single record rebuilds only that record's page.
- A missing `slug`, wrong field type, or colliding URL fails the build and points to the line in the data file. An empty list or a field name absent from every record emits a warning.

**In multilingual sites**, two patterns are supported:

- **One file per language:** `data = "team.{lang}"` for `data/team.en.toml` and `data/team.tr.toml`. Pages sharing a `slug` are linked as translations.
- **Language per record:** a field such as `lang = "tr"` in each record plus `lang = "lang"` in `_from_data.toml`. Records without the field use the default language. Map `translation_key = "id"` in `[fields]` to link translations with different slugs.

If neither is set, generated pages inherit the directory's language (`content/tr/…` → Turkish, others → default language).

## Tags, Categories, and Other Taxonomies

`tags` and `categories` in frontmatter automatically generate taxonomy pages:

- `/tags/`: all tags with post counts.
- `/tags/typst/`: posts tagged `typst`, newest first.
- `Typst` and `typst` merge into the same tag; the display name comes from the first page that uses it.

Add custom taxonomies (such as `series`) and configure feeds or pagination under `[taxonomies]` in `site.toml` ([Configuration](configuration.md#taxonomies)).

## Related Pages and Relationships

`typeset` computes relationships between pages automatically. The `default` and `docs` themes display them out of the box; in your own templates read `page.related`, and in Typst read `page().related`.

| Field | Contents |
|---|---|
| `related` | Pages sharing the most taxonomy terms |
| `series` | The page's series: `name`, `url`, `position` (1-based), `total`, `pages`, `previous`, `next`; empty if not in a series |
| `previous`, `next` | Previous and next page in the collection's sort order; empty if none. In a newest-first blog, `next` is the older post |
| `backlinks` | Pages that link to this page, sorted by URL |
| `word_count`, `reading_time` | Word count and estimated reading time (in minutes, rounded up) |

### Related Pages

Up to three pages in the same language sharing the most tags, categories, or other taxonomy terms. Ties break by newest date first. Configure which taxonomies count and the maximum count via `[build] related` ([Configuration](configuration.md#build)).

### Series

Enable the `series` taxonomy in `site.toml` for multi-part articles:

```toml
[taxonomies]
tags = {}
categories = {}
series = {}
```

Then set `series` (and optionally `series_order`) in each post's frontmatter:

```typst
#metadata((
  title: "Ownership",
  series: "Learning Rust",
  series_order: 2,
))<frontmatter>
```

Posts without `series_order` appear after ordered ones, oldest first; if none specify `series_order`, the series sorts by date. If a post lists multiple series, `page.series` uses the first. All posts in the series are also listed at `/series/learning-rust/`.

### Backlinks

Links written with `page-link` or internal `/…` URLs count as backlinks. Links generated by pages that query site data themselves (such as an archive built with `pages()`) are excluded because they are generated listings rather than editorial citations.

### Reading Time

Calculated from the page's body text—drawings, equations, and scripts are excluded, and each CJK character counts as a word. Adjust the speed with `[build] reading_speed`. Inside Typst, `page().reading_time` and `page().word_count` are `none` for pages that query site data themselves because their body is not finalized yet during that pass; templates, `pdf.typ`, and `og.typ` always see the final values.

## Adding a Page to a Menu

```typst
#metadata((
  title: "About Us",
  menu: "main",
)) <frontmatter>
```

The page joins its language's `main` menu using its title. To customize order, label, or parent:

```typst
menu: (name: "main", weight: 10, title: "About", parent: "/company/"),
```

| Field | Purpose |
|---|---|
| `name` | Menu name (required) |
| `weight` | Sort order: smaller first; defaults to `0`. May be negative |
| `title` | Menu label; defaults to the page's `title` |
| `parent` | URL of the parent menu item: an item from `site.toml` or another page in the menu |

- Ties in `weight` keep [`site.toml` items](configuration.md#menu) first in declaration order, followed by pages sorted by title.
- Pass a list to join multiple menus: `menu: ("main", (name: "footer", weight: 5))`.
- A `parent` URL not found in the menu is a build error pointing to the line and listing available URLs.
- If the page is also listed manually in `site.toml`, it is not duplicated: the manual entry wins and a warning is emitted.
- Unpublished pages (drafts, future-dated pages) are omitted from menus.

To render a menu inside a Typst page, see [`menu("main")`](#menus-menu).

## Drafts and Future-Dated Posts

- Pages with `draft: true` are not published.
- Pages with a future `date` are not published until that date. Date-only values count as published throughout that day. The site must be rebuilt on or after that date; publishing does not happen automatically.
- `typeset dev` shows both (via `[env.development]` generated by `typeset create`). `typeset build --drafts --future` includes them too.
- A published page linking to a draft is a build error, preventing broken links in production.

## Links

```typst
#link("https://typst.app")[Typst]           // external site
#link("/about/")[about page]                // internal: starts with /
#link(<intro>)[back to intro]               // label on the same page
```

- Links starting with `/` are site-relative. If the site is deployed under a subpath (`https://example.com/blog/`), the prefix is added automatically.
- Every internal link is verified during the build; linking to a missing page or file fails with `broken link`. Check external links with `typeset check --external`.
- Linking to another page **by its source file** is the safest approach because it keeps working even if the slug changes (see `page-link` below).

Headings receive automatic `id` attributes: `= Getting Started` → `#getting-started`. Giving a heading a Typst label (`= Getting Started <intro>`) uses the label as its `id`.

## Images

```typst
#figure(
  image("landscape.jpg", alt: "Mountains at sunset"),
  caption: [Morning in Cappadocia.],
)
```

- Images can sit right next to the page (`content/posts/landscape.jpg`); they are published relative to the page's directory (`/posts/landscape.jpg`).
- **Always provide `alt` text** for screen readers and search engines. Omitting it emits a warning. Use `alt: ""` for decorative images.
- Responsive sizes (`[images] widths`) and AVIF variants are generated automatically for JPEG and PNG images. Browsers pick the best size; the original file is published as well.
- EXIF GPS and camera metadata are stripped from resized variants. The original file is copied as-is; strip sensitive metadata before committing if needed.
- Typst layout widths like `width: 50%` do not carry over to HTML; images scale to the page layout.
- **PDF images:** `image("diagram.pdf")` converts the first page (or the page selected with `page: 2`) to SVG and publishes it as an `<img>`; the PDF file itself is not published. In the page's PDF version, the PDF is embedded directly. Raw pixel buffers (`format: (encoding: "rgb8", ...)`) are published as PNG.

## Typst Elements in HTML

| Typst | In HTML |
|---|---|
| `= Heading` | section heading (`<h2>`; the page title is `<h1>`) |
| `*bold*`, `_italic_` | `<strong>`, `<em>` |
| `#text(...)`: weight, style, fill, size, font, lang | bold `<b>`, italic `<i>`; color, size (in `em` relative to the theme), font, and other weights via `style`; foreign language via `lang`. Typst's own defaults (such as heading sizes) are not carried over—the theme controls them. A top-level `#set text(...)` affects all body text; use theme CSS for the site's default font. Fonts missing on a visitor's device fall back to browser fonts. Inline colors stay identical in light and dark modes |
| `- bullet`, `+ numbered`, `/ Term: desc` | lists; custom `numbering` (`a)`, `I.`, `1.a.`) and `marker` (`→`) match Typst, while default `1.` and `•` come from the theme |
| `#table(...)` | table; `table.header` becomes `<thead>` |
| `#figure(...)` | figure and caption, numbered by Typst |
| `#footnote[...]` | footnote collected at the bottom of the page with backlinks |
| `#quote(block: true, attribution: [...])[...]` | blockquote with attribution |
| `#outline()` | table of contents |
| `#bibliography("refs.bib")`, `@key` | bibliography and citations using Typst's citation styles |
| `#align(center)[...]`, `#set align(...)`, `#set par(justify: true)`, table `align` | horizontal alignment (`text-align`); vertical alignment is not carried over |
| `#grid(...)`, `#columns(...)` | grid and multi-column layout (styled by the theme; single column on small screens) |
| `#line(length: 100%)` | horizontal rule (`<hr>`) |
| `$ ... $` (math) | MathML (or SVG with `[build] math = "svg"`); equations using `cancel` fall back to SVG |
| `#block(fill: ..., inset: ..., stroke: ...)`, `#box(...)`, `#pad(...)` | background, border, radius, padding, and dimensions via `style` |
| `#stack(dir: ltr, ...)` | horizontal or vertical stack (remains live text) |
| drawings (`rect`, `circle`, `curve`, packages like CeTZ) | SVG |
| `#pagebreak()` | ignored (web pages have no page breaks) |

Any element without a direct HTML mapping is rendered as SVG with a warning.

### Code

````typst
```rust
fn main() {
    println!("Hello");
}
```
````

Code blocks are syntax-highlighted by language using CSS classes styled by the theme (light and dark modes). Omitted or unknown languages render as plain code. Inline code uses backticks: `` `typeset build` ``.

### Math

```typst
Pythagoras: $a^2 + b^2 = c^2$.

$ integral_0^1 x^2 dif x = 1/3 $ <integral>
```

Inline equations sit on the text baseline; display equations are centered with equation numbers aligned on the right.

- **MathML (default):** equations render natively in the browser: selectable, copyable, scaling with font size, and accessible to screen readers. Pages with math load Typst's math font (New Computer Modern Math, under `/assets/typeset/`, ~660 KB, cached once). Pages without math do not load it.
- **Formatted text in math:** `#strong[...]`, `#emph[...]`, `#text(fill: ...)[...]`, `#underline`, `#strike`, `#highlight`, `#smallcaps`, `#link(...)`, `#box[...]`, and inline shapes are preserved inside MathML. `frac(1, 2, style: "skewed")` renders as 1⁄2. Font family and size overrides inside math are not carried over.
- **SVG fallback:** any equation containing a construct without a MathML equivalent (`cancel`) renders as SVG while the rest of the page stays MathML.
- **All SVG:** set `[build] math = "svg"` in `site.toml`. No math font is downloaded, but equations are not selectable text.
- **Alt text:** `#math.equation(alt: "...")` supplies the spoken description for screen readers. For SVG equations without `alt`, plain text is extracted automatically.
- **Theme font override:** set `math { font-family: ... }` in your theme CSS; `typeset`'s base rules yield to theme styles.

## Typst Packages

```typst
#import "@preview/cetz:0.4.2": canvas, draw
```

- Typst Universe packages are downloaded on first use and cached locally.
- Your own `@local` Typst packages work as usual.
- For offline builds (Docker, CI), bundle packages into the site with `typeset vendor` ([Deployment](deploy.md#offline-builds-typeset-vendor)).

## `@typeset/web`: Accessing Site Data from Pages

`typeset` provides a built-in Typst package named `@typeset/web` to every page:

```typst
#import "@typeset/web:0.1.0": site, page, pages, group-by, collection, terms, menu, page-link, class, raw-html, as-svg, script, data, data-file, item, island
```

### Site Data

| Export | Returns |
|---|---|
| `site` | From `site.toml`: `title`, `author`, `base_url`, `default_lang`, `languages`, `menus`, `extra`, `taxonomies`, `theme` (`name`, `version`, `options`, or `none` if no theme) |
| `page()` | Current page metadata and [relationships](#related-pages-and-relationships) |
| `pages()` | All pages sorted by URL; supports [query filtering](#queries-pages-and-group-by) |
| `group-by(list, "year")` | Groups pages by year, month, taxonomy, field, or function |
| `menu("main")` | [Menu](#menus-menu) combining `site.toml` entries and pages that opted in |
| `collection("posts")` | Sorted pages of a collection in the current page's language |
| `terms("tags")` | Terms of a taxonomy: `name`, `slug`, `url`, `pages` |

Each page record provides: `path` (source file), `url`, `lang`, `title`, `date`, `updated`, `summary`, `draft`, `noindex`, `weight`, `reading_time`, `translation_key`, `translations` (`lang`, `url`, `title`), `authors`, `terms` (`terms.tags`), `term_links` (`name`, `slug`, `url`), and `frontmatter` (including custom fields).

Latest three posts on the home page:

```typst
#import "@typeset/web:0.1.0": pages, page-link

#for post in pages(collection: "posts", limit: 3) [
  - #page-link(post.path)[#post.title] (#post.date.display("[day].[month].[year]"))
]
```

- Frontmatter itself cannot read site data (e.g., `title: site.title` is not allowed).

### Queries: `pages` and `group-by`

`pages()` filters, sorts, and slices site pages:

```typst
#pages(collection: "posts", limit: 5)                      // first five posts in the collection
#pages(taxonomy: "tags", term: "typst", sort: "title")     // posts tagged typst, sorted by title
#pages(where: p => "typst" in p.terms.tags and p.date != none, sort: "-date")
```

| Parameter | Behavior |
|---|---|
| `collection` | Only pages in this collection, in collection order |
| `taxonomy`, `term` | Only pages with this term, newest first (`term` matches display name or slug). `taxonomy` alone matches pages having any term in that taxonomy |
| `lang` | `"en"` or `none` for all languages. Defaults to the current page's language when `collection` or `taxonomy` is set, or all languages otherwise |
| `where` | Predicate function taking a page and returning `true`/`false` |
| `sort` | Field name or array of field names: `"-date"` (newest first), `("weight", "title")`. Checks top-level page fields, then `frontmatter`. Text follows the alphabet of `lang`, or of the current page's language if not given. Missing values sort last; ties break by source path |
| `limit`, `offset` | Maximum number of pages and how many leading pages to skip |

Specifying a nonexistent collection, taxonomy, or a `sort` field absent from every page is an error.

`group-by` groups a list of pages—for instance, an archive by year:

```typst
#import "@typeset/web:0.1.0": pages, group-by, page-link

#for year in group-by(pages(collection: "posts", sort: "-date"), "year") [
  == #year.name
  #for post in year.pages [
    - #page-link(post.path)[#post.title]
  ]
]
```

- Key: `"year"`, `"month"`, a taxonomy name (`"tags"`), a field name (`"lang"`, or a frontmatter field like `"level"`), or a function (`p => p.title.first()`).
- Each group exposes `name` (`2026`, `"2026-12"`, term name, or field value), `date` (first day of the year/month), `url` (term page URL), and `pages`.
- Groups follow the order of their first page (taxonomy groups sort by name). Pages with no value go into a trailing group whose `name` is `none`. Pages with multiple tags appear under each tag.

### Menus: `menu`

`menu("main")` returns the items of a menu—both entries from `site.toml` and [pages that added themselves](#adding-a-page-to-a-menu), in order:

```typst
#import "@typeset/web:0.1.0": menu

#for item in menu("main") [
  - #link(item.url)[#item.title] #if item.active [(here)]
]
```

Each item has `title`, `url`, `children`, `current` (this exact page), and `active` (this page or an ancestor of it). Pass a language with `menu("main", lang: "tr")`. `site.menus` contains only the raw `site.toml` entries.

### Data Files: `data-file`

Keep structured data like team rosters, pricing tables, or catalogs in `data/` rather than duplicating it inside pages; pages, templates, and TypeScript scripts read the same file by name:

```toml
# data/team.toml
[[members]]
name = "Ada Lovelace"
role = "Editor"
joined = 2024-03-01
```

```typst
#import "@typeset/web:0.1.0": data-file

#for member in data-file("team").members [
  - #member.name (#member.role), since #member.joined.year()
]
```

- **Name** is the path inside `data/` without extension: `data/team.toml` → `"team"`, `data/org/units.yaml` → `"org/units"`.
- **Formats:** `.toml`, `.json`, `.yaml` (`.yml`), and `.csv`. Other files in `data/` are ignored.
- **CSV:** the first row provides column names; each subsequent row becomes a dictionary (`#for row in data-file("prices") [#row.product: #row.price]`). Without a [schema](#data-file-schemas), all CSV values are strings; convert with `int(row.qty)` / `float(row.price)` or add a schema.
- **Dates:** TOML dates become Typst `datetime` values (supporting `.display()`); in templates and scripts they are ISO strings like `"2024-03-01"`.
- **Themes:** themes can ship files in `themes/<name>/data/`. A site file with the same logical name replaces the theme's file completely (even if the extension differs).
- Two files in the same directory cannot share a logical name (`team.toml` and `team.json`), nor can a file and a subdirectory (`team.toml` and `team/a.toml`).
- **Schemas:** `data/team.schema.toml` validates fields, coerces types, and provides defaults ([Data file schemas](#data-file-schemas)).
- **One page per record:** see [Pages from data](#pages-from-data-_from_datatoml).
- A malformed data file fails the build even if no page reads it (`data/team.toml:4:8: …`). Reading a missing name fails at the `data-file` line and lists available names.
- Changing a data file rebuilds only the pages that read it.

In templates read [`data.team`](templates.md#data-files-data); in TypeScript use [`import team from "typeset/data/team"`](scripts.md#data-files-typesetdata). To fetch fresh data from an API during each build, see [Build hooks](extending.md#build-hooks).

`data-file` and `data` (below) serve different roles: `data-file` reads a file from `data/`, whereas `data` passes a value from a page to a TypeScript script.

### Cross-Page Links: `page-link`

```typst
#page-link("first-post.typ")[First post]           // sibling page
#page-link("../about.typ")[About]                  // parent directory
#page-link("/content/about.typ")[About]            // relative to site root
#page-link("first-post.typ#intro")[Introduction]   // heading anchor on target page
```

`page-link` targets the source file and resolves the final URL (including `slug` and `base_url` subpath). Linking to a missing or draft page is a build error.

### HTML Markers

```typst
#class("callout")[This is a callout box.]       // <div class="callout">…</div>
#class("badge", inline: true)[new]              // <span class="badge">new</span>
#raw-html("<iframe src=\"https://...\"></iframe>")
#as-svg(alt: "Flowchart")[#diagram]             // force SVG rendering
```

- `class`: wraps content in a `<div>` or `<span>` for styling in theme CSS.
- `raw-html`: emits raw HTML **without sanitization**; use only with trusted markup.
- `as-svg`: renders any Typst content as an SVG image exactly as Typst lays it out.

When compiled to PDF, these markers render only their inner content (`raw-html` HTML is omitted).

### Scripts and Data: `script` and `data`

If a script is needed only on certain pages (a chart, an interactive map), attach it from the page rather than the global template, and pass Typst values directly to it:

```typst
#import "@typeset/web:0.1.0": script, data

#data("chart", (title: "Sales", values: (3, 1, 4)))
#script("js/chart.ts")
```

The script reads the value via `import { data } from "typeset"`. See [TypeScript scripts](scripts.md#in-pages-script-and-data).

### Interactive Islands: `island`

Embeds an interactive component in a page; the body serves as fallback content until the script hydrates (and permanently in PDFs and feeds):

```typst
#import "@typeset/web:0.1.0": island

#island("islands/quiz.tsx", props: (level: 2), load: "visible")[Loading quiz…]
```

See [Interactive islands](islands.md).

### Typst's `html` Module

Typst's built-in `html` module is also supported for writing HTML elements directly:

```typst
#html.elem("article", attrs: (class: "card"))[Card *body*.]
#html.details[#html.summary[More] Hidden text.]
Shortcut: #html.elem("kbd")[Ctrl] + #html.elem("kbd")[C]
#html.frame[#diagram]                              // like as-svg
```

- Bodies are normal Typst content: headings, lists, and links work inside them.
- Like `raw-html`, markup is not sanitized, but must be structurally valid: void elements like `<br>` cannot have a body, and `<script>`/`<style>` bodies must be plain text or raw blocks.
- `<html>`, `<head>`, and `<body>` belong to templates; customize `<head>` in [templates.md](templates.md).
- Inline `<script>` and `<style>` tags are blocked by the default `Content-Security-Policy` headers ([deploy.md](deploy.md)); put scripts in `assets/` with `script()`, pass data with `data()`, and keep styles in theme CSS.
- In PDF output and inside equations, only the inner content appears (`<details>` renders expanded).

## Multilingual Sites

`site.toml`:

```toml
default_lang = "en"
languages = ["en", "tr"]
```

- Default-language pages live at the root; other languages live in their own subdirectory: `content/tr/hakkinda.typ` → `/tr/hakkinda/`.
- Language can also be indicated by filename suffix: `content/about.tr.typ`.
- **Linking translations:**
  - Pages with matching paths link automatically: `content/install.typ` and `content/tr/install.typ` (or `content/install.tr.typ`).
  - When filenames differ (`about.typ` and `tr/hakkinda.typ`), give both the same `translation_key: "about"`. Two pages in the same language cannot share a key.
  - Collection listing pages link the same way via `translation_key` in `index.typ`. Collections with the same name, taxonomy index pages, and matching terms link automatically.
  - `hreflang` links are written into `<head>` and `sitemap.xml`; the `default` theme shows links to other languages at the bottom of the page.
- **Typst knows the page's language:** quotation marks and typography follow the page's language automatically without `#set text(lang: …)`.
- **Collections, taxonomies, and feeds are per language:** `/tr/yazilar/atom.xml`, `/tr/tags/`.
- **Per-language site title and menus** go under `[lang.tr]` in `site.toml` ([Configuration](configuration.md#language-specific-settings-langlang)).
- **UI strings** ("Next", "Table of contents", month names) come from `i18n/<lang>.toml` ([Templates](templates.md#interface-strings-i18n)).

## 404 Page and Redirects

- `content/404.typ` is the site's "page not found" page (`/404.html`). Other languages use `content/tr/404.typ` → `/tr/404.html`. If omitted, a clean 404 page is generated for every language.
- When a page moves, list old paths in `aliases`: `aliases: ("/old/post/",)`. Old URLs redirect to the new URL—serving real HTTP 301 redirects in Docker and Caddy deployments.
