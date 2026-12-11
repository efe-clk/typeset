#!/usr/bin/env bash
# Puts TypeScript's compiler for each architecture of the typeset image into
# docker/context/<arch>/typescript/, where docker/typeset.Dockerfile copies it
# from. The version, URLs and SHA-512 checksums are read from
# crates/typeset-assets/src/typescript.rs, so they are only written there.
set -euo pipefail
cd "$(dirname "$0")/.."
source=crates/typeset-assets/src/typescript.rs
version=$(grep -oP 'pub const VERSION: &str = "\K[^"]+' "$source")
for pair in amd64:x64 arm64:arm64; do
  arch=${pair%%:*}
  npm=${pair#*:}
  url=$(grep -oP "\"\Khttps://registry\.npmjs\.org/@typescript/typescript-linux-$npm/[^\"]+" "$source")
  sha=$(grep -A1 -F "$url" "$source" | grep -oP '[0-9a-f]{128}')
  target="docker/context/$arch/typescript"
  rm -rf "$target"
  mkdir -p "$target"
  curl -fsSL "$url" -o "$target.tgz"
  echo "$sha  $target.tgz" | sha512sum -c --quiet
  tar -xzf "$target.tgz" -C "$target" --strip-components=1 package/lib package/LICENSE
  rm "$target.tgz"
  test -x "$target/lib/tsc"
done
echo "$version" > docker/context/typescript-version
echo "TypeScript $version for amd64 and arm64"
