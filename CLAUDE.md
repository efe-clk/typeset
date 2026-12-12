# CLAUDE.md

Guidance for Claude when working in this repository.

## Project

Typeset (`typeset`, formerly `typst-for-web` / `tfw`): a Rust tool that turns Typst (`.typ`) files into a static website.
It is shared infrastructure for all of the owner's sites. Real sites (e.g. romlab.dev) are **not**
designed or built in this repo; only a generic example site lives here.

- Architecture and decisions: `docs/ARCHITECTURE.md` (read it before touching `typeset-typst`).
- Roadmap and progress: `PLAN.md`. Tick boxes as steps are finished.

## Working with the owner

- The owner does not program; the project is developed entirely with Claude.
- Talk to the owner in **Turkish**. Keep it short: what was done, then the next step.
- Phases are split into small steps (`PLAN.md`); after each, report in one line what works and what is next.
- The owner wants the tool comprehensive, advanced and stable — do not scope it down to a minimal MVP.
- Ask before starting a new phase.

## Language rules

| What | Language |
|---|---|
| Code, code comments, commit messages | English |
| User docs (`README.md`, `docs/`, `PLAN.md`) | Turkish |
| File and folder names | **English**, always |

## Core decision: our own HTML, not `typst-html`'s

- Do **not** depend on or call `typst` (the facade). From `typst-html` use **only** the `html` module and its
  element definitions (`module`, `HtmlElem`, `FrameElem`) and `html_mathml_body` (7.7, owner's decision);
  never its HTML export or show rules. `tests/architecture.rs` enforces the list. Use `typst-library`,
  `typst-syntax`, `typst-eval`, `typst-realize`, `typst-layout`, `typst-svg`, `typst-render` (PNG), `typst-pdf`,
  `typst-kit`, `typst-assets` (MathML operator dictionary) directly.
- HTML comes from our own converter, which walks realized content. Realization uses our own
  `Routines` table with no HTML native rules, so semantic elements survive realization.
- Math becomes MathML Core, written from Typst's math IR (`convert/mathml.rs`). Unsupported elements,
  and equations MathML cannot express, fall back to `layout_frame` + `typst-svg` (inline SVG).
- All `typst-*` crates are pinned with `=x.y.z` (currently `=0.15.1`). Upgrades are deliberate,
  separate changes. Only `typeset-typst` may depend on `typst-*`; no Typst type leaks out of it.
- **No in-process plugins.** `typeset` is one comprehensive program: every feature is built in and
  toggled in `site.toml`. Never load external code into the process (Rust, WASM, dynamic libraries,
  script plugins). The only extension points are (1) the documented stable surface
  (`docs/reference/surface.md`: `@typeset/web`, template API, `site.toml` schema, frontmatter, folder
  layout, exit codes, environment variables) and (2) build hooks: `[hooks]` in `site.toml` run as
  separate processes, without a shell, talk to typeset only through files and `TYPESET_*` variables,
  and never see its internal data. Internal traits (`ElementHandler`, `Pass`, `Generator`) are for
  code organization only. Typst's own `plugin()` keeps working because it is part of the Typst
  language.

## Layout

```text
crates/typeset-html    Typst-independent HTML DOM IR, safe serializer, pass infrastructure
crates/typeset-typst   the only crate using typst-*: World, compile loop, converter, SVG, highlight
crates/typeset-site    config, routing, site index, two-pass build, templates, generators, cache
crates/typeset-assets  CSS processing, image variants, fingerprinting
crates/typeset-server  `typeset dev`: axum, file watching, live reload
crates/typeset-admin   `typeset admin`: the admin panel's JSON API and interface (`ui/`, compiled into `bundle/`)
crates/typeset-cli     the `typeset` binary
examples/showcase      generic example site exercising every feature
```

## Quality gates (every step)

```sh
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

- After changing `crates/typeset-admin/ui/`: `UPDATE_BUNDLE=1 cargo test -p typeset-admin --test bundle`.
- Every element mapping has an `insta` snapshot test: input `.typ` → expected HTML.
- Make a small commit after each meaningful step.

## Releases

- A release is a version bump in `Cargo.toml`, a `## x.y.z - date` section in `CHANGELOG.md` (Turkish)
  and a pushed `vx.y.z` tag; `release.yml` (cargo-dist) and `docker.yml` do the rest
  (docs/ARCHITECTURE.md §10.7). Pushing a tag publishes: ask the owner first.
- After `dist generate`, fix dist 0.34.0's template bug: `sed -i 's|uses: \$/.github/|uses: ./.github/|' .github/workflows/release.yml`.
- `allow-dirty = ["ci"]` stops `dist generate` from rewriting `release.yml` at all: to regenerate, drop that line from
  `dist-workspace.toml`, run `dist generate`, put the line back, then apply the fix above. The `custom-docker` job must grant every permission `docker.yml` asks for.
- After dependency changes, regenerate `licenses/THIRD-PARTY.md` (command in `licenses/about.toml`); CI checks it.

## Environment notes

- Building Typst from scratch uses a lot of RAM; a full parallel build was OOM-killed once.
  Use `cargo build -j 4` if a build gets killed (exit code 137).
- Do not put build output under `/tmp` (small tmpfs quota). Keep scratch builds in `target/`
  or `~/.cache`.
