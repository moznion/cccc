---
name: cccc
description: "Measures the cognitive and cyclomatic complexity of source code with the cccc CLI. Use when asked to find the most complex or hardest-to-read functions, to measure or explain the complexity of code, to choose complexity thresholds or write cccc.toml, or to gate or track code complexity in CI. Not for algorithmic (Big-O) time or space complexity, nor for profiling."
license: MIT
---

# Code complexity with cccc

`cccc` scores every function of a source tree: **cognitive** complexity
estimates how hard it is to follow, **cyclomatic** complexity counts its paths.
This file covers how to use the scores; `cccc --help` has the current options.

## Before you start

If `cccc --version` fails, do not install anything by yourself. Tell the user
the options, and let them choose:

- a prebuilt binary from <https://github.com/moznion/cccc/releases>
- `cargo install cccc-cli`, which needs a Rust toolchain and a C compiler, and
  **cannot analyze Kotlin**
- a build from a clone of <https://github.com/moznion/cccc>

Some commands below also use `jq`. They measure `src`: replace it with the
directory the project measures (look at its CI and scripts), or `.`.

## Reading the results

- **Exit codes:** `0` is success, `1` means that a function is over a threshold
  (the report is complete; this is not a crash), and `2` is a usage or
  configuration error, explained on stderr.
- **`cccc.toml`** (or `.cccc.toml`) in the current directory or above it applies
  to every run, so thresholds, excludes and the output format may come from there.
- **Nested functions** have their own score, which is not part of the outer
  function's. In the JSON they are under `children`, so walk them recursively:
  `.files[].functions[] | recurse(.children[]?)`.
- **Parse errors** make the figures of that file unreliable. Check
  `.summary.parse_error_files` in the JSON (absent when there are none), and
  name those files to the user instead of drawing conclusions from them.
- No output and exit `0` with `no matching files found` on stderr means that
  nothing was measured, not that the code is simple.

## Find the most complex functions

```sh
cccc --format simple --top-cognitive 10 src
```

To look at particular files, such as those you just changed, pass their paths
instead of `src`. Leave out those the project excludes: a pattern such as
`generated/**` does not match `src/generated/a.ts` when that path is given
directly.

If this exits `2` because `cccc.toml` sets `violations = true`, add
`--no-violations`. If `cccc --help` does not list that option, copy the file
without the `violations` line to a temporary file and pass it with `--config`.

Then read each function before you say anything about it. Explain which
constructs cause the score (nesting usually costs the most), whether they come
from the problem itself or from how the code is written, and what would make it
easier to read, such as guard clauses, naming a condition, or separating two
jobs the function does.

**Do not split a function only to lower its number.** Pieces that make sense
only together are harder to follow than the original. A long flat `switch` or a
parser may be fine as it is; say so.

## Choose thresholds

Look at the distribution before proposing numbers:

```sh
cccc --format json src | jq .summary
```

`p90`, `p95` and `max` describe the functions that matter; most functions are
trivial, so the median says little. Then list what a candidate would reject:

```sh
cccc --format simple --violations --max-cognitive 15 --max-cyclomatic 20 src
```

Propose either a limit near the current `max`, which passes today and stops
further growth, or a lower one (15 is a common cognitive limit) together with
the functions to fix first. Show the user the numbers and the functions over the
limit, and **write them to the config file only after they agree**. Add them to
the `cccc.toml` or `.cccc.toml` that applies, because a new file would replace its
settings; create `cccc.toml` only if there is none:

```toml
max-cognitive = 15
max-cyclomatic = 20
```

Exclude generated and vendored code with `exclude = ["generated/**"]`. Such a
pattern is relative to the measured directory.

Afterwards, `cccc --format simple --violations src` prints only the functions
over the limits, one per line, and nothing when all are within them.

## Monitor in CI

To add a CI gate or to record the trend over time, read
[references/ci.md](references/ci.md).
