#!/bin/sh
# Runs the tests of cccc-raku, the one adapter with code of its own for
# WebAssembly, on `wasm32-wasip1`. Extra arguments are passed to `cargo test`.
# Needs what build-wasm.sh does, plus wasmtime.
set -eu

. "$(dirname "$0")/wasm-env.sh"

# The 200 levels of the deep-nesting test come close to what wasmtime's default
# call stack holds (about 250), so the limit is raised to leave a margin.
export CARGO_TARGET_WASM32_WASIP1_RUNNER="wasmtime run -W max-wasm-stack=8388608"

# Link time optimization of the test binary takes minutes and is the one thing
# no cache can keep, so the tests go without it: unlike the released module,
# they are built crate by crate. CI runs that module itself on deeply nested
# code and on the whole repository (the `wasm` job of cross-build.yml).
export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16

exec cargo test --release --locked --target wasm32-wasip1 -p cccc-raku "$@"
