#!/bin/sh
# Downloads the pinned wasi-sdk (the C toolchain .github/scripts/build-wasm.sh
# needs) for an x86_64 Linux runner, verifies its checksum, and unpacks it into
# the directory given as $1.
set -eu

dest="${1:?usage: install-wasi-sdk.sh <directory>}"
version=35.0
sha256=92848e3c1e3ba924d88489232ab916af7e7ff143ae9dd5f0e437ee0ba4e88d72

archive="$(mktemp)"
trap 'rm -f "$archive"' EXIT
curl -sSfL --retry 3 -o "$archive" \
    "https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-${version%%.*}/wasi-sdk-$version-x86_64-linux.tar.gz"
echo "$sha256  $archive" | sha256sum -c -
mkdir -p "$dest"
tar -xzf "$archive" -C "$dest" --strip-components=1
