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

// The current page, with the same fields as the items of `pages()`, and
// `word_count` and the pages that belong with it: `related`, `previous` and
// `next` (in its collection), `backlinks`, and `series` (`name`, `url`,
// `position`, `total`, `pages`, `previous`, `next`). Calling this compiles
// the page a second time, once all URLs are known; so in the page itself
// `word_count` and `reading_time` are `none`, but not in `pdf.typ` and
// `og.typ`.
#let page() = {
  let _around(entry) = {
    for side in ("previous", "next") {
      if entry.at(side, default: none) != none { entry.at(side) = _page(entry.at(side)) }
    }
    entry
  }
  let data = _around(_page(json("data/page.json")))
  for list in ("related", "backlinks") {
    if list in data { data.at(list) = data.at(list).map(_page) }
  }
  if data.at("series", default: none) != none {
    data.series = _around(data.series)
    data.series.pages = data.series.pages.map(_page)
  }
  data
}

// What `index` has in `all` by `name`, or an error with the names there are.
#let _named(caller, all, one, many, name) = {
  assert(
    name in all,
    message: caller + ": there is no " + one + " `" + name + "`; " + many + ": "
      + if all.len() == 0 { "none" } else { all.keys().join(", ") },
  )
  all.at(name)
}

// A field of a page: its own (`date`), else of its frontmatter (`level`).
#let _has(page, name) = name in page or name in page.at("frontmatter", default: (:))
#let _field(page, name) = {
  if name in page { page.at(name) } else { page.at("frontmatter", default: (:)).at(name, default: none) }
}

// The pages of the site: `path`, `url`, `lang`, `title`, `date`, `updated`,
// `summary`, `draft`, `weight`, `reading_time` (minutes), `translation_key`,
// `terms` (per taxonomy) and `frontmatter`. Calling this compiles the page a
// second time, once all pages are known.
//
// Without arguments all of them, in URL order. `collection`: those of a
// collection, in its order; `taxonomy`: those with a term of it, or with
// `term` (its name or slug), newest first. These two are about the current
// page's language unless `lang` is given (`none`: every language). `where`
// is a function that says which pages to keep; `sort` a field or an array of
// fields, with `-` in front for descending (`"-date"`, `("weight", "title")`;
// pages without the field come last, ties are in path order). Text is in the
// alphabetical order of `lang`, else of the page's language, and its case
// does not count. `offset` pages are left out, then at most `limit` are given.
#let pages(
  collection: none,
  lang: auto,
  taxonomy: none,
  term: none,
  where: none,
  sort: none,
  limit: none,
  offset: 0,
) = {
  assert(
    term == none or taxonomy != none,
    message: "pages: `term` needs its `taxonomy`, like `taxonomy: \"tags\", term: \"rust\"`",
  )
  assert(
    where == none or type(where) == function,
    message: "pages: `where` must be a function, like `p => p.draft`",
  )
  assert(
    (limit == none or (type(limit) == int and limit >= 0)) and type(offset) == int and offset >= 0,
    message: "pages: `limit` and `offset` must be whole numbers, 0 or more",
  )
  let index = json("data/index.json")
  let all = index.pages
  let own-lang = json("data/page.json").at("lang", default: none)
  let lang = if lang != auto { lang }
    else if collection == none and taxonomy == none { none }
    else { own-lang }
  assert(
    lang == none or lang in site.at("languages", default: (lang,)),
    message: "pages: there is no language `" + repr(lang) + "`; languages: "
      + site.at("languages", default: ()).join(", "),
  )
  let in-lang(languages) = {
    if lang != none { return languages.at(lang, default: ()) }
    languages.values().flatten()
  }

  // The positions of the pages in `all`.
  let tagged = if taxonomy != none {
    let names = site.at("taxonomies", default: ())
    assert(
      taxonomy in names,
      message: "pages: there is no taxonomy `" + taxonomy + "`; taxonomies: "
        + if names.len() == 0 { "none" } else { names.join(", ") },
    )
    let terms = in-lang(index.at("taxonomies", default: (:)).at(taxonomy, default: (:)))
    if term == none {
      terms.map(t => t.pages).flatten().dedup().sorted()
    } else {
      terms.filter(t => term in (t.name, t.slug)).map(t => t.pages).flatten()
    }
  }
  let found = if collection != none {
    let groups = _named("pages", index.at("collections", default: (:)), "collection", "collections", collection)
    let members = in-lang(groups)
    if tagged == none { members } else {
      let wanted = (:)
      for i in tagged { wanted.insert(str(i), true) }
      members.filter(i => str(i) in wanted)
    }
  } else if tagged != none { tagged } else { range(all.len()) }
  let found = found.map(i => all.at(i))
  if collection == none and taxonomy == none and lang != none {
    found = found.filter(p => p.lang == lang)
  }

  // Sorted as JSON: dates are ISO text there, with and without a time.
  if sort != none {
    let keys = if type(sort) == str { (sort,) } else { sort }
    assert(
      type(keys) == array and keys.all(key => type(key) == str),
      message: "pages: `sort` must be a field or an array of them, like `\"-date\"` or `(\"weight\", \"title\")`",
    )
    found = found.sorted(key: p => p.path)
    let order-of = (lang, own-lang, site.at("default_lang", default: "")).find(l => l != none)
    for key in keys.rev() {
      let down = key.starts-with("-")
      let name = if down { key.slice(1) } else { key }
      assert(
        not index.at("complete", default: false) or all.len() == 0 or all.any(p => _has(p, name)),
        message: "pages: no page has a field `" + name + "` to sort by",
      )
      // `typeset-sort-key` is typeset's own (`collation.rs`).
      let value(p) = {
        let value = _field(p, name)
        if type(value) == str { typeset-sort-key(value, order-of) } else { value }
      }
      let some = found.filter(p => _field(p, name) != none)
      // Sorting is stable: turned around twice, ties keep their order.
      some = if down { some.rev().sorted(key: value).rev() } else { some.sorted(key: value) }
      found = some + found.filter(p => _field(p, name) == none)
    }
  }
  let cut(found) = {
    let start = calc.min(offset, found.len())
    let end = if limit == none { found.len() } else { calc.min(start + limit, found.len()) }
    found.slice(start, end)
  }
  if where == none { cut(found).map(_page) } else { cut(found.map(_page).filter(where)) }
}

