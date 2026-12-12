#metadata((
  title: "Compatibility Policy",
  summary: "Frozen 1.0 public surface, SemVer guarantees, and Typst upgrade policy.",
  weight: 30,
  translation_key: "compatibility",
))<frontmatter>

#import "@typeset/theme:0.1.0": note

= Semantic Versioning (1.0+)

Starting with `1.0.0`, Typeset follows Semantic Versioning for its frozen public surface:

- *Patch (`1.0.x`):* bug fixes, security fixes, and performance improvements with no breaking changes.
- *Minor (`1.x.0`):* backwards-compatible features, new config keys, new CLI flags, and Typst compiler upgrades.
- *Major (`2.0.0`):* breaking changes to the public surface—always accompanied by a migration guide and at least one major release cycle of deprecation warnings.

= Frozen Public Surface

The following contracts are snapshot-tested and guaranteed stable across `1.x`:

- CLI subcommands, flags, `--format json` fields, and exit codes (`0`, `1`, `2`).
- Configuration schemas (`site.toml`, `theme.toml`, `typeset.lock`, `_collection.toml`, `_from_data.toml`, and `[schema]` types).
- Built-in frontmatter fields and `@typeset/web:0.1.0` exports.
- Template lookup order, `@theme/` and `@typeset/` inheritance prefixes, documented template variables/functions, and `base.html` blocks (`head`, `main`).
- Hook environment variables (`TYPESET_*`) and the `typeset/hooks` helper module.
- Browser JS modules (`typeset`, `typeset/data/*`, `typeset/islands/*`) and CSS island state attributes (`data-island`, `data-island-ready`, `data-island-error`).

#note[
  Human-readable diagnostic wording, `.typeset/` cache internals, content-hashed asset filenames, and template variables prefixed with `__` are internal and may change between releases.
]

= Typst Compiler Upgrades

Typeset embeds a pinned Typst version (inspectable via `typeset info`). Upgrading Typst is a minor release, with any syntax or HTML/MathML output changes explicitly documented in `CHANGELOG.md`.
