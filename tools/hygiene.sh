#!/bin/sh
# Repository hygiene (CLAUDE.md, "No local or sibling paths in committed
# files" and the privacy rule above it). Run once, at the end of every
# Phase Review:
#
#     tools/hygiene.sh
#
# Scans every tracked file and every untracked file the ignore rules do
# not exclude, and every commit message for an agent session trailer.
# Exit 0 when clean; exit 1 after printing every hit.
#
# The names of sibling and predecessor projects are not in this script.
# They are in `tools/hygiene.local`, which the ignore rules exclude: one
# extended regular expression on each line, and `#` starts a comment.
# If that file is absent, the script reports that it skips the scan.
set -eu

repo_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$repo_root"

failed=0
file_list=$(mktemp "${TMPDIR:-/tmp}/subscript-hygiene.XXXXXX")
trap 'rm -f "$file_list" "$file_list.scan" "$file_list.hits" "$file_list.files"' EXIT HUP INT TERM
git ls-files --cached --others --exclude-standard >"$file_list"
gitlinks=$(git ls-files -s | sed -n 's/^160000 [^	]*	//p')

# A pattern requires a path component or the form a tool writes, so a
# document that names the pattern (this script, the hygiene record) does
# not match it.
paths='/(Users|home)/[A-Za-z0-9._-]+|/private/(tmp|var)/[A-Za-z0-9._-]+|/var/folders/[A-Za-z0-9._-]+|/tmp/claude[A-Za-z0-9._-]*|(^|[^[:alnum:]])~/[A-Za-z0-9._-]+|[A-Za-z]:[\\/]Users[\\/]'
trailers='Co-Authored-By: Claude <|Generated with \[Claude Code\]|Claude-Session:[[:space:]]*[^[:space:]]|claude\.ai/code/[A-Za-z0-9_-]|<noreply@anthropic\.com>'

while IFS= read -r file; do
    case "$file" in
        tools/hygiene.sh|HANDOFF.md|REPORT.md|node_modules/*|target/*|*/target/*)
            continue
            ;;
    esac
    case "
$gitlinks
" in
        *"
$file
"*) continue ;;
    esac
    if [ ! -f "$file" ]; then
        continue
    fi
    printf '%s\0' "$file"
done <"$file_list" >"$file_list.scan"

scan_pattern() {
    # Binary files are outside the scan.
    xargs -0 grep -IHnE -- "$1" <"$file_list.scan" >"$file_list.hits" || :
    if [ -s "$file_list.hits" ]; then
        cat "$file_list.hits"
        cut -d: -f1 "$file_list.hits" | sort -u >"$file_list.files"
        while IFS= read -r file; do
            echo "hygiene: $2 in $file" >&2
        done <"$file_list.files"
        failed=1
    fi
}

scan_pattern "$paths" 'local path'
if [ -f tools/hygiene.local ]; then
    siblings=$(grep -vE '^(#|[[:space:]]*$)' tools/hygiene.local | paste -sd'|' -)
    if [ -n "$siblings" ]; then
        scan_pattern "$siblings" 'sibling or predecessor reference'
    fi
else
    echo "hygiene: no tools/hygiene.local; the sibling scan is skipped" >&2
fi
scan_pattern "$trailers" 'agent session trailer'

# Every commit message, for an agent session trailer. This is the one
# history scan: one `git log` over the messages, not the blobs.
if git log --all --format='%h %B' | grep -nE "$trailers"; then
    echo "hygiene: agent session trailer in a commit message" >&2
    failed=1
fi

exit "$failed"
