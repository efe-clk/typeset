#!/bin/sh
# Runs every test of Typst's own test suite through typeset (PLAN 8.3): none may
# crash typeset or hang. Typst's expected results are not compared; errors are
# fine. Run from the repository root:
#
#     scripts/typst-suite.sh            # all tests
#     scripts/typst-suite.sh math/      # only files whose path contains this
#
# The suite is fetched once into target/typst-suite, for the Typst version
# typeset is pinned to.
set -eu

version=$(sed -n 's/^typst-library = "=\(.*\)"$/\1/p' Cargo.toml)
dir=target/typst-suite

if [ ! -d "$dir/tests/suite" ]; then
    rm -rf "$dir"
    # Only the tests folder of the repository.
    git clone --quiet --depth 1 --branch "v$version" --filter=blob:none --sparse \
        https://github.com/typst/typst.git "$dir"
    git -C "$dir" sparse-checkout set tests
fi

# The suite reads images, fonts and data from `/assets`.
if [ ! -d "$dir/assets" ]; then
    rm -rf "$dir/dev-assets"
    git clone --quiet --depth 1 --branch "v$version" \
        https://github.com/typst/typst-dev-assets.git "$dir/dev-assets"
    mv "$dir/dev-assets/files" "$dir/assets"
    rm -rf "$dir/dev-assets"
fi

# The suite's `@test/name:version` packages, laid out as typeset looks for them.
if [ ! -d "$dir/packages" ]; then
    for package in "$dir"/tests/packages/*-*; do
        base=$(basename "$package")
        name=${base%-*}
        mkdir -p "$dir/packages/test/$name"
        cp -r "$package" "$dir/packages/test/$name/${base##*-}"
    done
fi

TYPST_SUITE="$(pwd)/$dir" TYPST_SUITE_FILTER="${1:-}" \
    cargo test --locked -p typeset-typst --test typst_suite -- --ignored --nocapture
