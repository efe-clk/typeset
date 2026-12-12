# Themes

A theme is a self-contained directory under `themes/<name>/` that gives a site its look and feel: templates, CSS and TypeScript, and interface strings. Select a theme in `site.toml`:

```toml
theme = "default"
```

A site can override any file from its theme simply by placing a file at the same path in the site root—`templates/page.html` overrides the theme's `templates/page.html` ([Templates](templates.md#template-lookup-order)).

On this page:

- **Using themes:** [built-in themes](#built-in-themes), [installing](#installing-a-theme), [configuring](#configuring-a-theme), [upgrading](#upgrading-a-theme), [overriding a file](#overriding-a-theme-file).
- **Authoring themes:** [getting started](#authoring-a-theme), [directory layout](#theme-directory-layout), [`theme.toml`](#themetoml), [theme options](#theme-options), [extending another theme](#extending-another-theme), [Typst helpers](#theme-typst-helpers), [npm packages](#theme-npm-packages).
- **[Publishing a theme](#publishing-a-theme).**

## Built-in Themes

Typeset ships with two ready-to-use themes that install offline by name:

```sh
typeset create mysite --theme docs    # with a new site
typeset theme add default             # into an existing site
```

When a newer Typeset release updates a built-in theme, `typeset theme upgrade docs` upgrades your copy cleanly.

**`default`: blog and guide.** Top navigation and search, centered readable column; post lists, tags, pagination, authors, reading time; series box above a post, related pages and previous/next navigation below.

| Option | Type | Default | Description |
|---|---|---|---|
| `accent`, `accent_dark` | color | `"#0b5cad"`, `"#7cb7ff"` | Link and button accent color in light and dark modes |
| `font` | `sans` \| `serif` \| `mono` | `"sans"` | System font family; no external fonts downloaded |
| `toc` | bool | `false` | Show table of contents on every page |
| `list` | `list` \| `cards` | `"list"` | Layout style for post listings |

**`docs`: documentation site.** Sidebar listing all collections (collapsible on small screens), wide search bar, right-hand page TOC, bottom previous/next links, series, related pages, and reading time.

| Option | Type | Default | Description |
|---|---|---|---|
| `accent`, `accent_dark` | color | `"#0f6b63"`, `"#5fd6c6"` | Link and active sidebar item color |
| `font` | `sans` \| `serif` \| `mono` | `"sans"` | System font family; no external fonts downloaded |
| `sections` | list of strings | `[]` | Collections to show in the sidebar in order (`["guide", "api"]`); empty shows all. In multilingual sites, list section names for every language |
| `toc` | bool | `true` | Right-hand table of contents |
| `repository` | url | | Project repository link shown in the navigation |
| `edit_url` | url | | Base edit URL (`https://github.com/user/repo/edit/main`); adds an "Edit this page" link to every page |

Sidebar collections sort by their `index.typ` `weight`, then by title; nested collections appear nested. Pages outside collections do not appear in the sidebar—put them in `[menu]` in `site.toml`.

Individual pages can toggle the TOC with `toc: true` or `toc: false` in frontmatter (in both themes). `docs` also provides three callout boxes to Typst pages:

```typst
#import "@typeset/theme:0.1.0": note, tip, warning
#warning(title: [Back up first])[This command deletes files.]
```

## Installing a Theme

```sh
typeset theme add https://github.com/alice/docs-theme.git#v1.2.0
```

The source can be any of the following:

| Source | Example |
|---|---|
| Built-in theme | `default`, `docs` |
| Git repository; `#` selects a tag, branch, or commit | `https://…/docs-theme.git#v1.2.0`, `git@github.com:alice/docs-theme.git`, `file:///home/alice/docs-theme` |
| Local directory (prefix `./` if named `default` or `docs`) | `../docs-theme`, `./docs` |
| `.tar.gz` archive path or URL | `docs-theme-1.2.0.tar.gz`, `https://…/docs-theme-1.2.0.tar.gz` |

Git sources require `git` on `PATH`; only the requested revision is fetched (shallow clone).

During installation:

1. The theme is fetched into `.typeset/tmp/`.
2. `theme.toml` is validated (required for installed themes; provides `name` and `version`).
3. Compatibility with the running Typeset version (`typeset = "…"`) is checked.
4. The theme is moved to `themes/<name>/` and recorded in `typeset.lock`. If a theme with that name already exists, remove it first.
5. Typeset asks whether to activate the theme in `site.toml` (`theme = "<name>"`), preserving comments and formatting.
6. Any npm packages declared in `[npm]` that are missing from `package.json` are listed with a prompt to add them via `typeset add`.

Pass `--yes` to accept all prompts non-interactively. In non-TTY environments without `--yes`, Typeset makes no edits and prints the required commands instead.

If a theme extends another (`extends`), install the parent theme as well; Typeset reminds you.

**Safe extraction.** Archives containing path traversal (`../`), absolute paths, or symlinks are rejected. Themes are limited to 50 MB and 10,000 files.

### `typeset.lock`

Records the source, version, and content hash of every installed theme:

```toml
version = 1

[[theme]]
name = "docs-theme"
version = "1.2.0"
source = "https://github.com/alice/docs-theme.git"
ref = "v1.2.0"
commit = "3f2a…"
hash = "blake3:…"
```

Commit both `themes/` and `typeset.lock` to git so every contributor and CI run builds with the exact same theme. Do not edit `typeset.lock` manually.

`typeset build` and `typeset doctor` verify the lockfile on every build:

- Modifying an installed theme's files directly emits a warning (an error under `--strict`). Override files in the site root instead ([Templates](templates.md#template-lookup-order)).
- A locked theme missing from `themes/` fails the build and prints the `typeset theme add` command to restore it.

Themes placed manually in `themes/` without a lockfile entry still work without lock verification.

### Listing and Removing

```sh
typeset theme list
typeset theme remove docs-theme
```

`list` displays installed themes, versions, sources, the active theme, and any local modifications. `remove` deletes a theme, prompting first if it is active or extended by another theme.

Start a new site with a theme directly via `typeset create mysite --theme <source>`.

## Configuring a Theme

Run `typeset theme info <name>` to see all available options. Set them in `site.toml` using the table form of `theme`:

```toml
[theme]
name = "docs"

[theme.options]
accent = "#8a3ffc"
repository = "https://github.com/alice/project"
```

Omitted options use the theme's defaults. Misspelled or mistyped options fail the build with line numbers. Profiles can override options per environment ([Configuration](configuration.md#theme-options-themeoptions)).

## Upgrading a Theme

```sh
typeset theme upgrade docs-theme --dry-run      # preview only
typeset theme upgrade docs-theme                # review, confirm, install
typeset theme upgrade docs-theme --to v2.0.0    # switch git ref
```

Typeset fetches the new version from the source recorded in `typeset.lock` and shows a summary before applying changes:

- **Added, modified, and deleted theme files.**
- **Overridden site files:** if a theme file that your site overrides changed upstream, Typeset shows the upstream diff so you can port improvements into your copy.
- **Options:**
  - Renamed options (`renamed_from`) are automatically renamed in `site.toml` while preserving comments.
  - If your site sets an option removed in the new version, the upgrade pauses until you remove it from `site.toml`.
  - Newly required options or type changes are reported clearly.

If the installed theme was edited in place, `upgrade` refuses to overwrite your changes; move them into site overrides (below) and re-run with `--force`.

Git themes track their installed ref (branches advance; tags stay pinned). Use `--to` to switch tags or branches.

## Overriding a Theme File

Never edit files directly inside `themes/<name>/`—upgrades overwrite them. Copy or extend the file into your site instead:

```sh
typeset theme eject docs-theme assets/css/style.css
typeset theme eject docs-theme templates/page.html --extend
```

The first form copies the file into the site at the same relative path. For templates, `--extend` is preferred: it generates a minimal `{% extends "@theme/page.html" %}` wrapper listing available blocks so future theme updates keep flowing through unchanged blocks.

## Theme Directory Layout

```text
themes/default/
  theme.toml      theme metadata and option schema (below)
  templates/      Jinja templates (plus og.typ and pdf.typ)
  assets/         CSS, TypeScript, fonts, images
  i18n/           interface strings (en.toml, tr.toml, …)
  static/         copied verbatim (favicon, robots.txt, …)
  data/           default data files (TOML, JSON, YAML, CSV) and schemas
  typst/lib.typ   Typst helper functions importable by pages
```

## `theme.toml`

Declares the theme's identity, version, compatible Typeset range, and options. Optional for local hand-made themes, required for installed themes.

```toml
schema_version = 1
name = "docs-theme"
version = "1.2.0"
typeset = ">=1.0, <2.0"
description = "Documentation site theme with sidebar navigation"
license = "MIT"
authors = ["Alice Smith"]
homepage = "https://github.com/alice/docs-theme"
languages = ["en", "tr"]

[npm]
preact = "^10.24"
```

| Key | Required | Purpose |
|---|---|---|
| `schema_version` | yes | File schema version; currently `1` |
| `name` | yes | Theme name (`[A-Za-z0-9_-]`); must match the directory name |
| `version` | yes | SemVer version (`1.2.0`) |
| `typeset` | no | Supported Typeset version range (e.g., `">=1.0, <2.0"`). Warns if outside range (errors under `--strict`) |
| `description`, `license`, `authors`, `homepage` | no | Descriptive metadata |
| `extends` | no | Parent theme to inherit from ([below](#extending-another-theme)) |
| `languages` | no | Languages with translations in `i18n/` |
| `npm` | no | npm packages required by the theme's TypeScript assets |
| `options` | no | Theme option schema (below) |

Unknown or misspelled keys fail the build with exact file and line numbers.

## Theme Options

Define configurable options under `[options]` in `theme.toml`. Sites set them under `[theme.options]` in `site.toml` ([Configuration](configuration.md#theme-options-themeoptions)).

```toml
# theme.toml
[options.accent]
type = "color"
default = "#6B3FE7"
label = { en = "Accent colour", tr = "Vurgu rengi" }
css = "--accent"

[options.sidebar]
type = "enum"
values = ["left", "right", "none"]
default = "left"

[options.columns]
type = "int"
min = 1
max = 4
default = 2

[options.socials]
type = "list"
items = "url"
default = []
```

An option with no extra constraints can use the shorthand form `subtitle = "string"` directly under `[options]`.

**Types**

| `type` | Value |
|---|---|
| `string` | Text; supports `min`, `max`, `pattern` |
| `int`, `float` | Integer or float; supports `min`, `max` |
| `bool` | `true` or `false` |
| `color` | `#rgb`, `#rrggbb`, or `#rrggbbaa` |
| `url` | `https://…` URL |
| `date`, `datetime` | `2026-12-01` or `2026-12-01T09:30:00` |
| `enum` | One of the strings in `values` |
| `image` | Path or URL to an image |
| `markup` | Typst markup string evaluated via `eval(…, mode: "markup")` |
| `list` | List whose items follow `items`; supports `min`, `max` |
| `object` | Nested options described in `fields` |

**Other keys**

| Key | Purpose |
|---|---|
| `default` | Default value if omitted by the site (must match `type`) |
| `required` | `true` requires the site to set this option (cannot combine with `default`) |
| `label`, `description` | Human-readable label/description (string or per-language table) |
| `deprecated` | Deprecation warning message emitted when used |
| `renamed_from` | Previous option name; old sites keep working with a warning and auto-migrate on `theme upgrade` |
| `css` | CSS custom property name (e.g., `"--accent"`) generated automatically for scalar options |

Content schema types `page` and `ref` are not allowed in theme options because a theme does not know a site's pages.

Themes can also ship data file schemas (`data/team.schema.toml`) to validate a site's `data/team.toml` ([Data file schemas](content.md#data-file-schemas)).

### Using Options

Every declared option is always present—the site's value, the default, or `none`/`null`:

| Where | How |
|---|---|
| Templates | `{{ theme.options.accent }}`, plus `theme.name`, `theme.version` |
| Typst pages | `#import "@typeset/web:0.1.0": site` → `#site.theme.options.accent` |
| TypeScript | `import { theme } from "typeset"` → `theme.options.accent` (typed from `theme.toml`) |
| CSS | Options with `css = "--accent"` are exposed as `var(--accent)` |

Options with `css` are written to a generated stylesheet (`/assets/typeset/theme.<hash>.css`) loaded automatically by `typeset/head.html`. It uses `html:root`, which always overrides `:root` fallbacks in the theme's CSS:

```css
/* Theme CSS fallback */
:root { --accent: #6B3FE7; }
a { color: var(--accent); }
```

Values are safely escaped for CSS: colors and numbers verbatim, `true`/`false` as `1`/`0`, strings quoted.

## Extending Another Theme

A theme can extend another theme without duplicating it by declaring `extends` in `theme.toml` and providing only the files it changes:

```toml
# themes/docs/theme.toml
schema_version = 1
name = "docs"
version = "0.1.0"
extends = "base"
```

The parent theme must also live under `themes/`. Up to 3 levels of inheritance are supported (`site → docs → base → root`), and cycles are rejected with exact line numbers.

**Lookup order:** site → theme → parent theme(s) → Typeset built-ins. Applies consistently to templates, `assets/`, `i18n/` (per key), `static/`, `data/` (per logical name), `og.typ`, and `pdf.typ`.

**Options:** a child theme inherits all parent options, may add new ones, and may override `default`, `label`, or `css` (keeping the same `type`—changing a parent option's `type` is an error).

**Extending parent templates:** `@theme/<name>` resolves to the full theme chain (used by sites). Inside a child theme, extend a specific ancestor via `@theme:<parent>/<name>`:

```jinja
{# themes/docs/templates/page.html #}
{% extends "@theme:base/page.html" %}
{% block main %}<nav class="sidebar">…</nav>{{ super() }}{% endblock %}
```

See [`examples/showcase/themes/guide/`](../../examples/showcase/themes/guide/) for a complete working example that extends `default`.

## Theme Typst Helpers

Themes can expose Typst helper functions in `typst/lib.typ`:

```typst
// themes/docs/typst/lib.typ
#let note(body) = block(fill: luma(240), inset: 8pt, body)
```

Pages import them as a package:

```typst
#import "@typeset/theme:0.1.0": note
#note[This is a note.]
```

`@typeset/theme:0.1.0` resolves to the active theme's `typst/lib.typ` (or the nearest ancestor theme that provides one). To import a specific theme in the chain, use `@typeset/theme-<name>:0.1.0`. Changes to files under `typst/` automatically rebuild pages that use them.

## Theme npm Packages

If a theme's TypeScript assets import npm packages, declare them in `theme.toml`:

```toml
[npm]
preact = "^10.24"
```

Packages live in the site's `package.json`, not inside the theme directory, so the site owns a single dependency tree. `typeset theme add` prompts to install missing packages via `typeset add`.

## Authoring a Theme

```sh
typeset theme new mytheme
```

Scaffolds a minimal working theme: `theme.toml` with two example options, `base.html` and `page.html` extending built-ins, CSS, English and Turkish `i18n/` files, and a README. Run inside a site directory to place it directly in `themes/mytheme/`.

### Developing with `typeset dev`

`typeset dev` watches all files in the active theme and any parent themes:

- Editing templates, i18n, scripts, images, or `typst/lib.typ` reloads the browser.
- Editing CSS—or an option mapped to `css = "--…"`—hot-swaps the stylesheet without reloading the page.
- Errors in `theme.toml` display an error overlay without crashing the server.

Symlinking a theme repo (`ln -s ~/mytheme themes/mytheme`) is watched too.

### Checking Before Publishing

```sh
typeset theme check          # inside the theme directory
typeset theme check mytheme  # inside a site (themes/mytheme)
```

Copies the theme to a temporary directory and verifies:

- `theme.toml` and option schemas are valid.
- Templates compile cleanly and every `theme.options.…` reference exists in `theme.toml`.
- Every language in `languages` defines all required `i18n` keys.
- Templates do not reference internal `__…` variables.
- A comprehensive sample site (headings, lists, code, math, tables, images, footnotes, paginated collection, tags, search, PDF, OG images) builds cleanly in every declared language.
- Generated HTML is valid, accessible, and free of broken links.

Any warning fails `theme check`.

### Option Reference Table

`typeset theme info mytheme` generates a Markdown option table ready to paste into the theme's README (`--lang en`, `--format json`).

## Publishing a Theme

A theme is simply a git repository with `theme.toml` at its root—no central registry required:

```text
mytheme/
  theme.toml
  README.md
  LICENSE
  templates/  assets/  i18n/  …
```

Release checklist:

1. Ensure `typeset theme check` passes with zero errors and zero warnings.
2. Bump `version` in `theme.toml`.
3. Update the options table in `README.md` with `typeset theme info`.
4. Commit, tag, and push:

   ```sh
   git tag v1.2.0
   git push origin main v1.2.0
   ```

Sites install and upgrade by tag:

```sh
typeset theme add https://github.com/alice/mytheme.git#v1.2.0
typeset theme upgrade mytheme --to v1.3.0
```

Never move a published tag; cut a new patch release instead.

**Semantic Versioning** (`1.2.0`):

| Bump | When |
|---|---|
| Patch (`1.2.1`) | Bug fixes only |
| Minor (`1.3.0`) | New options, new templates, renaming options with `renamed_from` |
| Major (`2.0.0`) | Removing an option or changing its type, adding a required option, removing a template or block name |

Deprecate options with `deprecated` for at least one release before removing them. Keep the `typeset` version range (`">=1.0, <2.0"`) accurate to the versions you test against.

Themes can also be distributed as `.tar.gz` archives without git (though `--to` version switching is unavailable for archives).
