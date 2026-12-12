# Compatibility Policy

Starting with **1.0.0**, Typeset follows [Semantic Versioning 2.0.0](https://semver.org/).

## Public surface and version guarantees

Everything marked `kararlı` / `stable` in [Public Surface](reference/surface.md) is part of the frozen 1.0 contract: CLI commands and flags, exit codes, environment variables, folder layout, `site.toml` / `theme.toml` / `_collection.toml` / `_from_data.toml` / `typeset.lock` keys, frontmatter fields, `@typeset/web` exports, template variables and filters, hook environment contract, and TypeScript virtual modules. Snapshot tests guard this surface on every CI run.

| Release | Example | Guarantee |
|---|---|---|
| **Patch** | `1.0.0 → 1.0.1` | Bug fixes and security fixes only. No changes to the stable surface. |
| **Minor** | `1.0.0 → 1.1.0` | Backward-compatible features, options, and optional fields. No breaking changes to the stable surface. |
| **Major** | `1.x → 2.0.0` | May include breaking changes. Every breaking change keeps the old path working with a deprecation warning for at least one major cycle and ships with a migration guide in [CHANGELOG.md](../../CHANGELOG.md). |

Items marked `internal` (exact prose of human-facing diagnostics, `.typeset/` cache internals, hashed asset paths under `/assets/`, internal HTML of built-in templates) are outside this guarantee.

## Typst and toolchain upgrades

- **Typst upgrades** ship in **minor** releases. Any change in Typst's own layout, math output, or standard library behavior is documented in `CHANGELOG.md`.
- **TypeScript (`tsc`)** and **`rolldown`** upgrades ship in minor releases when backward-compatible.
- Adding a new accessibility or lint warning is not considered a breaking change (sites using `--strict` may see new warnings when upgrading).

## Supported platforms

- **Linux `x86_64` (`x86_64-unknown-linux-gnu`)**
- **Linux `ARM64` (`aarch64-unknown-linux-gnu`)**

Prebuilt binaries and `ghcr.io/efe-clk/typeset` Docker images are built and tested for these two Linux targets. macOS and Windows are out of scope.
