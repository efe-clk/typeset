# Deployment

`typeset build` writes the complete static site to `dist/`, which any static host can serve. The recommended setup is Docker with Caddy using the provided `Dockerfile` and [`deploy/Caddyfile`](../../deploy/Caddyfile).

## Pre-deploy checklist

- Set `base_url` in `site.toml` to your production URL (`https://example.com`). Feeds, sitemaps, canonical URLs, and Open Graph metadata depend on it.
- Run `typeset check --strict` to verify zero errors and zero warnings (links, schemas, types, accessibility).
- Run `typeset build` followed by `typeset preview` to verify redirects and per-language 404 pages locally.

## What is inside `dist/`

| Path | Contents |
|---|---|
| `index.html`, `posts/first/index.html`… | Rendered HTML pages |
| `assets/…` | Bundled, minified, content-hashed CSS and JS assets |
| `posts/atom.xml`, `rss.xml`, `feed.json` | Syndication feeds |
| `sitemap.xml`, `robots.txt` | Search engine metadata |
| `404.html` (and `/<lang>/404.html`) | Not-found pages |
| `pagefind/…` | Client-side search index and UI |
| `_redirects.caddy` | Redirect rules for `aliases` (consumed by Caddy, not served publicly) |

## Docker and Caddy

For a standalone site repository, use the prebuilt multi-arch image `ghcr.io/efe-clk/typeset:1` (Linux `x86_64` and `ARM64`). It ships with `typeset`, `/usr/share/typeset/Caddyfile`, `tsc`, and Node.js (for TypeScript hooks and Vue/Svelte/Solid islands):

```dockerfile
# syntax=docker/dockerfile:1
FROM ghcr.io/efe-clk/typeset:1 AS typeset

FROM typeset AS site
ARG TYPESET_BASE_URL
COPY . /site
RUN typeset build --root /site --out /dist --env production \
    && if [ -f /dist/_redirects.caddy ]; then \
         mv /dist/_redirects.caddy /redirects.caddy; \
       else \
         : > /redirects.caddy; \
       fi

FROM caddy:2.10-alpine
COPY --from=typeset /usr/share/typeset/Caddyfile /etc/caddy/Caddyfile
COPY --from=site /redirects.caddy /etc/caddy/redirects.caddy
COPY --from=site /dist /srv
EXPOSE 80
HEALTHCHECK --interval=30s --timeout=3s \
    CMD wget -q --spider http://127.0.0.1/ || exit 1
```

- **Image tags:** `typeset:1` tracks the latest compatible 1.x release ([Compatibility Policy](compatibility.md)). Use `typeset:1.0` for patch-only updates or `typeset:1.0.0` to pin an exact version.
- **`.dockerignore`:** exclude `.git`, `dist`, `.typeset`, and `node_modules`.
- **npm packages:** commit `package.json` and `package-lock.json` (not `node_modules/`); `typeset build` restores `node_modules/` from the lock file without Node.js.
- **Caddy defaults (`deploy/Caddyfile`):** zstd/gzip compression, 1-year `immutable` cache headers for fingerprinted assets, `no-cache` for HTML/feeds, strict `Content-Security-Policy` (`'self'`, no inline scripts, `'wasm-unsafe-eval'` for Pagefind), security headers, real 301 redirects from `_redirects.caddy`, and per-language 404 fallback.

## Coolify

1. Add a new Git repository resource with **Build Pack: Dockerfile** and **Port: 80**.
2. Behind a **Cloudflare Tunnel** (where Cloudflare terminates HTTPS), configure the Coolify domain with `http://` to avoid a redirect loop with Traefik.
3. Pass `TYPESET_BASE_URL` as a build variable if the deployment URL differs from `site.toml`.

## Offline builds: `typeset vendor`

To build without network access to Typst Universe:

```sh
typeset vendor
git add vendor/packages
typeset build --offline
```

`typeset vendor` compiles every page (including drafts), copies every used Typst package (and transitive dependencies) into `vendor/packages/`, and reports unused vendored packages.

## Reproducible builds

Given identical inputs and the same Typeset version, `typeset build` produces byte-for-byte identical output regardless of thread count (`-j`). Set `SOURCE_DATE_EPOCH` (Unix seconds) to fix the build timestamp for draft/future cutoffs and feed dates. Avoid `--system-fonts` for reproducible output; place custom fonts in `fonts/`.
