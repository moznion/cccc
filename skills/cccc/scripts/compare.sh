#!/usr/bin/env bash
# Compares the complexity of the functions in the changed files with the commit
# the branch started from, including uncommitted and untracked files. Writes
# nothing to the repository.
set -euo pipefail

usage() {
  cat <<'EOF'
Usage: bash compare.sh [--base REV] [--dir DIR] [-- CCCC_OPTION...]

Run it in the directory where the project runs cccc. Needs cccc, git and jq.

  --base REV   Compare with the merge base of REV and HEAD; HEAD checks only
               uncommitted work (default: origin's default branch)
  --dir DIR    What to measure, relative to the current directory (default: .)
  CCCC_OPTION  Options that select files: --lang, --exclude-lang, --exclude, --ext
EOF
}

base=
dir=.
while [ $# -gt 0 ]; do
  case $1 in
    --base | --dir)
      if [ -z "${2:-}" ]; then echo "error: $1 needs a value" >&2; exit 2; fi
      if [ "$1" = --base ]; then base=$2; else dir=$2; fi
      shift 2 ;;
    -h | --help) usage; exit ;;
    --) shift; break ;;
    *) echo "error: unknown argument: $1" >&2; usage >&2; exit 2 ;;
  esac
done

tmp=$(mktemp -d)
trap 'if [ $? -ne 0 ]; then echo "error: the change was not compared" >&2; fi; rm -rf "$tmp"' EXIT
if [ -z "$base" ]; then
  base=$(git symbolic-ref -q --short refs/remotes/origin/HEAD) || base=origin/main
fi
base=$(git merge-base "$base" HEAD)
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

measure() { cccc --config "$tmp/config.toml" --format json --no-cache "$@" -- "$dir"; }
measure "$@" > "$tmp/after.json"
: > "$tmp/before.json"
if [ -e "$tmp/before/$prefix$dir" ]; then
  (cd "$tmp/before/$prefix" && measure "$@") > "$tmp/before.json"
fi

jq -nr --arg base "$(git rev-parse --short "$base")" --arg prefix "$prefix" \
  --rawfile changed "$tmp/changed" --rawfile untracked "$tmp/untracked" \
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
  def scores: [.cog, .cyc];
  # Whether the functions of $old are in the input with the same scores and in
  # the same order. Then emits the others, else nothing.
  def added_to($old): reduce .[] as $f ({old: $old, added: []};
      if .old != [] and (.old[0] | scores) == ($f | scores) then .old |= .[1:] else .added += [$f] end)
    | select(.old == []) | .added;
  def change($o; $n): ($n // $o) as $f
    | [ (if $o == null then "new" elif $n == null then "removed"
         elif $n.cog > $o.cog or $n.cyc > $o.cyc then "worse" else "better" end),
        "\($f.file):\($f.line)", $f.fn,
        "cognitive \($o.cog // "-") -> \($n.cog // "-")",
        "cyclomatic \($o.cyc // "-") -> \($n.cyc // "-")" ];
  def list(f): map(f | tostring) | join(",");
  # Several functions of one name cannot be told apart, so unless only new ones
  # were added, all their scores are shown instead of a guess.
  def compare($old; $new):
    if $new == [] then change($old[]; null)
    elif ($old | length) == 1 and ($new | length) == 1 then
      select(($old[0] | scores) != ($new[0] | scores)) | change($old[0]; $new[0])
    else ([$new | added_to($old)][0]) as $added
      | if $added then change(null; $added[])
        else ["ambiguous", "\($new[0].file):\($new[0].line)", $new[0].fn,
          "cognitive \($old | list(.cog)) -> \($new | list(.cog))",
          "cyclomatic \($old | list(.cyc)) -> \($new | list(.cyc))",
          "lines \($old | list(.line)) -> \($new | list(.line))"] end
    end;

  [$changed | names | renames] as $renames
  | (reduce $renames[] as [$old, $new] ({}; .[$old] = $new)) as $old_names
  | (reduce ($renames[][1], ($untracked | names[])) as $new ({}; .[$new] = $new)) as $new_names
  | [$before | files($old_names)] as $b_files | [$after | files($new_names)] as $a_files
  | ([($b_files[] | functions("before")), ($a_files[] | functions("after"))]
    | group_by([.file, .fn])[]
    | compare(map(select(.side == "before")); map(select(.side == "after")))),
    ([$b_files[], $a_files[] | select(.parse_errors) | .file] | unique[] | ["parse error", .]),
    ["compared", "\([$b_files[], $a_files[] | .file] | unique | length) changed files with \($base)"]
  | @tsv'
