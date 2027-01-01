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

Compares every function in the changed files with the commit the branch started
from, including uncommitted and untracked files. Run it as one bash command in
the directory where the project runs `cccc`, and set:

- `base`: the merge base with the target branch, or `HEAD` to check only
  uncommitted work
- `dir`: the directory to measure, relative to the current one
- any `--lang`, `--exclude` or `--ext` the project passes: add them to the `cccc`
  command

```sh
(
set -eu
tmp=$(mktemp -d)
trap 'if [ $? -ne 0 ]; then echo "error: the change was not compared" >&2; fi; rm -rf "$tmp"' EXIT
base=$(git merge-base origin/main HEAD)
dir=src
root=$(git rev-parse --show-toplevel)
prefix=$(git rev-parse --show-prefix)

git -C "$root" diff -M --name-status -z "$base" > "$tmp/changed"
git -C "$root" ls-files --others --exclude-standard -z > "$tmp/untracked"

# The base's files, outside the repository. `.git` makes cccc apply .gitignore.
mkdir -p "$tmp/before/.git/info"
GIT_INDEX_FILE="$tmp/index" git -C "$root" read-tree "$base"
GIT_INDEX_FILE="$tmp/index" git -C "$root" checkout-index -q -a --prefix="$tmp/before/"
exclude=$(git rev-parse --git-path info/exclude)
if [ -f "$exclude" ]; then cat "$exclude" > "$tmp/before/.git/info/exclude"; fi

# Both sides use the current config, without the keys that hide functions or
# make cccc exit with 1.
at=$(pwd -P)
until [ -f "$at/cccc.toml" ] || [ -f "$at/.cccc.toml" ] || [ "$at" = / ]; do at=$(dirname "$at"); done
config=/dev/null
for name in .cccc.toml cccc.toml; do if [ -f "$at/$name" ]; then config=$at/$name; fi; done
quote="[\"']?"
grep -vE "^[[:space:]]*${quote}(violations|min|max-cognitive|max-cyclomatic)${quote}[[:space:]]*=" \
  "$config" > "$tmp/config.toml" || [ $? -eq 1 ]

measure() { cccc --config "$tmp/config.toml" --format json --no-cache "$dir"; }
measure > "$tmp/after.json"
: > "$tmp/before.json"
if [ -e "$tmp/before/$prefix$dir" ]; then
  (cd "$tmp/before/$prefix" && measure) > "$tmp/before.json"
fi

jq -nr --arg prefix "$prefix" --rawfile changed "$tmp/changed" --rawfile untracked "$tmp/untracked" \
  --slurpfile before "$tmp/before.json" --slurpfile after "$tmp/after.json" '
  def names: split("\u0000")[:-1];
  # [old name, new name] of each changed file
  def renames: if length == 0 then empty
    elif .[0] | startswith("R") then .[1:3], (.[3:] | renames)
    else [.[1], .[1]], (.[2:] | renames) end;
  def from_root: reduce ($prefix + . | split("/")[]) as $part ([];
    if $part == "" or $part == "." then . elif $part == ".." then .[:-1] else . + [$part] end)
    | join("/");
  def named($outer): ($outer + [.name]) as $names
    | {fn: "\($names | join(" > ")) (\(.kind))", line, cog: .cognitive, cyc: .cyclomatic},
      (.children[]? | named($names));
  # The changed files of one side, under their new name
  def files($names): .[].files[] | .file = $names[.path | from_root] | select(.file);
  def functions($side): .file as $file | [.functions[] | named([])] as $fns
    | $fns[], ({fn: "(top-level code)", line: 1,
        cog: (.cognitive - ($fns | map(.cog) | add // 0)),
        cyc: (.cyclomatic - ($fns | map(.cyc) | add // 0))} | select(.cog + .cyc > 0))
    | . + {$side, $file};
  # Drops one function with the same scores for each one in $others.
  def minus($others): reduce $others[] as $o (.;
    (map(.cog == $o.cog and .cyc == $o.cyc) | index(true)) as $i
    | if $i then del(.[$i]) else . end);

  [$changed | names | renames] as $renames
  | (reduce $renames[] as [$old, $new] ({}; .[$old] = $new)) as $old_names
  | (reduce ($renames[][1], ($untracked | names[])) as $new ({}; .[$new] = $new)) as $new_names
  | [$before | files($old_names)] as $b_files | [$after | files($new_names)] as $a_files
  | ([($b_files[] | functions("before")), ($a_files[] | functions("after"))]
    | group_by([.file, .fn])[]
    | map(select(.side == "before")) as $b | map(select(.side == "after")) as $a
    | ($b | minus($a)) as $old | ($a | minus($b)) as $new
    | range([($old | length), ($new | length)] | max) as $i
    | $old[$i] as $o | $new[$i] as $n
    | [ (if $o == null then "new" elif $n == null then "removed"
         elif $n.cog > $o.cog or $n.cyc > $o.cyc then "worse" else "better" end),
        "\(($n // $o).file):\(($n // $o).line)", ($n // $o).fn,
        "cognitive \($o.cog // "-") -> \($n.cog // "-")",
        "cyclomatic \($o.cyc // "-") -> \($n.cyc // "-")" ]),
    ([$b_files[], $a_files[] | select(.parse_errors) | .file] | unique[] | ["parse error", .]),
    ["compared", "\([$b_files[], $a_files[] | .file] | unique | length) changed files"]
  | @tsv'
)
```

The last line says how many files were compared. Without it, or with an error,
there is no result: fix the cause (often a `base` that was not fetched) instead
of reporting that nothing changed.

Functions are matched by file, name and nesting, not by line, so code that only
moved within a file is not listed; neither is a function whose scores did not
change. Paths are relative to the repository root. Report the `worse` functions,
and the `new` ones that are complex for this project, after reading the code.
Take care with:

- a `removed` and a `new` function that are really one, renamed or moved to
  another file: compare those two scores yourself
- functions that share a name in one file (overloads, closures, methods of
  different types): they are paired in source order, so check that a pair is the
  same function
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