// Groups of pages, for an archive: `group-by(pages(sort: "-date"), "year")`.
// `by` is `"year"` or `"month"` (of the date), a taxonomy (`"tags"`), a field
// (`"lang"`, or one of the frontmatter) or a function. Each group has `name`
// (`2026`, `"2026-12"`, the term, the value), `date` (the first day of the
// year or month), `url` (the term's page) and `pages`.
//
// Groups are in the order of their first page, those of a taxonomy by slug;
// pages without the value are the last group, with the name `none`. A page is
// in the group of each of its terms, or of each value of an array.
#let group-by(pages, by) = {
  assert(type(pages) == array, message: "group-by: expected an array of pages, like `pages()`")
  let dated = by in ("year", "month")
  let taxonomy = type(by) == str and not dated and by in site.at("taxonomies", default: ())
  assert(
    type(by) in (str, function),
    message: "group-by: expected \"year\", \"month\", a taxonomy, a field or a function",
  )
  // The groups a page is in: (key, name, date, url).
  let groups-of(page) = {
    if dated {
      let date = page.at("date", default: none)
      if date == none { return () }
      let month = if by == "year" { 1 } else { date.month() }
      let name = if by == "year" { date.year() } else { date.display("[year]-[month]") }
      return ((repr(name), name, datetime(year: date.year(), month: month, day: 1), none),)
    }
    if taxonomy {
      return page.term_links.at(by, default: ()).map(link => (link.slug, link.name, none, link.url))
    }
    let value = if type(by) == function { by(page) } else { _field(page, by) }
    let values = if value == none { () } else if type(value) == array { value } else { (value,) }
    values.map(value => (repr(value), value, none, none))
  }
  let found = (:)
  let rest = ()
  for page in pages {
    let own = groups-of(page).dedup(key: group => group.first())
    if own.len() == 0 { rest.push(page) }
    for (key, name, date, url) in own {
      if key not in found { found.insert(key, (name: name, date: date, url: url, pages: ())) }
      found.at(key).pages.push(page)
    }
  }
  assert(
    dated or taxonomy or type(by) == function or pages.len() == 0
      or not json("data/index.json").at("complete", default: false)
      or pages.any(p => _has(p, by)),
    message: "group-by: no page has a field `" + repr(by) + "`; expected \"year\", \"month\", a taxonomy, a field or a function",
  )
  let groups = if taxonomy { found.keys().sorted().map(key => found.at(key)) } else { found.values() }
  if rest.len() > 0 { groups.push((name: none, date: none, url: none, pages: rest)) }
  groups
}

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
  let languages = _named("collection", index.at("collections", default: (:)), "collection", "collections", name)
  let lang = if lang == auto { json("data/page.json").at("lang", default: none) } else { lang }
  languages.at(lang, default: ()).map(i => _page(index.pages.at(i)))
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

// A menu (`"main"`): the items of `site.toml` together with the pages that
// put themselves into it with `menu` in their frontmatter, in order, in the
// current page's language unless `lang` is given. Each item has `title`,
// `url`, `children` (items below it), `current` (it is this page) and
// `active` (it is this page, or this page is below it). Like `pages()`,
// calling this compiles the page a second time.
#let menu(name, lang: auto) = {
  let index = json("data/index.json")
  let this = json("data/page.json")
  let lang = if lang == auto { this.at("lang", default: none) } else { lang }
  if lang == none { return () }
  let menus = index.at("menus", default: (:)).at(lang, default: (:))
  // Until all pages are known, so may be the menus.
  if name not in menus and not index.at("complete", default: false) { return () }
  let items = _named("menu", menus, "menu", "menus", name)
  let url = this.at("url", default: "")
  let homes = ("/",) + site.languages.map(lang => "/" + lang + "/")
  let mark(item) = {
    item.children = item.children.map(mark)
    let top = item.url.trim("/", at: end) + "/"
    let local = item.url.starts-with("/")
    item.current = local and top == url.trim("/", at: end) + "/"
    item.active = (
      item.current
        or (local and top not in homes and url.starts-with(top))
        or item.children.any(child => child.active)
    )
    item
  }
  items.map(mark)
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
