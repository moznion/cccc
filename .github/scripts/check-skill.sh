#!/bin/bash
# Checks the agent skill (skills/cccc) and the plugin manifests that distribute
# it, so that they keep matching the CLI: validates the manifests and the
# frontmatter, runs every `sh` block and the comparison script of the skill in a
# scratch repository, and loads every `toml` block as a config file.
#
# Usage: check-skill.sh <path to the cccc binary>
#   Needs git and jq.
set -euo pipefail

bin=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
cd "$(dirname "$0")/../.."
skill=$PWD/skills/cccc
readme=$PWD/README.md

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
# macOS's mktemp ignores TMPDIR, which shows below what a block leaves behind.
# shellcheck disable=SC2016 # TMPDIR is expanded when it runs.
printf '#!/bin/sh\nexec %s -d "$TMPDIR/XXXXXX"\n' "$(command -v mktemp)" >"$tmp/bin/mktemp"
chmod +x "$tmp/bin/mktemp"
export PATH="$tmp/bin:$PATH" TMPDIR="$tmp"

# One file per fenced block: <document>-<number>.<language>
for doc in "$skill/SKILL.md" "$skill"/references/*.md; do
    awk -v skill="$skill" -v prefix="$tmp/blocks/$(basename "$doc" .md)" '
        /^```(sh|toml)$/ { out = sprintf("%s-%02d.%s", prefix, ++n, substr($0, 4)); next }
        /^```/ { out = "" }
        out { gsub(/<directory of this SKILL.md>/, skill); print > out }' "$doc"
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
# Prints a class $1 whose method m has $2 nested ifs, all on one line.
class() { echo "class $1 { $(nested m "$2" | sed 's/^function //' | tr '\n' ' ') }"; }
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
# Methods of the same name, which cccc reports without their class
{ class A 1; class B 2; } | tee src/swapped.ts src/dropped.ts src/inserted.ts >src/reordered.ts
nested elsewhere 1 >other/outside.ts
echo 'echo start' >src/script.sh
# Files that become directories
nested real 1 >other/real.ts
ln -s ../other src/shared
echo 'echo tool' >src/tool
# Tracked files that the project leaves out of the measurement
echo ignored.ts >src/.ignore
echo unwanted.ts >.gitignore
nested ignored 1 >src/ignored.ts
nested unwanted 1 >src/unwanted.ts
git add -f src/unwanted.ts
# Files that move into and out of src
nested movedIn 4 >other/moved-in.ts
nested movedOut 5 >src/moved-out.ts
# Files that cccc can read on one side only
echo 'function latin(x) {}' >src/latin.ts
printf '// \351\nfunction wasLatin(x) {}\n' >src/was-latin.ts
# A filter that must not run, as it might download the files
echo '*.ts filter=stub' >.gitattributes
git config filter.stub.smudge "touch '$tmp/smudged'; exit 1"
git config filter.stub.required true
git config filter.stub.clean cat
# A config that the branch replaces
echo 'exclude = ["modified.ts"]' >cccc.toml
commit base
git update-ref refs/remotes/origin/main HEAD
git checkout -q -B main
git checkout -q -b change

git mv "src/old name.ts" "src/new name.ts"
{ nested kept 6; nested alsoGrows 2; } >"src/new name.ts"
git rm -q src/deleted.ts
git mv other/moved-in.ts src/moved-in.ts
git mv src/moved-out.ts other/moved-out.ts
printf '// \351\nfunction latin(x) {}\n' >src/latin.ts
echo 'function wasLatin(x) {}' >src/was-latin.ts
nested added 2 >src/added.ts
nested elsewhere 3 >other/outside.ts
git rm -q src/shared src/tool
mkdir src/shared src/tool
nested inner 1 >src/shared/c.ts
echo 'f() { if true; then :; fi; }' >src/tool/main.sh
{ class A 2; class B 1; } >src/swapped.ts
class A 2 >src/dropped.ts
{ class A 1; class C 3; class B 2; } >src/inserted.ts
{ echo; class B 1; class A 2; } >src/reordered.ts
nested ignored 3 >src/ignored.ts
nested unwanted 3 >src/unwanted.ts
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
ambiguous|src/dropped.ts:1|m (method)|cognitive 1,3 -> 3|cyclomatic 2,3 -> 3|lines 1,2 -> 1
ambiguous|src/modified.ts:20|outer > <anonymous> (arrow)|cognitive 1,0 -> 0,1,2|cyclomatic 2,1 -> 1,2,3|lines 22,22 -> 20,20,20
ambiguous|src/swapped.ts:1|m (method)|cognitive 1,3 -> 3,1|cyclomatic 2,3 -> 3,2|lines 1,2 -> 1,2
better|src/modified.ts:15|shrinks (function)|cognitive 6 -> 1|cyclomatic 4 -> 2
compared|14 changed files
new|src/added.ts:1|added (function)|cognitive - -> 3|cyclomatic - -> 3
new|src/inserted.ts:2|m (method)|cognitive - -> 6|cyclomatic - -> 4
new|src/script.sh:1|(top-level code)|cognitive - -> 1|cyclomatic - -> 1
new|src/shared/c.ts:1|inner (function)|cognitive - -> 1|cyclomatic - -> 2
new|src/tool/main.sh:1|f (function)|cognitive - -> 1|cyclomatic - -> 2
new|src/untracked.ts:1|untracked (function)|cognitive - -> 1|cyclomatic - -> 2
not read|src/latin.ts: stream did not contain valid UTF-8
not read|src/was-latin.ts: stream did not contain valid UTF-8
parse error|src/broken.ts
removed|src/deleted.ts:1|gone (arrow)|cognitive 1 -> -|cyclomatic 2 -> -
worse|src/modified.ts:8|grows (function)|cognitive 1 -> 3|cyclomatic 2 -> 3
worse|src/new name.ts:16|alsoGrows (function)|cognitive 1 -> 3|cyclomatic 2 -> 3
EOF
# Runs the comparison script in the directory $1 with the other arguments, and
# checks that it leaves nothing behind.
compare() {
    local dir=$1 before status=0
    shift
    before=$(find . | LC_ALL=C sort)
    mkdir "$tmp/tmpdir"
    (cd "$dir" && TMPDIR="$tmp/tmpdir" bash "$skill/scripts/compare.sh" "$@") \
        >"$tmp/raw" 2>"$tmp/stderr" || status=$?
    rmdir "$tmp/tmpdir" || fail "the comparison left temporary files behind"
    diff <(echo "$before") <(find . | LC_ALL=C sort) ||
        fail "the comparison changed the files of the repository"
    return "$status"
}
# Compares as above, and expects the output in the file $1.
check_comparison() {
    local expected=$1
    shift
    compare "$@" || fail "the comparison failed: $(cat "$tmp/stderr")"
    tr '\t' '|' <"$tmp/raw" | sed "s/ with $(git rev-parse --short origin/main)\$//" |
        LC_ALL=C sort >"$tmp/actual"
    diff -u "$expected" "$tmp/actual" || fail "unexpected comparison of a change"
}
# Compares as above, and expects an error that says $1.
check_failure() {
    local message=$1
    shift
    if compare "$@"; then fail "the comparison hid an error"; fi
    grep -q "^error: $message" "$tmp/stderr" ||
        fail "the comparison failed without the message: $message"
}
check_comparisons() {
    # The config's thresholds and filters must not affect the output, however
    # they are written.
    check_comparison "$tmp/expected" . --dir src
    printf 'max-cognitive = 2\nviolations = true\nmin = 3\nformat = "simple"\ncache = true\ncache-file = ".cccc.cache"\n' >cccc.toml
    check_comparison "$tmp/expected" . --dir src --base main
    printf '\tmax-cognitive = 2\n"violations" = true\n%s = 3\n' "'min'" >cccc.toml
    check_comparison "$tmp/expected" . --dir src

    # Without options, the current directory, and the config nearest to it.
    printf 'exclude = ["untracked.ts"]\n[ext]\nshell = ["bash"]\n' >src/cccc.toml
    grep -vE '[.]sh:|untracked[.]ts' "$tmp/expected" |
        sed 's/^compared.*/compared|11 changed files/' >"$tmp/expected-in-src"
    check_comparison "$tmp/expected-in-src" src
    rm src/cccc.toml
    project_config
    check_comparison "$tmp/expected-in-src" . --dir src -- --exclude untracked.ts --exclude-lang shell

    # Other ways to name the directory, also from one that the base lacks
    ln -s "$PWD/src" "$tmp/link"
    mkdir new
    check_comparison "$tmp/expected" . --dir "$PWD/src"
    check_comparison "$tmp/expected" . --dir "$tmp/link"
    check_comparison "$tmp/expected" new --dir ../src

    check_failure "$tmp is not in the repository" . --dir "$tmp"
    check_failure "the change was not compared" . --dir src --base origin/missing
    check_failure "the change was not compared" . --dir missing
    check_failure "unknown argument: src" . src
    check_failure "--base needs a value" . --base
    echo 'unknown = 1' >cccc.toml
    check_failure "the change was not compared" . --dir src
    project_config
    [ ! -e "$tmp/smudged" ] || fail "the comparison ran a smudge filter"
}

