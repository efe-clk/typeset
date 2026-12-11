# syntax=docker/dockerfile:1
#
# The `typeset` image (ghcr.io/efe-clk/typeset): the released Linux binary
# on a small Debian with Node.js, for building sites in Docker without compiling typeset. Built by
# .github/workflows/docker.yml from the binaries of a release, which it puts
# in docker/context/<arch>/ (`typeset` and its old name `tfw`), with
# TypeScript (docker/typescript.sh).
# Nothing runs inside the image while it is built, so both architectures
# build without emulation.
#
# A site's Dockerfile builds with it and serves the result with Caddy:
#   FROM ghcr.io/efe-clk/typeset:0.5 AS site
#   COPY . /site
#   RUN typeset build --root /site --out /dist --env production
# The Caddyfile typeset's sites use is in /usr/share/typeset/Caddyfile.

# Node.js's official image is Debian too: TypeScript and JavaScript build
# hooks (`[hooks]`) find `node` in it. Its current LTS line, pinned to the
# major version.
FROM node:26-trixie-slim
ARG TARGETARCH
# TypeScript's compiler, put in docker/context/ by docker/typescript.sh:
# scripts are checked and compiled without downloading it.
ARG TYPESCRIPT_VERSION
COPY docker/context/${TARGETARCH}/typeset docker/context/${TARGETARCH}/tfw /usr/local/bin/
COPY docker/context/${TARGETARCH}/typescript /usr/local/share/typeset/typescript/${TYPESCRIPT_VERSION}
COPY deploy/Caddyfile /usr/share/typeset/Caddyfile
COPY README.md CHANGELOG.md licenses/THIRD-PARTY.md licenses/FONTS.md /usr/share/doc/typeset/
WORKDIR /site
ENTRYPOINT ["typeset"]
CMD ["--help"]
