# syntax=docker/dockerfile:1
#
# The `tfw` image (ghcr.io/efe-clk/tfw): the released Linux binary on a
# small Debian, for building sites in Docker without compiling tfw. Built by
# .github/workflows/docker.yml from the binaries of a release, which it puts
# in docker/context/<arch>/ (`typeset` and its old name `tfw`), with
# TypeScript (docker/typescript.sh).
# Nothing runs inside the image while it is built, so both architectures
# build without emulation.
#
# A site's Dockerfile builds with it and serves the result with Caddy:
#   FROM ghcr.io/efe-clk/tfw:0.5 AS site
#   COPY . /site
#   RUN typeset build --root /site --out /dist --env production
# The Caddyfile tfw's sites use is in /usr/share/tfw/Caddyfile.

FROM debian:trixie-slim
ARG TARGETARCH
# TypeScript's compiler, put in docker/context/ by docker/typescript.sh:
# scripts are checked and compiled without downloading it.
ARG TYPESCRIPT_VERSION
COPY docker/context/${TARGETARCH}/typeset docker/context/${TARGETARCH}/tfw /usr/local/bin/
COPY docker/context/${TARGETARCH}/typescript /usr/local/share/tfw/typescript/${TYPESCRIPT_VERSION}
COPY deploy/Caddyfile /usr/share/tfw/Caddyfile
COPY README.md CHANGELOG.md licenses/THIRD-PARTY.md licenses/FONTS.md /usr/share/doc/tfw/
WORKDIR /site
ENTRYPOINT ["typeset"]
CMD ["--help"]
