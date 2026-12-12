#metadata((
  title: "Commands",
  summary: "CLI subcommands, flags, and exit codes.",
  weight: 20,
  translation_key: "commands",
))<frontmatter>

#import "@typeset/web:0.1.0": data-file

= Command Overview

The table below is generated directly from `data/commands.toml` via `data-file("commands")`:

#table(
  columns: (auto, 1fr),
  table.header([*Command*], [*Purpose*]),
  ..data-file("commands").items.map(cmd => (raw(cmd.name), cmd.en)).flatten(),
)

= Common Flags

- `--strict`: fail with exit code `1` if any warning is emitted.
- `--offline`: forbid network access during build or check.
- `--env <name>`: select a `[env.<name>]` profile from `site.toml`.
- `--report`: print a per-page script and island size report after `typeset build`.
- `--format json`: emit structured machine-readable output.
- `--no-hooks`: skip `[hooks]` commands.

= Exit Codes

#table(
  columns: (auto, 1fr),
  table.header([*Code*], [*Meaning*]),
  [`0`], [Success],
  [`1`], [Build error (or warning when `--strict` is set)],
  [`2`], [Configuration or CLI usage error],
)
