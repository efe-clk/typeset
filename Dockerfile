# syntax=docker/dockerfile:1
#
# Builds typeset from this repository, builds a site with it and serves the
# result with Caddy (deploy/Caddyfile) on port 80. By default the site is
# the showcase; another one in this repository is chosen with
#   docker build --build-arg SITE=path/to/site .
#
# A site in its own repository uses the same three stages, with its own
# folder as the site and typeset built from this repository's source.

# The same version as rust-toolchain.toml.
FROM rust:1.99.1-slim-trixie AS typeset
# Building Typst uses a lot of memory; more jobs need more of it.
ARG JOBS=4
WORKDIR /src
COPY . .
# Cargo decides by modification times, and the cached target/ can be newer
# than the copied sources: typeset's own crates are rebuilt every time.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    find crates -name '*.rs' -exec touch {} + \
    && cargo build --release --locked -j "$JOBS" -p typeset-cli \
    && cp target/release/typeset target/release/tfw /usr/local/bin/

# Node.js runs the site's TypeScript and JavaScript build hooks (`[hooks]`).
FROM node:26-trixie-slim AS site
COPY --from=typeset /usr/local/bin/typeset /usr/local/bin/tfw /usr/local/bin/
WORKDIR /src
COPY . .
ARG SITE=examples/showcase
# The address the site is published at, if not `base_url` in site.toml
# (e.g. a Coolify build variable). Unset, site.toml decides. `TFW_BASE_URL`
# is the old name, read until 0.6.
ARG TYPESET_BASE_URL
ARG TFW_BASE_URL
RUN typeset build --root "$SITE" --out /dist --env production \
    && if [ -f /dist/_redirects.caddy ]; then \
         mv /dist/_redirects.caddy /redirects.caddy; \
       else \
         : > /redirects.caddy; \
       fi

FROM caddy:2.10-alpine
COPY deploy/Caddyfile /etc/caddy/Caddyfile
COPY --from=site /redirects.caddy /etc/caddy/redirects.caddy
COPY --from=site /dist /srv
EXPOSE 80
HEALTHCHECK --interval=30s --timeout=3s \
    CMD wget -q --spider http://127.0.0.1/ || exit 1
