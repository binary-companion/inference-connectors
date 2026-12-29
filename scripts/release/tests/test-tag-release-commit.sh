#!/usr/bin/env bash
# Tests scripts/release/tag-release-commit.sh with stub `gh` and `cargo`, in a throwaway checkout.
# PYTHON selects the interpreter the stamp script runs under (default python3).
set -euo pipefail
cd "$(dirname "$0")/../../.."
ROOT="$PWD"
T="$(mktemp -d)"; trap 'rm -rf "$T"' EXIT
fail() { echo "FAIL: $*" >&2; exit 1; }

mkdir -p "$T/bin" "$T/ws/scripts/release"
cp "$ROOT/scripts/release/tag-release-commit.sh" "$ROOT/scripts/release/stamp-version.py" "$T/ws/scripts/release/"
cat > "$T/bin/gh" <<'STUB'
#!/usr/bin/env bash
echo "$*" >> "$T/calls"
case "$*" in
  "api repos/o/r/git/ref/tags/"*) [ -e "$T/tag-exists" ] ;;
  "api repos/o/r/git/commits/base-sha --jq .tree.sha") echo base-tree ;;
  "api repos/o/r/git/trees --input - --jq .sha") cat > "$T/tree.json"; echo new-tree ;;
  "api repos/o/r/git/commits --input - --jq .sha") cat > "$T/commit.json"; echo new-commit ;;
  "api repos/o/r/git/refs -f ref=refs/tags/"*) ;;
  *) echo "stub gh: unexpected call: $*" >&2; exit 99 ;;
esac
STUB
cat > "$T/bin/cargo" <<'STUB'
#!/usr/bin/env bash
echo "cargo $*" >> "$T/calls"
[ ! -e "$T/cargo-fails" ]
STUB
chmod +x "$T/bin/gh" "$T/bin/cargo"
export T

reset() {
  rm -f "$T/calls" "$T/tree.json" "$T/commit.json" "$T/tag-exists" "$T/cargo-fails"; : > "$T/calls"
  printf '[package]\nname = "solo"\nversion = "0.0.0"\n' > "$T/ws/Cargo.toml"
  printf 'version = 4\n\n[[package]]\nname = "solo"\nversion = "0.0.0"\n' > "$T/ws/Cargo.lock"
}
run() { STATUS=0; (cd "$T/ws" && PATH="$T/bin:$PATH" GH_TOKEN=unused REPO=o/r scripts/release/tag-release-commit.sh "$@") > "$T/out" 2>&1 || STATUS=$?; }

# 1. The release commit holds the stamped files on top of the released commit, and the tag points at it.
reset; run 1.2.3 base-sha Cargo.toml Cargo.lock
[ "$STATUS" = 0 ] || { cat "$T/out" >&2; fail "exit $STATUS"; }
[ "$(jq -r .base_tree "$T/tree.json")" = base-tree ] || fail "wrong base tree"
[ "$(jq -r '[.tree[].path] | join(" ")' "$T/tree.json")" = "Cargo.toml Cargo.lock" ] || fail "wrong files in the tree"
jq -r '.tree[0].content' "$T/tree.json" | grep -qx 'version = "1.2.3"' || fail "Cargo.toml is not stamped"
jq -r '.tree[1].content' "$T/tree.json" | grep -qx 'version = "1.2.3"' || fail "Cargo.lock is not stamped"
[ "$(jq -r '.message, .tree, (.parents | join(" "))' "$T/commit.json")" = "$(printf 'Release 1.2.3\nnew-tree\nbase-sha')" ] || fail "wrong commit: $(cat "$T/commit.json")"
grep -qx 'api repos/o/r/git/refs -f ref=refs/tags/1.2.3 -f sha=new-commit' "$T/calls" || fail "the tag was not made on the release commit"
grep -q '^cargo metadata --locked' "$T/calls" || fail "the stamped lockfile was not checked"

# 2. An existing tag is left alone (a re-run).
reset; touch "$T/tag-exists"; run 1.2.3 base-sha Cargo.toml Cargo.lock
[ "$STATUS" = 0 ] || fail "existing tag: exit $STATUS"
[ ! -e "$T/commit.json" ] || fail "existing tag: a commit was made"

# 3. A stamped tree that cargo refuses is never tagged.
reset; touch "$T/cargo-fails"; run 1.2.3 base-sha Cargo.toml Cargo.lock
[ "$STATUS" != 0 ] || fail "cargo failure: exit 0"
grep -q 'git/refs' "$T/calls" && fail "cargo failure: a tag was made"

echo PASS
