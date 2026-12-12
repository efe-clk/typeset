#metadata((
  title: "Content & Data",
  summary: "Pages, frontmatter, collections, schemas, data files, queries, menus, and math.",
  weight: 20,
  translation_key: "content",
))<frontmatter>

#import "@typeset/web:0.1.0": page-link
#import "@typeset/theme:0.1.0": note

= Pages and Frontmatter

Every `.typ` file under `content/` becomes a clean URL (`content/guide/content.typ` → `/guide/content/`). Attach metadata with a single `<frontmatter>` block:

```typst
#metadata((
  title: "My Post",
  date: datetime(year: 2026, month: 12, day: 1),
  summary: "A concise description for listings and SEO.",
  tags: ("typst", "web"),
))<frontmatter>
```

= Collections and Schemas

Drop a `_collection.toml` file into a folder to sort, paginate, and optionally generate Atom, RSS, and JSON feeds. Add a `[schema]` table to validate frontmatter fields with line-accurate errors:

```toml
title = "Posts"
sort_by = "date"
feed = true

[schema]
strict = true
title = { type = "string", required = true, max = 70 }
date = { type = "date", required = true }
level = { type = "enum", values = ["intro", "advanced"], default = "intro" }
```

= Data Files and Generated Pages

Place structured data (`.toml`, `.json`, `.yaml`, `.csv`) inside `data/` and read it uniformly from Typst (`data-file("team")`), templates (`data.team`), and TypeScript (`import team from "typeset/data/team"`).

To generate one page per record automatically, pair `_from_data.toml` with `_item.typ` inside any content directory.

= Queries and Menus

Query site pages directly from Typst or MiniJinja templates using `pages(...)` and `group-by(...)`:

```typst
#import "@typeset/web:0.1.0": pages, page-link

#for post in pages(collection: "posts", sort: "-date", limit: 5) [
  - #page-link(post.path)[#post.title]
]
```

Pages can also register themselves into navigation menus via `menu: "main"` or `menu: (name: "main", weight: 10, parent: "/guide/")`.

= Math and Typography

Typeset renders Typst equations natively as accessible MathML by default (with automatic SVG fallback when needed). Inline math like $E = m c^2$ sits cleanly on the baseline, and display equations stay centered:

$ integral_0^1 x^2 dif x = 1/3 $

#note[
  Pages without equations never download the bundled math font. Switch to `[build] math = "svg"` in #page-link("../reference/configuration.typ")[Configuration] if you prefer SVG equations.
]
