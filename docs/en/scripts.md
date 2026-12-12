# TypeScript Scripts

Client-side browser code (copy buttons, charts, maps) is written in TypeScript. Typeset typechecks scripts with the official TypeScript compiler (`tsc` 7), compiles and bundles imports, tree-shakes unused code, and minifies when enabled—without requiring Node.js.

Example: [`examples/showcase/`](../../examples/showcase/) adds a copy button to every code block (`themes/default/assets/js/main.ts`) and renders a chart from Typst data (`content/rehber/betikler.typ`, `assets/js/grafik.ts`).

## First Script

1. Create `assets/js/main.ts`:

   ```ts
   const year = new Date().getFullYear();
   document.querySelector("footer")?.append(` · ${year}`);
   ```

2. Include it in your template (`templates/base.html`, inside `<head>`):

   ```jinja
   {{ script('js/main.ts') }}
   ```

3. `typeset dev` reloads the page and runs the script.

Sites created with `typeset create` include a root `tsconfig.json` so editors (like VS Code) see the exact same types as Typeset. If your site predates this, copy the [`tsconfig.json`](#tsconfigjson) below.

## In Templates: `script()`

```jinja
{{ script('js/main.ts') }}
```

emits:

```html
<link rel="modulepreload" href="/assets/chunks/_shared.8e21c0f4a1.js">
<script type="module" src="/assets/js/main.4f1c2a9b7d.js"></script>
```

- Reference scripts by their `.ts` path; Typeset emits content-hashed `.js` URLs (`js/main.ts` → `/assets/js/main.4f1c2a9b7d.js`) safe for immutable caching. Use `{{ asset('js/main.ts') }}` if you only need the URL.
- Site `assets/` and theme `themes/<name>/assets/` are merged, with site files winning on conflict.
- Requesting the same script multiple times (from both template and page) loads it only once.

## In Pages: `script` and `data`

If a script belongs on specific pages only (a chart or map), attach it from the page and pass structured Typst data straight to it:

```typst
#import "@typeset/web:0.1.0": script, data

#data("chart", (title: "Sales", values: (3, 1, 4)))
#script("js/chart.ts")
```

- `script("js/chart.ts")`: attaches `assets/js/chart.ts` to this page at the call site (deduplicated per page). Frontmatter `scripts: "js/chart.ts"` (or a list) attaches scripts at the end of the page.
- `data("chart", value)`: embeds JSON in the page (`<script type="application/json" id="typeset-data-chart">`). Accepts strings, numbers, booleans, `none`, arrays, and dicts; content becomes plain text and `datetime` becomes ISO text (`"2026-12-01"`). Names allow letters, digits, `-`, and `_`, unique per page.
- Read typed data in TypeScript via the `"typeset"` module:

  ```ts
  import { data } from "typeset";

  const chart = data<{ title: string; values: number[] }>("chart");
  ```

  `data()` throws if the named payload is missing. Not available inside Web Workers.
- Passing collection pages gets full schema-backed types automatically (`#data("posts", collection("posts"))`):

  ```ts
  import { data, type CollectionPage } from "typeset";

  const posts = data<CollectionPage<"posts">[]>("posts");
  console.log(posts[0]?.title, posts[0]?.frontmatter.level);
  ```

  `frontmatter` fields come from the collection's [schema](content.md#schemas-validating-fields) (falling back to `unknown` without a schema). Use `PageData` for pages outside a collection (`page()`, `pages()`).
- Theme options are also exposed with full types from `theme.toml`: `import { theme } from "typeset"`; `theme.options.sidebar` (`theme` is `null` if no theme is active; see [Themes](themes.md#using-options)).
- Mount into a specific element by giving it an `id` with Typst's `html` module; fallback content remains visible if JavaScript is disabled:

  ```typst
  #html.elem("div", attrs: (id: "chart"))[#table(...)]
  ```

- Scripts are omitted from feeds (RSS, Atom, JSON Feed), and `script`/`data` are no-ops in PDF output.
- A missing script path or duplicate `data` name on a page fails the build.

## Data Files: `typeset/data/…`

Import [data files](content.md#data-files-data-file) from `data/` directly by name:

```ts
import team from "typeset/data/team"; // data/team.toml

const names = team.members.map((member) => member.name);
```

- Data is bundled at build time—no extra HTTP fetch at runtime. Remember that anything imported is shipped to the browser; for large files where a page only needs a slice, pass just that slice via [`data()`](#in-pages-script-and-data).
- Types are derived from the file's [schema](content.md#data-file-schemas) or inferred from the data itself, catching typos like `member.nmae` at build time.
- Subdirectories are part of the specifier: `typeset/data/org/units`. Dates are ISO strings (`"2024-03-01"`).
- Importing a nonexistent data file fails the build and lists available names.

## Files and Imports

- **Private modules:** files starting with `_` (`_helper.ts`) and `.d.ts` files are bundled into importers and never emitted standalone.
- **Shared chunks:** code shared by multiple entry scripts is split into `/assets/chunks/` and preloaded via `<link rel="modulepreload">`.
- **Dynamic imports:** `await import("./_heavy.ts")` splits into an on-demand chunk fetched only when executed.
- **Web Workers:** `new Worker(new URL("./_worker.ts", import.meta.url), { type: "module" })` bundles `_worker.ts` as its own entry and rewrites the URL.
- **JSON:** `import settings from "./_settings.json"` inlines typed JSON.
- **WebAssembly:** `new URL("../wasm/_add.wasm", import.meta.url)` emits the file and returns its hashed URL for `WebAssembly.instantiateStreaming(fetch(url))`.
- Import extensions are optional (`import { x } from "./_y"` or `"./_y.ts"`).
- **TSX:** `.tsx` files compile automatically (`{{ script('js/app.tsx') }}`). Configure JSX via `jsx` (`"react-jsx"`) and `jsxImportSource` in `tsconfig.json` (`"preserve"` is not supported since Typeset compiles JSX directly). For interactive components—including Preact, React, Solid, Vue, and Svelte—see [Interactive islands](islands.md).
- **TypeScript only by design:** plain `.js` files are copied as regular assets without bundling.

## Type Errors

- **Type errors fail `typeset check` and `typeset build`** with exact file, line, and column: `assets/js/main.ts:2:24: Argument of type 'number' is not assignable to parameter of type 'string'. (TS2345)`.
- In `typeset dev`, type errors appear as warnings so the script keeps running while you edit.
- Configure this behavior via [`[scripts] typecheck`](configuration.md#scripts) (`"auto"`, `"always"`, `"off"`).
- Syntax errors and missing imports always fail the build.

## `tsconfig.json`

Typeset reads a root `tsconfig.json` using standard TypeScript rules (comments, `extends`, trailing commas). Unspecified options default to `"strict": true`, `"target": "es2022"`, and `"lib": ["es2023", "dom", "dom.iterable"]`. Invalid settings fail the build with line numbers.

Starter file generated by `typeset create`:

```jsonc
{
  "compilerOptions": {
    "target": "es2022",
    "lib": ["es2023", "dom", "dom.iterable"],
    "module": "esnext",
    "moduleResolution": "bundler",
    "resolveJsonModule": true,
    "rewriteRelativeImportExtensions": true,
    "noEmit": true,
    "strict": true,
    "skipLibCheck": true,
    "forceConsistentCasingInFileNames": true,
    "types": []
  },
  "include": ["assets", "themes/*/assets", ".typeset/scripts/env.d.ts"]
}
```

- **`paths` aliases** work (`"@/*": ["./assets/js/*"]`), resolving across both site and theme `assets/`.
- Output-layout options (`module`, `moduleResolution`, `rootDir`, `outDir`, `outFile`, `noEmit`, `baseUrl`, `rootDirs`, `declaration…`, `sourceMap…`, `composite`, `incremental`, `allowImportingTsExtensions`) are ignored so editor-friendly settings like `"noEmit": true` never conflict with Typeset.
- `.typeset/scripts/env.d.ts` is generated on every build with types for `import.meta.env`, `typeset`, `typeset/data/*`, and `theme.options`, giving editors full autocompletion.

## `import.meta.env`

Exposes `[scripts] env` values from `site.toml` plus built-ins (`TYPESET_ENV`, `DEV`, `BASE_URL`) with generated types:

```ts
if (import.meta.env.DEV) {
  console.log("Running in typeset dev");
}
const apiUrl = import.meta.env.API_URL;
```

Values are inlined at compile time so unreachable production branches are eliminated. See [Configuration](configuration.md#scripts).

## npm Packages

```sh
typeset add canvas-confetti
typeset add -D @types/canvas-confetti
```

```ts
import confetti from "canvas-confetti";
```

- **No Node.js required:** `typeset add`, `typeset remove`, and `typeset install` ([Commands](commands.md#package-commands)) install packages directly from the npm registry and maintain `package.json` and `package-lock.json`.
- Browser entry points (`exports`, `browser`) and CommonJS modules work with tree-shaking; `process.env.NODE_ENV` dev branches are stripped in production.
- Existing `node_modules/` directories installed by npm, pnpm, yarn, or bun work as-is.
- **Licenses:** names, versions, and license texts of all bundled packages are written to `/assets/scripts-licenses.txt`.

## In `typeset dev`

- Scripts only recompile when scripts, `[scripts]` config, or dependencies change—editing a `.typ` page skips TypeScript completely.
- Editing a script reloads the browser automatically (or hot-replaces only the component for [islands](islands.md#in-typeset-dev)), showing compile errors in the browser overlay.
- **Source maps** are served in dev mode so browser DevTools debug `.ts` source lines directly; no source maps are emitted in `typeset build`.

## Security

- Scripts work out of the box with strict `Content-Security-Policy` headers ([Deployment](deploy.md)): no inline executable `<script>` tags are emitted, and `data()` uses inert `application/json` blocks.
- **`integrity`:** `[scripts] integrity = true` adds `integrity="sha384-…"` (Subresource Integrity) to script and modulepreload tags ([Configuration](configuration.md#scripts)).
- Inline `<script>` elements inserted via `raw-html` or `html.elem` are blocked by the default CSP; place scripts in `assets/` and use `script()`.

## Speed and Reproducibility

- Identical inputs always produce byte-for-byte identical output across machines and runs.
- Compiled scripts are cached in `.typeset/cache/scripts/` so clean rebuilds skip TypeScript when nothing changed. Disable with `--no-cache` or clear with `typeset clean`.

## The TypeScript Compiler

- On first use, Typeset downloads Microsoft's official `tsc` package once (~28 MB, checksum-verified) into `~/.cache/typeset/typescript/`.
- `--offline` never downloads; run one online build first.
- Sites with no `.ts`/`.tsx` files download nothing.
- The Typeset Docker image ships with TypeScript preinstalled ([Deployment](deploy.md)).
