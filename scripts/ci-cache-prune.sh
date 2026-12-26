#!/bin/sh
# Deletes main's superseded GitHub Actions caches, and a closed pull request's (nothing can read those again). Over the 10 GB limit GitHub evicts the least recently used entries,
# and that was main's current Rust caches as often as the stale generations beside them.
# A family is a key without its trailing hashes or run id (v0-rust-test-Linux-x64-55590f80-ec153b04 -> v0-rust-test-Linux-x64).
# Kept: the newest of each family, the newest 3 built engines (*-out-*: a dry run of a branch a little behind main can
# still reuse one), and every passed-* marker (empty, and they are what lets CI skip work).
# DRY_RUN=1 only lists. Needs gh and GH_TOKEN with actions:write (actions:read for a dry run).
set -eu
tmp=$(mktemp)
trap 'rm -f "$tmp"' EXIT
gh pr list --repo "${GITHUB_REPOSITORY:?}" --state open --limit 1000 --json number --jq '.[] | "refs/pull/\(.number)/merge"' > "$tmp"
{
  gh cache list --repo "$GITHUB_REPOSITORY" --ref refs/heads/main --limit 1000 --json id,key,sizeInBytes,createdAt --jq '
    map(select(.key | startswith("passed-") | not) | .family = (.key | sub("(-[0-9a-f]{6,})+$"; "")))
    | group_by(.family)[]
    | sort_by(.createdAt) | reverse
    | .[(if .[0].family | test("-out-") then 3 else 1 end):][]
    | "\(.id) \(.sizeInBytes / 1048576 | floor) \(.key)"'
  gh cache list --repo "$GITHUB_REPOSITORY" --limit 1000 --json id,key,sizeInBytes,ref --jq '
    .[] | select(.ref | startswith("refs/pull/")) | "\(.ref) \(.id) \(.sizeInBytes / 1048576 | floor) \(.key)"' |
    while read -r ref rest; do grep -qxF "$ref" "$tmp" || echo "$rest"; done
} |
while read -r id mb key; do
  echo "delete $key ($mb MB)"
  [ -n "${DRY_RUN:-}" ] || gh cache delete "$id" --repo "$GITHUB_REPOSITORY"
done
