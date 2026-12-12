# Commands

Every command runs in the site folder (where `site.toml` lives); pass `--root <path>` to target another directory. Every command supports `--help`.

| Group | Commands |
|---|---|
| Site lifecycle | `create`, `dev`, `build`, `check`, `preview` |
| Content | `new page`, `new collection` |
| Themes | `theme add`, `theme list`, `theme remove`, `theme upgrade`, `theme eject`, `theme new`, `theme check`, `theme info` |
| Packages | `add`, `remove`, `install`, `vendor` |
| Maintenance | `info`, `doctor`, `clean` |
| Utilities | `util render`, `util highlight-css` |

## `typeset create <path>`

Creates a new site in an empty or non-existent folder.

| Flag | Description |
|---|---|
| `--lang <lang>` | Site language (`tr` writes Turkish starter content, others write English; default `en`) |
| `--theme <source>` | Installs and activates a theme (`default`, `docs`, git URL, folder, or `.tar.gz`) |

## `typeset new page <path>` / `typeset new collection <path>`

- `new page <path>`: creates `content/<path>.typ` as a draft (`draft: true`), pre-filling required fields from the collection's `[schema]` if present. Never overwrites existing files.
- `new collection <path>`: creates `content/<path>/_collection.toml` and `content/<path>/index.typ`.

## `typeset dev`

Builds and serves the site in memory with live reload, hot CSS swap, hot island replacement, and an in-browser error overlay. Default profile: `development`.

| Flag | Description |
|---|---|
| `--port <n>` | Port to listen on (default `1111`; `0` picks an ephemeral port) |
| `--host <addr>` | Bind address (default `127.0.0.1`) |
| `--open` | Open the site in the default browser |

Most build flags (`--drafts`, `--future`, `--env`, `--offline`, `-j`, `--no-hooks`, `--no-cache`, `--system-fonts`) work here as well.

## `typeset build`

Builds the site atomically into `dist/`. On errors, nothing is written and exit code is `1`.

| Flag | Description |
|---|---|
| `--env <name>` | Configuration profile (`[env.<name>]`; defaults to `TYPESET_ENV`, then `production`) |
| `--drafts`, `--future` | Include drafts / future-dated pages |
| `--base-url <url>` | Override `base_url` from `site.toml` |
| `--out <dir>` | Output directory relative to site root (default `dist`) |
| `--offline` | Never download packages or `tsc` |
| `--no-cache` | Ignore `.typeset/cache/` and compile every page fresh |
| `--no-hooks` | Skip `[hooks]` build hooks |
| `-j, --jobs <n>` | Number of parallel worker threads |
| `--strict` | Treat warnings as errors (exit code `1`) |
| `--timings` | Print per-phase timings and the 10 slowest pages |
| `--report` | Print the 10 heaviest pages by gzipped JavaScript size ([Script report](#script-report)) |
| `--format <human\|json>` | Human output on stderr or single-line JSON on stdout |
| `--system-fonts` | Also load system-installed fonts (output becomes machine-dependent) |

### Script report

`--report` lists the top 10 pages by gzipped JavaScript weight (with `--format json`, all pages under `scripts.pages`), breaking out deferred island scripts (`later`). Set `[scripts] budget_kb` in `site.toml` to warn when a page exceeds a budget.

## `typeset check`

Runs the full compilation, schema validation, link checker, TypeScript type checker, and accessibility audit without writing `dist/`. Accepts `build` flags (except `--out`) plus:

| Flag | Description |
|---|---|
| `--external` | Also verify external `http(s)` links (working URLs are cached for 24 hours; broken links are warnings, failing under `--strict`) |

## `typeset preview`

Serves the built `dist/` folder locally with the same redirect (`_redirects.caddy` → 301) and per-language 404 rules as [`deploy/Caddyfile`](../../deploy/Caddyfile). Flags: `--port`, `--host`, `--out`, `--open`.

## Theme commands (`typeset theme …`)

| Command | Description |
|---|---|
| `typeset theme add <source> [-y]` | Install a theme into `themes/` and record it in `typeset.lock` |
| `typeset theme list` | Show installed themes, versions, sources, active theme, and modified status |
| `typeset theme remove <name> [-y]` | Remove an installed theme and its lock entry |
| `typeset theme upgrade <name> [--to <ref>] [--dry-run] [-y] [--force]` | Fetch a new version, show file/override diffs and option migrations, and install |
| `typeset theme eject <name> <file> [--extend]` | Copy a theme file into the site (`--extend` writes a template extending `@theme/...`) |
| `typeset theme new <name> [--root <dir>]` | Scaffold a starter theme |
| `typeset theme check [theme] [--offline]` | Validate a theme's manifest, templates, i18n, and sample site with `--strict` |
| `typeset theme info [theme] [--format md\|json] [--lang <lang>]` | Print a theme's option table as Markdown or JSON |

## Package commands

- `typeset install [--offline]`: installs npm packages from `package.json` without Node.js, writing `package-lock.json` and verifying hashes (`postinstall` scripts never run).
- `typeset add <pkg>… [-D]`: adds npm packages to `package.json` (`-D` for `devDependencies`) and installs them.
- `typeset remove <pkg>…`: removes npm packages from `package.json`, `package-lock.json`, and `node_modules/`.
- `typeset vendor [--offline]`: copies all Typst Universe packages used by the site (including transitive dependencies) into `vendor/packages/`.

## Maintenance and utilities

- `typeset info [--format json]`: prints versions of Typeset, Typst, TypeScript, and `rolldown`, target triple, and cache paths.
- `typeset doctor`: checks `site.toml`, directories, fonts, packages, cache, and `typeset.lock`.
- `typeset clean`: removes `dist/` and `.typeset/`.
- `typeset util render <file.typ>`: compiles a single `.typ` file and prints its HTML body.
- `typeset util highlight-css [--list] [--light <theme>] [--dark <theme>] [--light-only]`: prints syntax highlighting CSS.

## Exit codes

| Code | Meaning |
|---|---|
| `0` | Success |
| `1` | Build or check failed (or warnings present with `--strict`) |
| `2` | Usage, configuration, or setup error |

## Environment variables

| Variable | Effect |
|---|---|
| `TYPESET_ENV` | Default configuration profile |
| `TYPESET_<KEY>` | Override any `site.toml` key (`TYPESET_BASE_URL`, `TYPESET_BUILD__MINIFY=false`) |
| `SOURCE_DATE_EPOCH` | Fixed build timestamp (Unix seconds) for reproducible builds |
| `NO_COLOR` | Disable ANSI colors in output |
