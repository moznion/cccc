#!/bin/sh
# Copies wasi-sdk (the C toolchain .github/scripts/build-wasm.sh needs) out of
# its official container image into the directory given as $1, which must not
# exist yet. The image, pinned by tag and digest, is the one named in
# ci/wasi-sdk/Dockerfile. Needs Docker; the SDK runs on a Linux host of
# the architecture Docker pulls for.
set -eu

dest="${1:?usage: install-wasi-sdk.sh <directory>}"
image="$(sed -n 's/^FROM //p' "$(dirname "$0")/../../ci/wasi-sdk/Dockerfile")"

container="$(docker create "$image")"
trap 'docker rm "$container" > /dev/null' EXIT
docker cp "$container:/opt/wasi-sdk" "$dest"
