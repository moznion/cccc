#!/bin/sh
# Builds the unified `cccc` binary for WebAssembly (target `wasm32-wasip1`),
# leaving it at target/wasm32-wasip1/release/cccc.wasm. Extra arguments are
# passed to `cargo build`.
#
# The tree-sitter grammars and Ruby's Prism are C, so the build needs a C
# toolchain for WASI: set WASI_SDK_PATH to an unpacked wasi-sdk
# (https://github.com/WebAssembly/wasi-sdk/releases). bindgen (for Prism)
# additionally needs a host libclang, as on every other target.
set -eu

: "${WASI_SDK_PATH:?set WASI_SDK_PATH to an unpacked wasi-sdk}"
sysroot="$WASI_SDK_PATH/share/wasi-sysroot"

# Stack of the module's one thread, reserved in its linear memory (runtimes
# back it with physical memory only as it is touched). Each file is analyzed on
# a stack cccc_core::guard allocates for it, so this one only has to hold what
# the CLI does with the reports: the 64 MiB its threads get for that on other
# targets (STACK_SIZE in crates/cccc-cli/src/lib.rs).
stack_size=$((64 * 1024 * 1024))

# wasi-sdk's clang finds its own sysroot; bindgen runs the host's libclang,
# which has to be told.
export CC_wasm32_wasip1="$WASI_SDK_PATH/bin/clang"
export AR_wasm32_wasip1="$WASI_SDK_PATH/bin/llvm-ar"
export BINDGEN_EXTRA_CLANG_ARGS_wasm32_wasip1="'--sysroot=$sysroot' -fvisibility=default"

# The linker flags go in CARGO_ENCODED_RUSTFLAGS, which separates flags with
# 0x1f, so a WASI_SDK_PATH with spaces stays in one piece. Cargo reads it
# instead of every other source of flags, so the caller's RUSTFLAGS are
# carried over into it.
sep="$(printf '\037')"
flags="${CARGO_ENCODED_RUSTFLAGS:-}"
if [ -z "$flags" ]; then
    # Split on whitespace only: without `set -f` a flag such as `lib[12]`
    # would also be expanded to the file names it matches.
    set -f
    for flag in ${RUSTFLAGS:-}; do
        flags="${flags:+$flags$sep}$flag"
    done
    set +f
fi
# ruby-prism-sys looks for wasi-libc's libwasi-emulated-mman under the library
# directory name of older wasi-sdk releases; point the linker at the current one.
for flag in -L "native=$sysroot/lib/wasm32-wasip1" -C "link-arg=-zstack-size=$stack_size"; do
    flags="${flags:+$flags$sep}$flag"
done
export CARGO_ENCODED_RUSTFLAGS="$flags"

rustup target add wasm32-wasip1
exec cargo build --release --locked --target wasm32-wasip1 -p cccc-cli "$@"
