# {name}

A theme for [typeset](https://github.com/efe-clk/typeset) sites.

## Install

```sh
typeset theme add <address of this repository>
```

## Settings

Set them in `site.toml`, below `[theme.options]`. This table is made with
`typeset theme info {name}`.

| Setting | Type | Default | Description |
|---|---|---|---|
| `accent` | color | `"#3b5bdb"` | The colour of links |
| `show_home_link` | bool | `true` | A link to the home page below every page |

## Develop

```sh
typeset theme check   # in the theme's folder, before publishing
```
