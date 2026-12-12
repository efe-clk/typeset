#metadata((
  title: "Templates & Themes",
  summary: "Template lookup order, built-in themes, theme options, inheritance, and lockfiles.",
  weight: 30,
  translation_key: "templates-and-themes",
))<frontmatter>

#import "@typeset/theme:0.1.0": tip

= Template Lookup Order

Templates use MiniJinja syntax and resolve in deterministic order:

+ Site `templates/`
+ Active theme `themes/<name>/templates/` (walking parent themes if `extends` is set)
+ Typeset's built-in templates

Rather than copying an entire theme template, extend it via `@theme/` so future theme upgrades continue flowing cleanly:

```jinja
{% extends "@theme/page.html" %}
{% block main %}
<p class="banner">Welcome to Typeset 1.0!</p>
{{ super() }}
{% endblock %}
```

= Built-in Themes

Typeset ships with two zero-dependency offline themes:

- `default`: centered reading column for blogs and guides with series, related pages, and tags.
- `docs`: sidebar documentation layout (used on this site) with section ordering, right-hand table of contents, search, repository link, and per-page edit links.

Install or upgrade themes with `typeset theme`:

```sh
typeset theme add docs
typeset theme info docs
typeset theme upgrade docs --dry-run
```

#tip(title: [Theme Typst Helpers])[
  Themes can expose reusable Typst components in `typst/lib.typ`, imported by pages via `#import "@typeset/theme:0.1.0": note, tip, warning`.
]

= Theme Lockfile (`typeset.lock`)

Installed themes are pinned in `typeset.lock` with their source, version, git commit, and BLAKE3 digest. Commit both `themes/` and `typeset.lock` to git; override files in the site root (`typeset theme eject`) rather than editing `themes/` in place.
