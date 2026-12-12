# Extending Typeset

Typeset is a single self-contained binary: it never loads external Rust, WASM, or script plugins into its process. Every built-in capability is toggled via `site.toml`. When a site needs custom steps outside Typeset's built-in pipeline, there are two extension points:

1. **The frozen public surface:** settings, templates, themes, and `@typeset/web` ([Public Surface](reference/surface.md)).
2. **Build hooks (`[hooks]`):** external programs (shell scripts, compiled binaries, or TypeScript/JavaScript files) run before or after a build.

## Choosing the right mechanism

| Need | Use |
|---|---|
| Change layout or styling | [Templates](templates.md) and CSS |
| Override one block of a theme template | [`@theme/` inheritance](templates.md#extending-templates) |
| Compute tables or lists in a page | Typst (`@typeset/web`, `data-file()`, `pages()`) |
| Interactive browser behavior | [TypeScript scripts](scripts.md) or [Islands](islands.md) |
| Fetch remote data or generate files before build | `pre_build` hook |
| Inspect or augment the built site (`stats.json`, custom checks) | `post_build` hook |

## Build hooks

Configure hooks in `site.toml`:

```toml
[hooks]
pre_build = ["hooks/fetch-data.sh"]
post_build = ["hooks/stats.ts"]
timeout = 60
runtime = "auto"
```

- `pre_build` runs before Typeset reads the site; it may write files into `data/` or `content/`.
- `post_build` runs after a successful build and sees the built site copy in `TYPESET_DIST`.
- Both stages add any files written to `TYPESET_OUT` into `dist/` (going through output collision and link checks). Replacing an existing site file is an error.
- Hooks run without a shell (`sh`), in their own process group (child processes left behind are terminated when the hook ends), and fail the build on non-zero exit or timeout.
- Skip hooks with `--no-hooks` or override them per profile (`[env.development.hooks]`).

### Shell hooks

Make the script executable (`chmod +x hooks/version.sh`):

```sh
#!/bin/sh
set -e
git rev-parse HEAD > "$TYPESET_OUT/version.txt"
```

### TypeScript hooks

A hook ending in `.ts` (or `.mts`) is type-checked with `tsc`, bundled with `rolldown`, and executed with Node.js, Bun, or Deno (`[hooks] runtime`):

```ts
// hooks/stats.ts
import { distFiles, readDist, write } from "typeset/hooks";

const pages = distFiles().filter((file) => file.endsWith(".html"));
let words = 0;
for (const page of pages) {
  words += readDist(page).replace(/<[^>]*>/g, " ").split(/\s+/).filter(Boolean).length;
}
write("stats.json", { pages: pages.length, words });
```

The `typeset/hooks` helper module provides `write(path, data)`, `distFiles()`, `readDist(path)`, `changed()`, `root`, `outDir`, `distDir`, `baseUrl`, `env`, and `dev`. Type definitions are written to `.typeset/cache/hooks/typeset-hooks.d.ts`.

See [Configuration: `[hooks]`](configuration.md#hooks) for every option and [Public Surface: Hooks](reference/surface.md#hooks) for the exact environment variables.
