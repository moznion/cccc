#!/bin/bash
# Checks the agent skill (skills/cccc) and the plugin manifests that distribute
# it, so that they keep matching the CLI: validates the manifests and the
# frontmatter, runs every `sh` block of the skill in a scratch repository, and
# loads every `toml` block as a config file.
#
# Usage: check-skill.sh <path to the cccc binary>
#   Needs git and jq.
set -euo pipefail

bin=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
cd "$(dirname "$0")/../.."
skill=$PWD/skills/cccc

fail() {
    echo "error: $*" >&2
    exit 1
}

# Without a `version`, plugin users get every commit as an update; a fixed one
# would hold them on their copy until somebody changes it.
jq -e '.name == "cccc" and (.description | length > 0) and (has("version") | not)' \
    .claude-plugin/plugin.json >/dev/null || fail "invalid plugin.json"
jq -e '.name == "cccc" and (.owner.name | length > 0)
    and (.plugins | length == 1)
    and (.plugins[0] | .name == "cccc" and .source == "./" and (has("version") | not))' \
    .claude-plugin/marketplace.json >/dev/null || fail "invalid marketplace.json"

# The frontmatter is kept to `key: word` and `key: "JSON string"` lines, a
# subset of YAML that can be checked without a YAML parser.
frontmatter=$(awk 'NR == 1 { if ($0 != "---") exit; next } $0 == "---" { closed = 1; exit } { print }
    END { if (!closed) exit 1 }' "$skill/SKILL.md") || fail "SKILL.md has no frontmatter"
if grep -vE '^[a-z-]+: ([A-Za-z0-9.-]+|".*")$' <<<"$frontmatter"; then
    fail "unsupported frontmatter line (above)"
fi
grep -qx "name: $(basename "$skill")" <<<"$frontmatter" || fail "name must match the directory"
sed -n 's/^description: //p' <<<"$frontmatter" |
    jq -e 'type == "string" and length > 0 and length <= 1024' >/dev/null ||
    fail "description must be a quoted string of 1 to 1024 characters"

# Claude Code replaces these with the arguments the skill was invoked with.
if grep -nE '[$]([0-9]|[{][0-9]|ARGUMENTS)' "$skill/SKILL.md"; then
    fail "SKILL.md must not use positional parameters (above)"
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/bin" "$tmp/blocks" "$tmp/repo"
ln -s "$bin" "$tmp/bin/cccc"
export PATH="$tmp/bin:$PATH"

# One file per fenced block: <document>-<number>.<language>
for doc in "$skill/SKILL.md" "$skill"/references/*.md; do
    awk -v prefix="$tmp/blocks/$(basename "$doc" .md)" '
        /^```(sh|toml)$/ { out = sprintf("%s-%02d.%s", prefix, ++n, substr($0, 4)); next }
        /^```/ { out = "" }
        out { print > out }' "$doc"
done

# A repository with one branch that changes files in every way.
cd "$tmp/repo"
commit() {
    git add -A
    git -c user.name=test -c user.email=test@example.invalid -c commit.gpgsign=false \
        commit -q --no-verify -m "$1"
}
# Prints a function $1 with $2 nested ifs.
nested() {
    echo "function $1(x) {"
    for ((i = 0; i < $2; i++)); do echo "if (x > $i) {"; done
    echo "x++;"
    for ((i = 0; i < $2; i++)); do echo "}"; done
    echo "}"
}
git init -q
mkdir -p src other
{
    nested grows 1
    nested shrinks 3
    nested moves 2
    echo "function outer(xs) { return xs.map((x) => x ? 1 : 2).filter((x) => x); }"
} >src/modified.ts
{ nested kept 6; nested alsoGrows 1; } >"src/old name.ts"
echo "const gone = (a, b) => a || b;" >src/deleted.ts
nested same 2 >src/untouched.ts
nested elsewhere 1 >other/outside.ts
echo 'echo start' >src/script.sh
commit base
git update-ref refs/remotes/origin/main HEAD

git mv "src/old name.ts" "src/new name.ts"
{ nested kept 6; nested alsoGrows 2; } >"src/new name.ts"
git rm -q src/deleted.ts
nested added 2 >src/added.ts
nested elsewhere 3 >other/outside.ts
commit change
{
    nested moves 2
    nested grows 2
    nested shrinks 1
    echo "function outer(xs) { return xs.map((x) => x).map((x) => x ? 1 : 2).filter((x) => x && x > 1 ? x : 0); }"
} >src/modified.ts
nested untracked 1 >src/untracked.ts
echo 'if true; then echo start; fi' >src/script.sh
echo 'function broken( {' >src/broken.ts

cat >"$tmp/expected" <<'EOF'
better|src/modified.ts:15|shrinks (function)|cognitive 6 -> 1|cyclomatic 4 -> 2
new|src/added.ts:1|added (function)|cognitive - -> 3|cyclomatic - -> 3
new|src/modified.ts:20|outer > <anonymous> (arrow)|cognitive - -> 2|cyclomatic - -> 3
new|src/script.sh:1|(top-level code)|cognitive - -> 1|cyclomatic - -> 1
new|src/untracked.ts:1|untracked (function)|cognitive - -> 1|cyclomatic - -> 2
parse error: src/broken.ts
removed|src/deleted.ts:1|gone (arrow)|cognitive 1 -> -|cyclomatic 2 -> -
worse|src/modified.ts:8|grows (function)|cognitive 1 -> 3|cyclomatic 2 -> 3
worse|src/new name.ts:16|alsoGrows (function)|cognitive 1 -> 3|cyclomatic 2 -> 3
EOF
# $1: the block that compares a change. Its output must not depend on the
# thresholds and filters of cccc.toml.
check_comparison() {
    bash -o pipefail "$1" | tr '\t' '|' | LC_ALL=C sort >"$tmp/actual"
    diff -u "$tmp/expected" "$tmp/actual" || fail "unexpected comparison of a change"
}

# The thresholds the commands of the skill expect a project to have.
project_config() { printf 'max-cognitive = 15\nmax-cyclomatic = 20\n' >cccc.toml; }
project_config
comparisons=0
for block in "$tmp"/blocks/*; do
    echo "check: $(basename "$block")"
    case $block in
    *.toml) command=(cccc --config "$block" src) ;;
    *) command=(bash -o pipefail "$block") ;;
    esac
    # 1 only means that a function is over a threshold.
    "${command[@]}" >"$tmp/out" || [ $? -eq 1 ] || fail "failed: $(cat "$block")"
    if grep -qx null "$tmp/out"; then fail "read a missing JSON field: $(cat "$block")"; fi

    if grep -q 'git merge-base' "$block"; then
        comparisons=$((comparisons + 1))
        check_comparison "$block"
        printf 'max-cognitive = 2\nviolations = true\nmin = 3\nformat = "simple"\ncache = true\n' >cccc.toml
        check_comparison "$block"
        [ ! -e .cccc.cache ] || fail "the comparison wrote to the project's cache"
        project_config
    fi
done
[ "$comparisons" -eq 1 ] || fail "expected one block that compares a change"
jq -e '.metrics | length > 0 and all(.value | type == "number")' \
    custom_metrics_complexity.json >/dev/null || fail "invalid octocov custom metrics"

echo "skill OK"
