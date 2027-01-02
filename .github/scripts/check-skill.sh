#!/bin/bash
# Checks the agent skill (skills/cccc) and the plugin manifests that distribute
# it, so that they keep matching the CLI: validates the manifests and the
# frontmatter, runs every `sh` block of the skill in a scratch directory, and
# loads every `toml` block as a config file.
#
# Usage: check-skill.sh <path to the cccc binary>
#   Needs jq.
set -euo pipefail

bin=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
cd "$(dirname "$0")/../.."
skill=$PWD/skills/cccc
readme=$PWD/README.md

fail() {
    echo "error: $*" >&2
    exit 1
}

# Otherwise the blocks would run another `cccc` from the PATH.
[ -f "$bin" ] && [ -x "$bin" ] || fail "not an executable file: $bin"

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
mkdir -p "$tmp/bin" "$tmp/blocks" "$tmp/project/src"
ln -s "$bin" "$tmp/bin/cccc"
export PATH="$tmp/bin:$PATH"

# One file per fenced block: <document>-<number>.<language>
for doc in "$skill/SKILL.md" "$skill"/references/*.md; do
    awk -v prefix="$tmp/blocks/$(basename "$doc" .md)" '
        /^```(sh|toml)$/ { out = sprintf("%s-%02d.%s", prefix, ++n, substr($0, 4)); next }
        /^```/ { out = "" }
        out { print > out }' "$doc"
done

# A project with one function over the limits below and one within them
cd "$tmp/project"
cat >src/example.ts <<'EOF'
function complex(x) {
  if (x > 0) { if (x > 1) { if (x > 2) { if (x > 3) { if (x > 4) { if (x > 5) { x++; } } } } } }
}
function simple(x) {}
EOF

# The thresholds the commands of the skill expect a project to have.
printf 'max-cognitive = 15\nmax-cyclomatic = 20\n' >cccc.toml
for block in "$tmp"/blocks/*; do
    echo "check: $(basename "$block")"
    case $block in
    *.toml) command=(cccc --config "$block" src) ;;
    *) command=(bash "$block") ;;
    esac
    # 1 only means that a function is over a threshold.
    "${command[@]}" >"$tmp/out" || [ $? -eq 1 ] || fail "failed: $(cat "$block")"
    if grep -qx null "$tmp/out"; then fail "read a missing JSON field: $(cat "$block")"; fi
    # A failure before a pipe shows only as missing output.
    [ -s "$tmp/out" ] || grep -q '^}.* > ' "$block" || fail "printed nothing: $(cat "$block")"
done
jq -e '.metrics | length > 0 and all(.value | type == "number")' \
    custom_metrics_complexity.json >/dev/null || fail "invalid octocov custom metrics"

# The commands for AGENTS.md must work whatever cccc.toml sets.
echo "check: README.md"
printf 'max-cognitive = 100\nviolations = true\nmin = 50\n' >cccc.toml
# shellcheck disable=SC2016 # The backticks are Markdown.
commands=$(sed -n '/^## Agent skill$/,/^## GitHub Action$/p' "$readme" |
    grep -oE '`cccc [^`]+`' | tr -d '`' | sed 's,src/changed-file.ts,src/example.ts,')
[ "$(wc -l <<<"$commands")" -eq 2 ] || fail "expected two commands for AGENTS.md"
while read -r command; do
    output=$(bash -c "$command") || fail "failed: $command"
    [ -n "$output" ] || fail "printed nothing: $command"
done <<<"$commands"

echo "skill OK"
