#!/bin/sh
# Builds the unified `cccc` binary for WebAssembly (target `wasm32-wasip1`),
# leaving it at target/wasm32-wasip1/release/cccc.wasm. Extra arguments are
# passed to `cargo build`. What the build needs is described in wasm-env.sh.
set -eu

. "$(dirname "$0")/wasm-env.sh"

exec cargo build --release --locked --target wasm32-wasip1 -p cccc-cli "$@"
