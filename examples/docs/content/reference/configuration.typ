#metadata((
  title: "Configuration",
  summary: "site.toml sections, profiles, environment variables, and build hooks.",
  weight: 10,
  translation_key: "configuration",
))<frontmatter>

#import "@typeset/theme:0.1.0": note

= Core `site.toml`

Every site begins with a validated `site.toml` at the repository root. Unknown or misspelled keys fail the build immediately with exact line numbers.

```toml
schema_version = 1
title = "My Site"
base_url = "https://example.com"
default_lang = "en"
languages = ["en", "tr"]

[theme]
name = "docs"

[theme.options]
accent = "#0f6b63"
toc = true

[build]
minify = true
search = true
math = "mathml"
```

= Profiles and Environment Variables

Define environment-specific overrides under `[env.<name>]` (`production` for `typeset build`, `development` for `typeset dev`, or custom profiles via `--env staging`):

```toml
[env.staging]
base_url = "https://staging.example.com"
build = { drafts = true }
```

Any key can also be overridden via `TYPESET_`-prefixed environment variables using `__` for nested tables:

```sh
TYPESET_BASE_URL=https://preview.example.com \
TYPESET_BUILD__MINIFY=false \
typeset build
```

Precedence order: CLI flags > environment variables > active profile > `site.toml` > defaults.

= Build Hooks (`[hooks]`)

Run external shell scripts, compiled binaries, or TypeScript modules before (`pre_build`) or after (`post_build`) compilation:

```toml
[hooks]
pre_build = ["scripts/fetch-data.sh"]
post_build = ["hooks/stats.ts"]
timeout = 60
```

#note[
  Hooks run in isolated child processes, communicate exclusively via `TYPESET_*` variables and `TYPESET_OUT`, and can be skipped anytime with `--no-hooks`.
]
