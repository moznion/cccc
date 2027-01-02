# Working on cccc

For agents and people who change this repository. How to use the `cccc` command
is in [README.md](README.md).

`cccc` measures the cognitive and cyclomatic complexity of source code in many
languages with one binary.

## Layout

| Path | Responsibility |
|---|---|
| `crates/cccc-core` | The scoring engine, the intermediate representation (IR) it scores, and the report types. Knows no language. |
| `crates/cccc-<lang>` | One adapter per language or language family: parses source and lowers it to the IR. No scoring, no CLI dependencies. |
| `crates/cccc-clike`, `crates/cccc-lisp-kit` | Code shared by several adapters. |
| `crates/cccc-cli` | The `cccc` binary: options, `cccc.toml`, file discovery, cache and output. `src/lang.rs` lists the languages. |

A change that applies to one language belongs in its adapter, not in the engine
or the CLI. To add a language, follow
[docs/ADDING_A_LANGUAGE.md](docs/ADDING_A_LANGUAGE.md); it also describes the IR.

## Checks

Run these before opening a pull request. CI runs them too, and warnings fail it.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets --all-features
```

While working, test only the crate you change: `cargo test -p cccc-go`.

Some changes need more:

- **Features or dependencies of `cccc-cli`:** also run
  `cargo test -p cccc-cli --no-default-features` and the same with
  `--features raku`. The crates.io release has no Kotlin, because its grammar is a
  git dependency.
- **Threads, processes, file access or stack use:** the WebAssembly build has no
  threads, cannot start processes and has a small call stack.
  Build it with `.github/scripts/build-wasm.sh`, run the module with `wasmtime`,
  and compare its report with that of the native binary, as the `wasm` job in
  `.github/workflows/cross-build.yml` does. `.github/scripts/test-wasm.sh` tests
  only `cccc-raku`. Both scripts need `WASI_SDK_PATH`.
- **Parsing or lowering:** each adapter has fuzz targets in `fuzz/`, which need
  `cargo-fuzz` and a nightly toolchain. CI runs the affected targets.
- **`skills/cccc/` or the `Agent skill` section of `README.md`:** also run
  `.github/scripts/check-skill.sh target/debug/cccc` (needs `jq`, after building
  `cccc`).

## Rules

- **Scores are the product.** A different score for the same source can break the
  CI gate of a user. Change one only on purpose, with a test that shows the
  source and the expected score, and update "Metric rules" in the README.
- **Start a bug fix with a test that fails.** Adapter tests are in the crate's
  `src/`, CLI tests in `crates/cccc-cli/tests/`.
- **Never panic on input.** Release builds abort on a panic, so one bad file would
  end the whole run. Lower what could be parsed and report the rest as parse
  errors.
- **Enter an adapter through `cccc_core::guard::analyze`** (`cccc_lisp_kit` does
  it for the Lisps). It keeps deeply nested source from overflowing the stack.
- **Keep the documentation in step.** An option, config key or output field that
  changes also changes in the README. Describe what `cccc` does now, without
  history or plans.
- Write code comments, documentation, commit messages and pull requests in
  English.

## Pitfalls

- The results cache is tied to the version of `cccc`, not to its code. Compare
  scores between two local builds with `--no-cache`.
- `.github/scripts/publish-crates.sh` edits `crates/cccc-cli/Cargo.toml` in place,
  even with `--dry-run`. Do not commit that edit.
- The `fuzz/` directories are not part of the workspace and have their own
  `Cargo.lock`.

## Commits and releases

- Use [Conventional Commits](https://www.conventionalcommits.org/) with the area as
  the scope, such as `fix(vb): ...` or `feat(cli): ...`. The title of a pull
  request becomes its line in the changelog.
- Do not edit `CHANGELOG.md`, the workspace version in `Cargo.toml`, or the
  versions of the `cccc-*` dependencies. tagpr updates them in its release pull
  request, and merging that pull request publishes a release.
