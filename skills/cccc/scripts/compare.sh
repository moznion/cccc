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
if [ "$(git -C "$dir" rev-parse --show-toplevel)" != "$root" ]; then
  echo "error: $dir is not in the repository $root" >&2
  exit 1
fi
under=$(git -C "$dir" rev-parse --show-prefix) # empty, or ends with a slash

# Copies standard input to the file $1.
put() { mkdir -p "$(dirname "$1")" && cat > "$1"; }

# Copy the two versions of the changed files. An old version gets the new name,
# so that a renamed file is compared with itself, and is read without filters,
# which might download it.
mkdir "$tmp/before" "$tmp/after"
git -C "$root" diff -M --raw --no-abbrev -z "$base" > "$tmp/changed"
git -C "$root" ls-files --others --exclude-standard -z > "$tmp/untracked"
while IFS= read -r -d '' change; do
  IFS= read -r -d '' file
  case $change in *" R"*) IFS= read -r -d '' file ;; esac
  case $file in "$under"*) ;; *) continue ;; esac
  read -r mode _ blob _ <<< "$change"
  case $mode in :100*) git -C "$root" cat-file blob "$blob" | put "$tmp/before/$file" ;; esac
  printf '%s\0' "$file" >> "$tmp/untracked"
done < "$tmp/changed"
while IFS= read -r -d '' file; do
  case $file in "$under"*) ;; *) continue ;; esac
  if [ -f "$root/$file" ] && [ ! -L "$root/$file" ]; then put "$tmp/after/$file" < "$root/$file"; fi
done < "$tmp/untracked"

# Both sides use the current ignore files. `.git` makes cccc apply .gitignore.
exclude=$(git rev-parse --git-path info/exclude)
for side in before after; do
  mkdir -p "$tmp/$side/$under"
  find "$tmp/$side" -type d -print0 | while IFS= read -r -d '' copy; do
    for name in .gitignore .ignore; do
      rm -f "$copy/$name"
      original=$root${copy#"$tmp/$side"}/$name
      if [ -f "$original" ]; then put "$copy/$name" < "$original"; fi
    done
  done
  mkdir -p "$tmp/$side/.git/info"
  if [ -f "$exclude" ]; then put "$tmp/$side/.git/info/exclude" < "$exclude"; fi
done

# Both sides use the current config, without the keys that hide functions or
# make cccc exit with 1.
at=$(pwd -P)
until [ -f "$at/cccc.toml" ] || [ -f "$at/.cccc.toml" ] || [ "$at" = / ]; do at=$(dirname "$at"); done
config=/dev/null
for name in .cccc.toml cccc.toml; do if [ -f "$at/$name" ]; then config=$at/$name; fi; done
quote="[\"']?"
grep -vE "^[[:space:]]*${quote}(violations|min|max-cognitive|max-cyclomatic)${quote}[[:space:]]*=" \
  "$config" > "$tmp/config.toml" || [ $? -eq 1 ]

for side in before after; do
  cccc --config "$tmp/config.toml" --format json --no-cache "$@" -- "$tmp/$side/$under" \
    > "$tmp/$side.json" 2>> "$tmp/errors" || { cat "$tmp/errors" >&2; exit 1; }
done
sed -n "s|^cccc: cannot read $tmp/[a-z]*/||p" "$tmp/errors" > "$tmp/unread"

jq -nr --arg base "$(git rev-parse --short "$base")" --arg tmp "$tmp" --rawfile unread "$tmp/unread" \
  --slurpfile before "$tmp/before.json" --slurpfile after "$tmp/after.json" '
  ($unread | split("\n")[:-1] | unique) as $unread
  # The files of one side that cccc could read on both sides
  | def files($side): .[].files[] | .file = (.path | ltrimstr("\($tmp)/\($side)/"))
    | select(.file as $file | any($unread[]; startswith("\($file): ")) | not);
  def named($outer): ($outer + [.name]) as $names
    | {fn: "\($names | join(" > ")) (\(.kind))", line, cog: .cognitive, cyc: .cyclomatic},
      (.children[]? | named($names));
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

  [$before | files("before")] as $b_files | [$after | files("after")] as $a_files
  | ([($b_files[] | functions("before")), ($a_files[] | functions("after"))]
    | group_by([.file, .fn])[]
    | compare(map(select(.side == "before")); map(select(.side == "after")))),
    ($unread[] | ["not read", .]),
    ([$b_files[], $a_files[] | select(.parse_errors) | .file] | unique[] | ["parse error", .]),
    ["compared", "\([$b_files[], $a_files[] | .file] | unique | length) changed files with \($base)"]
  | @tsv'
