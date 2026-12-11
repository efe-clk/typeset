#metadata((
  title: "Installation",
  weight: 1,
  date: datetime(year: 2026, month: 12, day: 4),
  summary: "Installing Typeset and starting a site.",
  tags: ("installation", "commands"),
  translation_key: "install",
))<frontmatter>

On Linux:

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/efe-clk/typeset/releases/latest/download/typeset-cli-installer.sh | sh
```

Then:

/ `typeset create my-site`: Starts a new site.
/ `typeset dev`: Shows it at `http://localhost:1111` and reloads on save.
/ `typeset build`: Builds it into `dist/`.
