#!/usr/bin/env bash
# Exercise the compiled publisher without touching the committed artefact.
set -euo pipefail
binary=$(realpath "$1")
version=$2
directory=$(mktemp -d)
trap 'rm -rf -- "$directory"' EXIT
file="$directory/scene-document-$version.schema.json"

expect_status() {
    local expected=$1 actual=0
    shift
    "$binary" "$@" >"$directory/out" 2>"$directory/err" || actual=$?
    if [[ $actual != "$expected" ]]; then
        printf 'Expected status %s, got %s for %s\n' "$expected" "$actual" "$*" >&2
        cat "$directory/err" >&2
        exit 1
    fi
}

args=("$directory" --expect-version "$version")
expect_status 64 --write "$directory" --expect-version invalid
expect_status 1 --check "${args[@]}"
grep -Fq 'missing' "$directory/err"
expect_status 0 --write "${args[@]}"
test -s "$file"
expect_status 0 --check "${args[@]}"
grep -Fxq "scene-schema: $file is current" "$directory/out"
printf '{}\n' >"$file"
expect_status 1 --check "${args[@]}"
grep -Fq 'stale' "$directory/err"
grep -Fxq '{}' "$file"
expect_status 2 --write "$file" --expect-version "$version"

# Only the argument vectors reach the shell. Never evaluate Markdown as code.
uv run --script scripts/guide_examples.py "$version" >"$directory/args"
mapfile -t words <"$directory/args"
[[ ${#words[@]} == 8 ]]
mkdir "$directory/schemas"
(
    cd "$directory"
    timeout 30 "$binary" "${words[@]:0:4}"
    timeout 30 "$binary" "${words[@]:4:4}"
)
