#metadata((
  title: "Installation",
  weight: 1,
  date: datetime(year: 2026, month: 12, day: 4),
  summary: "Installing tfw and starting a site.",
  tags: ("installation", "commands"),
  translation_key: "install",
))<frontmatter>

On Linux and macOS:

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/efe-clk/typst-for-web/releases/latest/download/tfw-cli-installer.sh | sh
```

On Windows (PowerShell):

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/efe-clk/typst-for-web/releases/latest/download/tfw-cli-installer.ps1 | iex"
```

Then:

/ `tfw new my-site`: Starts a new site.
/ `tfw dev`: Shows it at `http://localhost:1111` and reloads on save.
/ `tfw build`: Builds it into `dist/`.
