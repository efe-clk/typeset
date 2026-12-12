# Getting Started

## Installation

Prebuilt binaries are provided for Linux (`x86_64` and `ARM64`). Install with:

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/efe-clk/typeset/releases/latest/download/typeset-cli-installer.sh | sh
```

The installer places `typeset` in `~/.typeset/bin` and adds it to your `PATH`. Open a new terminal and verify with `typeset --version`.

- **Updating:** run the same command again to install the latest release.
- **Manual install:** download an archive from [GitHub Releases](https://github.com/efe-clk/typeset/releases), verify it with its `.sha256` file, and place `typeset` on your `PATH`.
- **Docker:** ready-to-use multi-architecture images live at `ghcr.io/efe-clk/typeset:1` ([Deployment](deploy.md)).
- **Changelog:** see [CHANGELOG.md](../../CHANGELOG.md).

### Building from source

1. Install Rust via <https://rustup.rs>. The repository's `rust-toolchain.toml` selects the required toolchain automatically.
2. Clone and install:

   ```sh
   git clone https://github.com/efe-clk/typeset
   cd typeset
   cargo install --path crates/typeset-cli --locked
   ```

Compiling Typst from scratch uses significant RAM; pass `-j 2` if memory is tight.

## Your first site

```sh
typeset create mysite --lang en
```

This creates a ready-to-build site:

```text
mysite/
├── site.toml                  site settings: title, base_url, languages, menus
├── content/                   pages; folder structure maps directly to URLs
│   ├── index.typ              home page → /
│   ├── about.typ              → /about/
│   └── posts/                 a collection
│       ├── _collection.toml   collection settings; list page is generated automatically
│       └── first-post.typ     → /posts/first-post/
├── tsconfig.json              TypeScript settings for editors and `typeset`
└── .gitignore                 keeps dist/ and .typeset/ out of git
```

Add `--theme docs` (or `--theme default`) to install one of the built-in themes right away.

Optional directories you can add as your site grows:

| Folder | Purpose |
|---|---|
| `templates/` | Custom MiniJinja templates overriding the theme ([Templates](templates.md)) |
| `themes/<name>/` | Installed or local themes ([Themes](themes.md)) |
| `assets/` | CSS, TypeScript, fonts, and design assets; fingerprinted on build |
| `data/` | Site-wide data files in TOML, JSON, YAML, or CSV ([Writing Content](content.md#data-files-data-file)) |
| `i18n/` | UI strings per language (`i18n/en.toml`) ([Templates](templates.md#interface-strings-i18n)) |
| `static/` | Copied verbatim to `dist/` (`favicon.ico`, `robots.txt`, downloads) |
| `fonts/` | Extra fonts available to Typst (math, drawings, PDFs) |
| `vendor/packages/` | Vendored Typst packages for offline builds ([Deployment](deploy.md#offline-builds-typeset-vendor)) |

## Live development: `typeset dev`

```sh
cd mysite
typeset dev --open
```

- Serves the site in memory at <http://127.0.0.1:1111> (`--port` changes the port).
- Rebuilds automatically on every save and reloads the browser.
- When only CSS changes, stylesheets swap in place without losing scroll position; when only an island script changes, only that island re-mounts.
- Compilation errors appear in an in-browser overlay with file, line, and hints while the last good version stays served.
- Drafts and future-dated pages are visible (`development` profile) and hidden in production builds.

## Creating pages and collections

```sh
typeset new page posts/second-post
typeset new collection notes
```

`typeset new page` creates `content/posts/second-post.typ` as a draft (`draft: true`) with today's date, pre-filling any required fields defined in the collection's `[schema]`. Remove `draft: true` when ready to publish.

## Building for production: `typeset build`

```sh
typeset build
```

- Writes the complete site atomically to `dist/` (a failed build leaves the previous `dist/` untouched).
- Excludes drafts and future-dated pages.
- Run `typeset preview` to inspect `dist/` locally with real 301 redirects and per-language 404 pages matching Caddy.
- Set `base_url` in `site.toml` to your real domain before deploying ([Deployment](deploy.md)).

## Troubleshooting

- `typeset check`: compiles and validates everything (including broken links, schemas, TypeScript types, and accessibility) without writing `dist/`. Pass `--external` to check external URLs too.
- `typeset doctor`: inspects configuration, folders, fonts, caches, and `typeset.lock` without compiling pages.
- `typeset util render content/posts/first-post.typ`: prints the HTML body of a single `.typ` file.
- `typeset clean`: deletes `dist/` and `.typeset/`.