# The thresholds the commands of the skill expect a project to have.
project_config() { printf 'max-cognitive = 15\nmax-cyclomatic = 20\n' >cccc.toml; }
project_config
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
grep -qF "$skill/scripts/compare.sh" "$tmp"/blocks/SKILL-*.sh ||
    fail "SKILL.md does not show how to run the comparison script"
echo "check: compare.sh"
check_comparisons
jq -e '.metrics | length > 0 and all(.value | type == "number")' \
    custom_metrics_complexity.json >/dev/null || fail "invalid octocov custom metrics"

# The commands for AGENTS.md must work whatever cccc.toml sets.
echo "check: README.md"
printf 'max-cognitive = 100\nviolations = true\n' >cccc.toml
# shellcheck disable=SC2016 # The backticks are Markdown.
commands=$(sed -n '/^## Agent skill$/,/^## GitHub Action$/p' "$readme" |
    grep -oE '`cccc [^`]+`' | tr -d '`' | sed 's,src/changed-file.ts,src/modified.ts,')
[ "$(wc -l <<<"$commands")" -eq 2 ] || fail "expected two commands for AGENTS.md"
while read -r command; do
    output=$(bash -c "$command") || fail "failed: $command"
    [ -n "$output" ] || fail "printed nothing: $command"
done <<<"$commands"

echo "skill OK"
