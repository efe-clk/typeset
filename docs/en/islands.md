# Interactive Islands

A Typeset page is plain HTML: it loads fast and reads cleanly without JavaScript. When a specific part of a page needs interactivity—a counter, a quiz, a calculator, a shopping cart—`island()` mounts a TypeScript module or a Preact, React, Solid, Vue, or Svelte component into that slot and downloads its code only when needed. The rest of the page stays static HTML.

Live example: [`examples/showcase/`](../../examples/showcase/) (`content/rehber/etkilesimli-parcalar.typ`, `assets/islands/`).

## When to Use What

| Need | Approach |
|---|---|
| Small site-wide behavior (menu toggle, copy button) | [`script()` in templates](scripts.md#in-templates-script) |
| One-off script for a single page | [`script` and `data` in a page](scripts.md#in-pages-script-and-data) |
| Reusable interactive widget placed inline with typed props | `island()` |
| Heavy widget that should not download until needed | `island()` with `load: "visible"` or `"interaction"` |

Islands execute only in the browser—there is no server-side rendering (SSR) at build time. You write the fallback content shown before hydration directly in Typst.

## First Island

1. Write `assets/islands/counter.ts`:

   ```ts
   import type { Island } from "typeset";

   const init: Island<{ start: number }> = (el, props, { signal }) => {
     let count = props.start;
     const button = document.createElement("button");
     button.textContent = String(count);
     button.addEventListener("click", () => (button.textContent = String(++count)), { signal });
     el.replaceChildren(button);
   };

   export default init;
   ```

2. Place it in a page:

   ```typst
   #import "@typeset/web:0.1.0": island

   #island("islands/counter.ts", props: (start: 3), load: "visible")[
     Loading counter…
   ]
   ```

3. `typeset dev` reloads the page; the counter hydrates as soon as it scrolls into view.

The body (`[Loading counter…]`) displays until the script runs—and remains permanently in no-JS browsers, PDFs, and feeds (RSS, Atom, JSON Feed).

## `island()`

```typst
#island(
  "islands/quiz.tsx",     // asset path: .ts, .tsx, .vue, .svelte
  props: (level: 2),      // props passed to the island
  load: "visible",        // hydration trigger
  margin: "200px",        // for "visible": prefetch distance before viewport
  timeout: 2000,          // for "idle": maximum wait in milliseconds
  id: "quiz",             // element id and class
  class: "box",
  tag: "section",         // defaults to <div>
  inline: false,          // true renders <span>
)[Fallback content shown before hydration]
```

In templates, use the same arguments (`tag="span"` instead of `inline`):

```jinja
{{ island("islands/search.tsx", props={"lang": page.lang}, load="idle") }}

{% set body %}<p>Loading…</p>{% endset %}
{{ island("islands/news.ts", load="visible", body=body) }}
```

Plain string `body` values are HTML-escaped automatically.

- The same island script can appear many times on a page; it is downloaded once, and identical `props` payloads are deduplicated.
- Islands can nest: inner islands wait until their outer island finishes mounting.
- Pages without islands ship zero runtime bytes; pages with islands include a tiny (< 1.5 KB) loader.

### Loading Strategies: `load`

| `load` | When the script downloads and runs | Best for |
|---|---|---|
| `"load"` (default) | Immediately once the page is ready | Above-the-fold widgets needed right away |
| `"idle"` | When the browser is idle (at most `timeout` ms) | Important but non-urgent widgets |
| `"visible"` | When scrolled within `margin` of the viewport | Below-the-fold charts, comments |
| `"interaction"` | On pointer hover, focus, or click (the first click is replayed) | Buttons, disclosures |
| `"media((min-width: 800px))"` | When the CSS media query matches | Desktop-only widgets |
| `"manual"` | When your code calls `hydrate(el)` (`import { hydrate } from "typeset"`) | Custom triggers |

Override the default strategy for all islands on a page via frontmatter: `#metadata((title: "…", islands_load: "visible"))<frontmatter>`.

### Passing Values: `props`

Any JSON-compatible Typst value works: numbers, strings, booleans, `none` (becomes `null`), arrays, and dicts. Dates serialize as ISO strings (`"2026-12-12"`), and content (`[…]`) becomes plain text. Non-serializable values like functions fail at the exact line.

`typeset check` and `typeset build` typecheck `props` against the island's declared TypeScript type, pointing right to the `island()` call in the `.typ` file (in `typeset dev`, mismatches warn instead):

- `.ts`, `.tsx`: `Island<{ start: number }>` or the component passed to `mount()`.
- `.vue`: `defineProps<{ start: number }>()` with `lang="ts"`.
- `.svelte`: `let { start }: { start: number } = $props()` with `lang="ts"`.

Untyped islands skip prop checking. For islands invoked from templates, errors report the page URL.

## Island Contract

An island module exports a default function `init(el, props, ctx)`:

| Parameter | Description |
|---|---|
| `el` | The island's host DOM element containing the fallback HTML |
| `props` | Props passed to `island()` (defaults to `{}`) |
| `ctx.signal` | `AbortSignal` aborted on unmount—pass to `addEventListener`, `fetch`, and `channel().listen` |
| `ctx.lang` | Active language (`"en"`) |
| `ctx.baseUrl` | Site base path (`/` or `/blog/`) |
| `ctx.id` | Element `id`, or `""` |
| `ctx.initialHtml` | Original fallback HTML prior to hydration |

`init` may be `async` and may return a **cleanup function** invoked on unmount (such as hot replacement in `typeset dev`). Clean up timers or third-party instances there:

```ts
const init: Island = (el) => {
  const timer = setInterval(() => (el.textContent = new Date().toLocaleTimeString()), 1000);
  return () => clearInterval(timer);
};
```

If an island throws, only that island fails; the page and all other islands keep working.

## Component Frameworks

Each framework provides a `mount()` adapter under `typeset/islands/<framework>`. Install the framework itself as a normal npm dependency ([npm packages](scripts.md#npm-packages)):

| Framework | Install | Needs Node.js, Bun, or Deno at build time |
|---|---|---|
| Preact | `typeset add preact` | no |
| React | `typeset add react react-dom` and `typeset add -D @types/react @types/react-dom` | no |
| Web Components | none | no |
| Solid 2 | `typeset add solid-js @solidjs/web` and `typeset add -D @solidjs/compiler` | yes |
| Solid 1 | `typeset add solid-js@1` and `typeset add -D @babel/core@7 babel-preset-solid@1` | yes |
| Vue | `typeset add vue` | yes |
| Svelte | `typeset add svelte` | yes |

The last four invoke their official compilers in a child process using the runtime selected by [`[hooks] runtime`](configuration.md#hooks) (Node.js is preinstalled in Typeset's Docker image).

If you are undecided, plain TypeScript or Preact produce the smallest bundles.

### Preact, React, Solid

```tsx
// assets/islands/counter.tsx
import { useState } from "preact/hooks";
import { mount } from "typeset/islands/preact";

function Counter({ start }: { start: number }) {
  const [count, setCount] = useState(start);
  return <button onClick={() => setCount(count + 1)}>{count}</button>;
}

export default mount(Counter);
```

For React import `"react"` and `"typeset/islands/react"`; for Solid import `"solid-js"` and `"typeset/islands/solid"`.

When only one of these frameworks is in `package.json`, JSX resolves to it automatically. If multiple are installed, add a pragma at the top of the file (`/** @jsxImportSource preact */`, `react`, `solid-js`, or `@solidjs/web` for Solid 2) or configure `jsxImportSource` in `tsconfig.json`.

### Vue and Svelte

Single-file components are islands directly—no `mount()` wrapper needed:

```vue
<!-- assets/islands/Counter.vue -->
<script setup lang="ts">
import { ref } from "vue";
const props = defineProps<{ start: number }>();
const count = ref(props.start);
</script>
<template><button @click="count++">{{ count }}</button></template>
<style scoped>button { font-weight: bold; }</style>
```

```svelte
<!-- assets/islands/Counter.svelte -->
<script lang="ts">
  let { start }: { start: number } = $props();
  let added = $state(0);
</script>
<button onclick={() => added++}>{start + added}</button>
<style>button { font-weight: bold; }</style>
```

```typst
#island("islands/Counter.svelte", props: (start: 3))[3]
```

- Helper components imported only by other components start with `_` (`_Label.vue`) and are not emitted standalone.
- Component styles are emitted in a CSP-compatible stylesheet ([Deployment](deploy.md)). For `lang="scss"`, install `typeset add -D sass`.
- `url(…)` references inside styles resolve against `assets/` and are fingerprinted.

### Web Components

Native custom elements need zero packages:

```ts
// assets/islands/counter.ts
import { mount } from "typeset/islands/element";

class Counter extends HTMLElement {
  start = 0;
  connectedCallback() {
    const button = document.createElement("button");
    button.textContent = String(this.start);
    button.addEventListener("click", () => (button.textContent = String(++this.start)));
    this.append(button);
  }
}
customElements.define("my-counter", Counter);

export default mount<{ start: number }>("my-counter");
```

`mount()` creates the element and assigns props as properties. `define("my-note", init)` wraps an `init` function into a custom element reading `data-*` attributes.

### Mapping Props

Pass a mapper as the second argument to `mount()` to transform serialized `props` and `ctx`:

```tsx
export default mount(Chart, (props: { day: string }, ctx) => ({
  day: new Date(props.day),
  lang: ctx.lang,
}));
```

## Communicating Between Islands: `channel`

```ts
// assets/islands/_cart.ts: shared by both islands
import { channel } from "typeset";
export const cart = channel<number>("cart");
```

```ts
// sender
cart.send((cart.last ?? 0) + 1);

// listener
const show = (count: number) => (el.textContent = `${count} items`);
if (cart.last !== undefined) show(cart.last);
cart.listen(show, { signal });
```

- All islands and scripts on the page using the same channel name share messages.
- `last` stores the most recent message so lazily hydrated islands (`"visible"`, `"interaction"`) can catch up immediately.
- `listen` returns an unsubscribe function and supports `{ once: true }` and `{ signal }`.
- Channels live in memory for the current page load only.

## Accessibility and Styling

- **Write meaningful fallbacks.** Whenever possible, render real static content (a table behind a chart, plain questions behind a quiz) instead of just "Loading…".
- **Indicate loading states:** mark loading placeholders with `aria-busy="true"` until replaced:

  ```typst
  #island("islands/chart.ts", load: "visible")[
    #html.elem("p", attrs: ("aria-busy": "true"))[Loading chart…]
  ]
  ```

- **Announce live updates** with `role="status"` so screen readers speak dynamic changes.
- **Use native controls** (`<button>`, `<input>`) for built-in keyboard accessibility.
- **Prevent layout shift** by giving the container a `min-height` in CSS.

Style island states with stable attributes:

```css
[data-island]:not([data-island-ready], [data-island-error]) { opacity: 0.6; } /* pending */
[data-island-error] { outline: 1px solid red; } /* failed */
```

## In `typeset dev`

Editing an island script hot-replaces only that island—scroll position, form inputs, and sibling islands stay intact while the modified island re-initializes cleanly.

Hot replacement requires the island to clean up after itself via a returned cleanup function or `ctx.signal` (`mount()` handles this automatically). Islands without cleanup—or those calling `customElements.define`—fall back to a full page reload.

## Troubleshooting

| Symptom | Where to check |
|---|---|
| Only fallback HTML appears | Inspect the host element: missing `data-island-ready` means the trigger (`load`) hasn't fired; `data-island-error` means an exception occurred |
| `data-island-error` | Check the browser console (and error overlay in `typeset dev`) for the module path and stack trace |
| `"manual"` island never mounts | Ensure a script on the page calls `hydrate(el)` |
| "needs the npm package" | Run the `typeset add` command shown in the error message |
| Node.js, Bun, or Deno not found | Required only for Vue, Svelte, and Solid compilers |
| Page bundle feels heavy | Run `typeset build --report` ([Script report](commands.md#script-report)) and set [`[scripts] budget_kb`](configuration.md#scripts) |

## Limits

- Components execute only in the browser (no build-time SSR).
- Code **inside** `.vue` and `.svelte` files is not typechecked by `tsc`; `island()` props and imported `.ts` modules are typechecked.
- Vue's runtime `defineProps({ … })` syntax and legacy Svelte `export let` are not prop-checked.
- `<script src>`, `<template src>`, and `lang="tsx"` inside Vue SFCs are not supported.
