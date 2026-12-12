#metadata((
  title: "Getting Started",
  summary: "Install Typeset, create a site, preview edits live, and compile for production.",
  weight: 10,
  translation_key: "getting-started",
))<frontmatter>

#import "@typeset/web:0.1.0": page-link
#import "@typeset/theme:0.1.0": note, tip

= Installation

Install the latest release binary on Linux (`x86_64` or `ARM64`):

```sh
curl --proto '=https' --tlsv1.2 -LsSf \
  https://github.com/efe-clk/typeset/releases/latest/download/typeset-cli-installer.sh | sh
```

Verify the installation in a new terminal:

```sh
typeset --version
```

= Create Your First Site

Scaffold a starter site with the built-in `docs` or `default` theme:

```sh
typeset create mysite --theme docs
cd mysite
```

The generated directory contains:

- `site.toml`: site settings, menus, taxonomies, and theme options.
- `content/`: Typst pages (`.typ`), collections (`_collection.toml`), and data-driven pages (`_from_data.toml`).
- `themes/docs/` and `typeset.lock`: the installed theme and its verified checksum lockfile.
- `assets/`, `templates/`, `data/`, `i18n/`, and `static/`: optional overrides and assets.

= Live Development

Start the local development server:

```sh
typeset dev --open
```

Saving a `.typ` page rebuilds incrementally and reloads the browser automatically. Editing CSS hot-swaps styles without losing scroll position.

#tip(title: [Drafts in development])[
  `typeset dev` activates the `development` profile, so pages marked `draft: true` or dated in the future are visible locally while staying excluded from `typeset build`.
]

= Production Build

Compile a minified, self-contained static site into `dist/`:

```sh
typeset build --strict
```

#note[
  Passing `--strict` turns warnings—such as missing image `alt` text or skipped heading levels—into build errors, making it ideal for CI pipelines.
]

Continue to #page-link("content.typ")[Content & Data] to learn how pages, schemas, and queries work.
