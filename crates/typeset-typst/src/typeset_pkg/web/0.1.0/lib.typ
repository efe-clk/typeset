// Built into typeset. Marks work through reserved labels that the HTML converter
// recognizes; in paged output (PDF) they have no effect beyond their content.

// Wraps `body` in an element with the given CSS classes: `<div>`, or
// `<span>` with `inline: true`. Several classes are separated by spaces.
#let class(name, body, inline: false) = {
  assert(
    type(name) == str and name.trim() != "",
    message: "class: the class name must be a non-empty string",
  )
  let wrapped = if inline { box(body) } else { block(body) }
  [#wrapped#label("typeset-class:" + name.trim())]
}

// Puts `code` into the page as HTML, unchecked and unescaped. Between
// blocks by default; with `inline: true`, inside a line of text.
#let raw-html(code, inline: false) = {
  assert(type(code) == str, message: "raw-html: the HTML must be a string")
  let wrapped = if inline { box(metadata(code)) } else { block(metadata(code)) }
  [#wrapped<typeset-raw-html>]
}

// Shows `body` as an SVG image, laid out exactly like in the PDF. Between
// blocks by default; with `inline: true`, inside a line of text. `alt` is
// the text alternative for screen readers; without it, the body's text is
// used.
#let as-svg(body, inline: false, alt: none) = {
  assert(alt == none or type(alt) == str, message: "as-svg: alt must be a string")
  let wrapped = if inline { box(body) } else { block(body) }
  [#wrapped#label(if alt == none { "typeset-svg" } else { "typeset-svg:" + alt })]
}

// Adds a TypeScript file of the assets (`"js/chart.ts"`) to this page only:
// typeset writes its `<script type="module">`, and the parts it needs, here.
#let script(path) = {
  assert(
    type(path) == str and (path.ends-with(".ts") or path.ends-with(".tsx")),
    message: "script: expected the path of a TypeScript file in the assets, like \"js/chart.ts\"",
  )
  [#block(metadata(path))<typeset-script>]
}

// Gives `value` to the page's scripts, as JSON: a script reads it with
// `import { data } from "typeset"` and `data("<name>")`. Strings, numbers,
// booleans, none, arrays and dictionaries; content becomes plain text and a
// datetime ISO 8601 text, as in the frontmatter.
#let data(name, value) = {
  assert(
    type(name) == str and name.match(regex("^[A-Za-z0-9_-]+$")) != none,
    message: "data: the name must be letters, digits, `-` and `_`, like \"chart\"",
  )
  [#block(metadata((name: name, value: value)))<typeset-data>]
}

// An interactive part of the page: `island("islands/counter.tsx", props:
// (start: 3))[…]`. The TypeScript file of the assets is loaded in the browser
// and given the element and `props` (as JSON, like `data()`'s value). Until
// then, and without scripts (feeds, PDF), the body is what readers see.
// `load` says when: `"load"` (the default), `"idle"`, `"visible"`,
// `"media(<query>)"`, `"interaction"` or `"manual"`; `margin` (`"200px"`) makes
// `"visible"` earlier, `timeout` (milliseconds) ends `"idle"`. The element is a `<div>`,
// a `<span>` with `inline: true`, or `tag`, with `id` and `class`.
#let island(
  ..args,
  props: (:),
  load: auto,
  margin: none,
  timeout: none,
  inline: false,
  id: none,
  class: none,
  tag: auto,
) = {
  // `args` (the script, the body) knows where the call is, for messages.
  let mark = metadata((
    args: args,
    props: props,
    load: load,
    margin: margin,
    timeout: timeout,
    id: id,
    class: class,
    tag: tag,
  ))
  let body = args.pos().at(1, default: none)
  let wrapped = if inline { box(mark + body) } else { block(mark + body) }
  [#wrapped<typeset-island>]
}

// ---------------------------------------------------------------------------
// Site data. typeset provides it as JSON files of this package; when a page is
// compiled on its own (`typeset util render`) they are empty.

// An ISO 8601 date (`2026-12-01`, `2026-12-01T09:30:00`) as a datetime.
#let _datetime(text) = {
  if text == none { return none }
  let (date, time) = if text.contains("T") { text.split("T") } else { (text, none) }
  let (year, month, day) = date.split("-").map(int)
  if time == none {
    datetime(year: year, month: month, day: day)
  } else {
    let (hour, minute, second) = time.split(":").map(int)
    datetime(year: year, month: month, day: day, hour: hour, minute: minute, second: second)
  }
}

// A page of the index, with `date` and `updated` as datetimes.
#let _page(entry) = {
  if "date" in entry { entry.date = _datetime(entry.date) }
  if "updated" in entry { entry.updated = _datetime(entry.updated) }
  entry
}

// The site settings from `site.toml`: `title`, `base_url`, `default_lang`,
// `languages`, `menus`, `taxonomies` (their names), `extra`.
#let site = json("data/site.json")

// The current page, with the same fields as the items of `pages()`.
// Calling this compiles the page a second time, once all URLs are known.
#let page() = _page(json("data/page.json"))

// All pages of the site, in URL order: `path`, `url`, `lang`, `title`,
// `date`, `updated`, `summary`, `draft`, `weight`, `translation_key`,
// `terms` (per taxonomy) and `frontmatter`. Calling this compiles the page a
// second time, once all pages are known.
#let pages() = json("data/index.json").pages.map(_page)

