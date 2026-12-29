#!/usr/bin/env bash
# Makes the release commit of VERSION on top of SOURCE_SHA and tags it, through the GitHub API (no git credential is
# stored). The commit holds the named files as they are in this checkout of SOURCE_SHA after the version is stamped
# into Cargo.toml and Cargo.lock. It is on no branch; scripts/release/release-tags.py finds it through its parent.
# An existing tag is left alone, so a re-run is safe.
#
#   GH_TOKEN=... REPO=owner/name tag-release-commit.sh VERSION SOURCE_SHA FILE...
set -euo pipefail
[ $# -ge 3 ] || { echo "usage: $0 VERSION SOURCE_SHA FILE..." >&2; exit 2; }
version="$1" source_sha="$2"; shift 2

if gh api "repos/$REPO/git/ref/tags/$version" >/dev/null 2>&1; then
  echo "::notice::the tag $version already exists (an earlier run made it); not making the release commit again."
  exit 0
fi
"${PYTHON:-python3}" "$(dirname "$0")/stamp-version.py" "$version"
# A tag cannot be taken back, so the stamped lockfile is checked before there is one.
cargo metadata --locked --format-version 1 >/dev/null

entries='[]'
for file in "$@"; do
  entries="$(jq --arg path "$file" --rawfile content "$file" \
    '. + [{path: $path, mode: "100644", type: "blob", content: $content}]' <<<"$entries")"
done
tree="$(gh api "repos/$REPO/git/commits/$source_sha" --jq .tree.sha)"
new_tree="$(jq -n --arg base "$tree" --argjson tree "$entries" '{base_tree: $base, tree: $tree}' \
  | gh api "repos/$REPO/git/trees" --input - --jq .sha)"
commit="$(jq -n --arg tree "$new_tree" --arg parent "$source_sha" --arg message "Release $version" \
  '{message: $message, tree: $tree, parents: [$parent]}' \
  | gh api "repos/$REPO/git/commits" --input - --jq .sha)"
gh api "repos/$REPO/git/refs" -f "ref=refs/tags/$version" -f "sha=$commit" > /dev/null
echo "Release commit $commit (parent $source_sha) tagged $version"
