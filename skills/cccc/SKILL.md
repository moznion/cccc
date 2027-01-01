---
name: cccc
description: "Measures the cognitive and cyclomatic complexity of source code with the cccc CLI. Use when asked to find the most complex or hardest-to-read functions, to check whether a change, branch or pull request made functions more complex, to choose complexity thresholds or write cccc.toml, or to gate or track code complexity in CI. Not for algorithmic (Big-O) time or space complexity, nor for profiling."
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
- `cargo install cccc-cli`, which needs a Rust toolchain and **cannot analyze
  Kotlin**
- a build from a clone of <https://github.com/moznion/cccc>

The commands below also use `git` and `jq`. They measure `src`: replace it with
the directory the project measures (look at its CI and scripts), or `.`.

## Reading the results

- **Exit codes:** `0` is success, `1` means that a function is over a threshold
  (the report is complete; this is not a crash), and `2` is a usage or
  configuration error, explained on stderr.
- **`cccc.toml`** in the current directory or above it applies to every run, so
  thresholds, excludes and the output format may come from there.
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

If this exits `2` because `cccc.toml` sets `violations = true`, copy that file
without the `violations` line to a temporary file and pass it with `--config`.

Then read each function before you say anything about it. Explain which
constructs cause the score (nesting usually costs the most), whether they come
from the problem itself or from how the code is written, and what would make it
easier to read, such as guard clauses, naming a condition, or separating two
jobs the function does.

**Do not split a function only to lower its number.** Pieces that make sense
only together are harder to follow than the original. A long flat `switch` or a
parser may be fine as it is; say so.

## Check a change

`scripts/compare.sh`, in the same directory as this file, compares every function
in the changed files with the commit the branch started from, including
uncommitted and untracked files. Stay in the directory where the project runs
`cccc`, and call the script by its full path:

```sh
bash "<directory of this SKILL.md>/scripts/compare.sh" --dir src
```

- `--base REV` names the target branch if it is not the default one of `origin`.
  `--base HEAD` checks only uncommitted work.
- If the project passes `--lang`, `--exclude` or `--ext` to `cccc`, add them after
  `--`.

It prints one line per function whose scores changed, with paths relative to the
repository root, and ends with the number of files and the commit compared.
Without that last line there is no result: fix the error it prints (often a base
that was not fetched) instead of reporting that nothing changed. `not read` and
`parse error` lines name files whose functions are missing or unreliable.

Report the `worse` functions, and the `new` ones that are complex for this
project, after reading the code. Functions are matched by file, name and nesting,
not by line, so take care with:

- `ambiguous`: several functions in the file share this name, such as methods of
  different classes, overloads or closures, and `cccc` does not tell them apart.
  The line lists the scores of all of them, in source order. Read the code to
  find out which one changed.
- Same-named functions are not listed when their scores are the same in the same
  order, even if they changed places. When one was only added, `new` may point at
  a neighbor of the same name.
- a `removed` and a `new` function that are really one, renamed or moved to
  another file: compare those two scores yourself
- a `removed` line has the line number of the old version

A higher score is a reason to look, not proof of a worse change. If the added
logic is needed and reads well, say that.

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
limit, and **write `cccc.toml` only after they agree**:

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
