# CLAUDE.md

Guidance for Claude when working in this repository.

## Project

`typst-for-web` (`tfw`): a Rust tool that turns Typst (`.typ`) files into a static website.
It is shared infrastructure for all of the owner's sites; the first one is romlab.dev.

- Architecture and decisions: `docs/ARCHITECTURE.md` (read it before touching `tfw-core`).
- Roadmap and progress: `PLAN.md`. Tick boxes as steps are finished.

## Working with the owner

- The owner does not program; the project is developed entirely with Claude.
- Talk to the owner in **Turkish**. Keep it short: what was done, then the next step.
- Phase 1 is split into small steps; after each, report in one line what works and what is next.
- Ask before starting a new phase.

## Language rules

| What | Language |
|---|---|
| Code, code comments, commit messages | English |
| User docs (`README.md`, `docs/`, `PLAN.md`) | Turkish |
| File and folder names | **English**, always |

## Core decision: no `typst-html`

- Do **not** depend on `typst` (the facade) or `typst-html`. Use `typst-library`, `typst-syntax`,
  `typst-eval`, `typst-realize`, `typst-layout`, `typst-svg`, `typst-kit` directly.
- HTML comes from our own converter, which walks realized content. Realization uses our own
  `Routines` table with no HTML native rules, so semantic elements survive realization.
- Unsupported elements and math fall back to `layout_frame` + `typst-svg` (inline SVG).
- All `typst-*` crates are pinned with `=x.y.z` (currently `=0.15.1`). Upgrades are deliberate,
  separate changes. Keep code touching Typst internals in one module (`tfw-core::engine`).

## Layout

```
crates/tfw-core   World, compile loop, content → HTML, SVG fallback
crates/tfw-site   site.toml, content scan, collections, templates, dist output
crates/tfw-cli    the `tfw` binary (new, build, dev)
examples/romlab   real example site
```

## Quality gates (every step)

```sh
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
```

- Every element mapping has an `insta` snapshot test: input `.typ` → expected HTML.
- Make a small commit after each meaningful step.

## Environment notes

- Building Typst from scratch uses a lot of RAM; a full parallel build was OOM-killed once.
  Use `cargo build -j 4` if a build gets killed (exit code 137).
- Do not put build output under `/tmp` (small tmpfs quota). Keep scratch builds in `target/`
  or `~/.cache`.
