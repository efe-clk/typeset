#metadata((
  title: "Deployment",
  summary: "Publish dist/ on any static host, Docker with Caddy, Coolify, or offline CI pipelines.",
  weight: 50,
  translation_key: "deployment",
))<frontmatter>

#import "@typeset/theme:0.1.0": warning

= Static Output

`typeset build` writes a completely static site to `dist/`. Upload `dist/` to Cloudflare Pages, Netlify, GitHub Pages, S3, Nginx, or Caddy.

If the site lives under a subpath, set `base_url` accordingly:

```toml
base_url = "https://example.com/docs/"
```

= Docker and Caddy

The official Docker image `ghcr.io/efe-clk/typeset:1` ships with Typeset, TypeScript, and Node.js preinstalled. A multi-stage `Dockerfile` builds the site and serves it with Caddy, applying immutable caching for `/assets/`, HTTP 301 redirects from `_redirects.caddy`, and strict security headers (`Content-Security-Policy`).

```sh
docker build --build-arg SITE=examples/docs -t typeset-docs .
docker run -p 8080:80 typeset-docs
```

= Offline and Reproducible Builds

Vendor external Typst packages into the repository so CI and Docker builds require zero network access:

```sh
typeset vendor
typeset build --offline --strict
```

#warning(title: [Strict CSP])[
  The default Caddyfile blocks inline `<script>` tags. Always place scripts under `assets/` and attach them via `script()` or `island()`, and pass structured values via `data()`.
]