// The contents of a data file of the site (`data/team.toml`) or its theme,
// by its path below `data/` without the extension: `data-file("team")`,
// `data-file("org/units")`. TOML, JSON and YAML as Typst's own functions
// give them; a CSV file as an array with a dictionary per row, by the names
// in its first row.
#let data-file(name) = {
  assert(
    type(name) == str and name != "",
    message: "data-file: expected the name of a file in `data/`, like \"team\"",
  )
  let files = json("data/files.json")
  let stem = name.replace(regex("\\.(toml|json|ya?ml|csv)$"), "")
  assert(
    name in files,
    message: "data-file: there is no data file `" + name + "`; "
      + if stem != name and stem in files { "write its name without the extension: `" + stem + "`" }
      else if files.len() == 0 { "the site has none (they are in `data/`, like `data/team.toml`)" }
      else { "data files: " + files.keys().join(", ") },
  )
  let format = files.at(name)
  let path = "data/files/" + name + "." + format
  if format == "toml" { toml(path) }
  else if format == "json" { json(path) }
  else if format == "csv" { csv(path, row-type: dictionary) }
  else { yaml(path) }
}

// The item the current page is made from, on a page made from data: a
// dictionary with the item's fields, as `data-file()` gives them. The page is
// the template of a `_from_data.toml`.
#let item() = {
  let item = json("data/item.json")
  assert(
    item != none,
    message: "item: this page is not made from data; only the template of a `_from_data.toml` has an item",
  )
  item
}

// A link to another page, by its source file: relative to the current page
// (`"first.typ"`, `"../about.typ"`) or to the site root
// (`"/content/news/first.typ"`), optionally with a `#fragment`. typeset turns it
// into the page's URL and reports links to pages that do not exist. Without
// a body, the target page's title is not known here, so the path is shown.
#let page-link(path, ..body) = {
  assert(type(path) == str and path != "", message: "page-link: the path must be a non-empty string")
  let body = body.pos()
  assert(body.len() <= 1, message: "page-link: expected the path and at most one body")
  link("typeset-page:" + path, if body.len() == 1 { body.first() } else { path })
}

// The pages of a collection (a folder with `_collection.toml`), sorted as
// the collection says, in the current page's language unless `lang` is
// given. `name` is the folder below `content/` as it appears in URLs:
// `"news"`, `"blog/notes"`. Like `pages()`, calling this compiles the page a
// second time.
#let collection(name, lang: auto) = {
  let index = json("data/index.json")
  let collections = index.at("collections", default: (:))
  assert(
    name in collections,
    message: "collection: there is no collection `" + name + "`; collections: "
      + if collections.len() == 0 { "none" } else { collections.keys().join(", ") },
  )
  let lang = if lang == auto { json("data/page.json").at("lang", default: none) } else { lang }
  collections.at(name).at(lang, default: ()).map(i => _page(index.pages.at(i)))
}

// The terms of a taxonomy (`"tags"`, `"categories"`, ...), ordered by slug,
// in the current page's language unless `lang` is given. Each term has
// `name`, `slug`, `url` and `pages` (newest first, like `pages()` items).
// Like `pages()`, calling this compiles the page a second time.
#let terms(taxonomy, lang: auto) = {
  let names = site.at("taxonomies", default: ())
  assert(
    taxonomy in names,
    message: "terms: there is no taxonomy `" + taxonomy + "`; taxonomies: "
      + if names.len() == 0 { "none" } else { names.join(", ") },
  )
  let index = json("data/index.json")
  let lang = if lang == auto { json("data/page.json").at("lang", default: none) } else { lang }
  let languages = index.at("taxonomies", default: (:)).at(taxonomy, default: (:))
  languages.at(lang, default: ()).map(term => {
    term.pages = term.pages.map(i => _page(index.pages.at(i)))
    term
  })
}

// ---------------------------------------------------------------------------
// PDF versions of pages (`[build] pdf`).

// The built-in layout of a page's PDF: A4, the page's title, date and
// summary above its content, the site's title and page numbers around it.
// A site's `templates/pdf.typ` defines `template(body)`; it can start from
// this one: `#let template(body) = typeset.pdf-template(body)`.
#let pdf-template(body) = {
  let data = page()
  let title = data.at("title", default: none)
  let date = data.at("date", default: none)
  let summary = data.at("summary", default: none)
  let lang = data.at("lang", default: "en")
  let site-title = site.at("title", default: none)
  let muted = rgb("#55575c")

  set std.page(
    paper: "a4",
    margin: (x: 2.5cm, top: 2.5cm, bottom: 2.2cm),
    header: context if here().page() > 1 {
      set text(size: 8.5pt, fill: muted)
      site-title
      h(1fr)
      title
    },
    footer: context {
      set text(size: 8.5pt, fill: muted)
      h(1fr)
      counter(std.page).display("1")
      h(1fr)
    },
  )
  set text(size: 11pt)
  set par(justify: true)
  show link: set text(fill: rgb("#2f5d8a"))

  if title != none {
    block(below: 0.8em, text(size: 22pt, weight: "bold", hyphenate: false, title))
  }
  let details = ()
  if date != none {
    details.push(date.display(if lang.starts-with("tr") { "[day].[month].[year]" } else { "[year]-[month]-[day]" }))
  }
  if site-title != none { details.push(site-title) }
  if details.len() > 0 {
    block(below: 1em, text(size: 9.5pt, fill: muted, details.join(" · ")))
  }
  if summary != none and summary != title {
    block(below: 1.2em, text(style: "italic", summary))
  }
  if title != none or details.len() > 0 {
    line(length: 100%, stroke: 0.5pt + muted.lighten(50%))
    v(0.6em)
  }
  body
}
