#!/usr/bin/env bash
# Tests the "Compute the version" step of .github/workflows/release.yml, the docs-only push gate
# (preflight job, publish condition, concurrency queue).
#
# The step's run: script is extracted from the workflow and executed in throwaway git repositories
# with a stub `gh` on PATH, so the real script is what is tested, not a copy of it.
# PYTHON selects the interpreter that has PyYAML (CI points it at build/venv/bin/python).
# WORKFLOW selects the workflow file (default .github/workflows/release.yml).
# STEP_SHELL selects the shell that runs the step (default bash).
set -euo pipefail
cd "$(dirname "$0")/../../.."
ROOT="$PWD"
PYTHON="${PYTHON:-python3}"
STEP_SHELL="${STEP_SHELL:-bash}"
WORKFLOW="${WORKFLOW:-.github/workflows/release.yml}" # overridable so a mutated copy can be checked
T="$(mktemp -d)"; trap 'rm -rf "$T"' EXIT
fail() { echo "FAIL: $*" >&2; exit 1; }

# --- extract the step and check the shape of the job it belongs to ---
"$PYTHON" - "$WORKFLOW" "$T/step.sh" "$T/step-env" <<'PY'
import re, sys, yaml
workflow, script, envfile = sys.argv[1:]
document = yaml.safe_load(open(workflow))
jobs = document['jobs']
job = jobs['publish']
def check(condition, message):
    if not condition:
        sys.exit(f'FAIL: {workflow}: {message}')
triggers = document.get(True, document.get('on')) or {}
check(triggers.get('push') == {'branches': ['main']}, "the push trigger must stay exactly the branch main")
check(job.get('needs') in ('preflight', ['preflight']), "job publish must need exactly the preflight job")
# !cancelled() overrides the implicit success(): a manual dispatch skips preflight. Only a successful,
# affirmative push classification may take the push branch; a dispatch on main without a prerelease is
# never gated (that is the recovery path), and a dispatch on any other ref still does not release.
condition = ' '.join(job.get('if', '').split())
check(condition == "${{ !cancelled() && ( "
                       "(github.event_name == 'push' && github.ref == 'refs/heads/main' && "
                       "needs.preflight.result == 'success' && needs.preflight.outputs.classification == 'not-docs-only') || "
                       "(github.event_name == 'workflow_dispatch' && github.ref == 'refs/heads/main') "
                       ") }}",
      f"job publish must release a non-docs push and any main dispatch, and nothing else (got {condition!r})")
check(document.get('concurrency') == {'group': 'release', 'cancel-in-progress': False, 'queue': 'max'},
      "the release concurrency group must keep cancel-in-progress: false and add queue: max, so a docs push "
      "no longer replaces a pending code release (and its semver labels)")
check(job.get('environment') == 'publish', "job publish must use the publish environment")
checkout = [s for s in job['steps'] if str(s.get('uses', '')).startswith('actions/checkout@')]
check(len(checkout) == 1, "job publish must have exactly one checkout step")
check(re.search(r'@[0-9a-f]{40}$', checkout[0]['uses'].split()[0]), "checkout must be pinned to a commit SHA")
check(checkout[0].get('with', {}).get('persist-credentials') is False, "checkout must set persist-credentials: false")
check(checkout[0]['with'].get('fetch-depth') == 0, "checkout must fetch the full history and the tags")
steps = [s for s in job['steps'] if s.get('id') == 'version']
check(len(steps) == 1, "job publish must have exactly one step with id: version")
open(script, 'w').write(steps[0]['run'])
open(envfile, 'w').write('\n'.join(sorted(steps[0].get('env', {}))) + '\n')
PY
[ "$(cat "$T/step-env")" = "$(printf 'GH_TOKEN\nOVERRIDE\nREPO\nSHA')" ] ||
  fail "the step's env changed ($(tr '\n' ' ' < "$T/step-env")); update this harness"

# --- the preflight job: pinned shape, then its classify step executed in a throwaway repository ---
"$PYTHON" - "$WORKFLOW" "$T/classify.sh" <<'PY'
import re, sys, yaml
workflow, script = sys.argv[1:]
document = yaml.safe_load(open(workflow))
jobs = document['jobs']
def check(condition, message):
    if not condition:
        sys.exit(f'FAIL: {workflow}: preflight: {message}')
check('preflight' in jobs, "job preflight must exist")
job = jobs['preflight']
# Manual dispatches (recovery) are never gated by the preflight.
check(job.get('if') == "github.event_name == 'push'", "job preflight must run on pushes only")
check('environment' not in job, "job preflight must not use an environment")
check(job.get('permissions') == {'contents': 'read'}, "job preflight must have only contents: read")
check(job.get('outputs') == {'classification': '${{ steps.classify.outputs.classification }}'},
      "job preflight must output only the classification of its classify step")
checkout = [s for s in job['steps'] if str(s.get('uses', '')).startswith('actions/checkout@')]
check(len(checkout) == 1, "job preflight must have exactly one checkout step")
check(re.search(r'@[0-9a-f]{40}$', checkout[0]['uses'].split()[0]), "checkout must be pinned to a commit SHA")
check(checkout[0].get('with') == {'fetch-depth': 0, 'persist-credentials': False},
      "checkout must fetch the full history (fetch-depth: 0) and not persist credentials")
classify = [s for s in job['steps'] if s.get('id') == 'classify']
check(len(classify) == 1, "job preflight must have exactly one step with id: classify")
check(classify[0].get('env') == {'BEFORE': '${{ github.event.before }}',
                                 'AFTER': '${{ github.event.after }}'},
      "the classify step env must be exactly the push event's before and after")
check('${{' not in classify[0]['run'], "the classify script must not contain ${{ }} (the SHAs only reach it through env)")
check('python3 scripts/ci/classify-push.py -- "$BEFORE" "$AFTER"' in classify[0]['run'],
      "the classify script must run the repository's classify-push.py on both endpoints")
open(script, 'w').write(classify[0]['run'])
PY

# run_classify <before> <after>: sets CLASSIFY_STATUS and CLASSIFICATION, in a scratch repo holding
# the real classifier and the caller's history. The step runs under `bash -e`, as the runner does.
classify_repo() { # classify_repo <name>: fresh repository in $C with a base commit
  C="$T/classify-$1"; CLASSIFY_BIN="$T/classify-bin"; export CLASSIFY_BIN
  mkdir -p "$C/scripts/ci" "$CLASSIFY_BIN"
  cp "$ROOT/scripts/ci/classify-push.py" "$C/scripts/ci/"
  cp "$T/classify.sh" "$C/classify.sh"
  git -C "$C" init -q -b main
  for kv in user.name=t user.email=t@example.com commit.gpgsign=false; do
    git -C "$C" config "${kv%%=*}" "${kv#*=}"
  done
  C_BASE="$(classify_commit README.md)"
}
classify_commit() { # classify_commit <file>: appends and commits, prints the new SHA
  mkdir -p "$C/$(dirname "$1")"
  printf 'changed\n' >> "$C/$1"; git -C "$C" add -A; git -C "$C" commit -q -m "$1"; git -C "$C" rev-parse HEAD
}
run_classify() {
  CLASSIFY_STATUS=0; CLASSIFICATION=""; OUT="$T/classify-output"; : > "$OUT"
  (cd "$C" && GITHUB_OUTPUT="$OUT" BEFORE="$1" AFTER="$2" "$STEP_SHELL" -e classify.sh) \
    >"$T/classify-stdout" 2>"$T/classify-stderr" || CLASSIFY_STATUS=$?
  CLASSIFICATION="$(grep '^classification=' "$OUT" | cut -d= -f2- || true)"
}
classify_check() { # classify_check <case> <before> <after> <expected>
  local name="$1" before="$2" after="$3" expected="$4"
  run_classify "$before" "$after"
  [ "$CLASSIFY_STATUS" = 0 ] || { cat "$T/classify-stderr" >&2; fail "$name: exit $CLASSIFY_STATUS"; }
  [ "$CLASSIFICATION" = "$expected" ] || fail "$name: classification '$CLASSIFICATION', wanted '$expected'"
}

# F1. Only documentation changes: docs-only. README.md and ordinary docs/**/*.md count.
classify_repo docs
# Prev is the last commit; each comparison is between two consecutive commits, so an earlier
# non-docs commit cannot mask the classification of a later one.
prev="$C_BASE"
step_commit() { # step_commit <file>: commits, compares prev..new, then makes the new commit prev
  local sha; sha="$(classify_commit "$1")"
  classify_check "$1" "$prev" "$sha" "${2-not-docs-only}"
  prev="$sha"
}
step_commit docs/host-http-contract.md docs-only
step_commit README.md docs-only
step_commit docs/design.md docs-only
step_commit docs/nested/notes.md docs-only
# F2. Code in the push, even with docs: not docs-only. The whole push is compared, not the last commit.
code="$(classify_commit src/lib.rs)"
classify_check "code only" "$C_BASE" "$code" not-docs-only
classify_check "docs and code" "$prev" "$code" not-docs-only
prev="$code"
# F3. A non-Markdown file under docs/ is not documentation.
step_commit docs/build.sh
# F4. Legal, workflow and template files release as usual.
step_commit LICENSE
step_commit .github/workflows/release.yml
step_commit .github/pull_request_template.md
# F5. Empty and unusable endpoints take the normal release path.
classify_check "empty diff" "$C_BASE" "$C_BASE" not-docs-only
classify_check "zero before" "$(printf '0%.0s' {1..40})" "$prev" not-docs-only
classify_check "unknown endpoint" "$(printf 'f%.0s' {1..40})" "$prev" not-docs-only
classify_check "option injection" "--help" "$prev" not-docs-only

# --- a stub gh: logs every call, answers /commits/<sha>/pulls from $STUB/labels/<sha> ---
mkdir -p "$T/bin"
cat > "$T/bin/gh" <<'STUB'
#!/usr/bin/env bash
echo "$*" >> "$STUB/calls"
[ ! -e "$STUB/fail" ] || { echo "gh: HTTP 502" >&2; exit 1; }
case "$*" in
  "api repos/o/r/commits/"*"/pulls --jq [.[].labels[].name] | join(\",\")") ;;
  *) echo "stub gh: unexpected call: $*" >&2; exit 99 ;;
esac
sha="${2#repos/o/r/commits/}"; sha="${sha%/pulls}"
if [ -f "$STUB/labels/$sha" ]; then cat "$STUB/labels/$sha"; fi
echo
STUB
chmod +x "$T/bin/gh"

# --- scenario helpers ---
n=0
new_repo() {
  n=$((n + 1)); R="$T/repo$n"; STUB="$T/stub$n"; export STUB
  mkdir -p "$R/scripts/release" "$STUB/labels"
  git -C "$R" init -q -b main
  for kv in user.name=t user.email=t@example.com commit.gpgsign=false tag.gpgsign=false; do
    git -C "$R" config "${kv%%=*}" "${kv#*=}"
  done
  cp "$ROOT/scripts/release/next-version.sh" "$ROOT/scripts/release/release-tags.py" "$R/scripts/release/"
  commit base
}
commit() { echo "$1" >> "$R/file"; git -C "$R" add -A; git -C "$R" commit -q -m "$1"; }
tag() { git -C "$R" tag "$@"; }
label() { printf '%s' "$2" > "$STUB/labels/$(git -C "$R" rev-parse "$1")"; } # label <rev> <labels>

# run_step <override>: sets STATUS, OUT (the GITHUB_OUTPUT file) and CALLS (gh invocations).
run_step() {
  STATUS=0; OUT="$STUB/output"; : > "$OUT"
  (cd "$R" && PATH="$T/bin:$PATH" GITHUB_OUTPUT="$OUT" GH_TOKEN=unused REPO=o/r \
     SHA="$(git rev-parse HEAD)" OVERRIDE="${1-}" "$STEP_SHELL" "$T/step.sh") >"$STUB/stdout" 2>"$STUB/stderr" || STATUS=$?
  CALLS=0; [ ! -f "$STUB/calls" ] || CALLS="$(wc -l < "$STUB/calls" | tr -d ' ')"
}
# check <case> <exit: N or "nonzero"> <output: "version=X" | "none"> <gh calls>
check() {
  local name="$1" want_status="$2" want_out="$3" want_calls="$4" got
  if [ "$want_status" = nonzero ]; then
    [ "$STATUS" != 0 ] || fail "$name: exit 0, wanted a failure"
  else
    [ "$STATUS" = "$want_status" ] || { cat "$STUB/stderr" >&2; fail "$name: exit $STATUS, wanted $want_status"; }
  fi
  got="$(grep '^version=' "$OUT" || true)"
  if [ "$want_out" = none ]; then
    [ -z "$got" ] || fail "$name: wrote '$got', wanted no version output"
  else
    [ "$got" = "$want_out" ] || fail "$name: wrote '$got', wanted '$want_out'"
  fi
  [ "$CALLS" = "$want_calls" ] || fail "$name: $CALLS gh call(s), wanted $want_calls"
}

# 1. No X.Y.Z tag and no override: the exit-3 path. Nothing is released and the API is not called.
new_repo; commit one; run_step ""
check "no tag" 0 "version=" 0
grep -q '^::notice::' "$STUB/stdout" || fail "no tag: no ::notice:: explaining the skip"
# ...even when there are other tags that are not versions.
new_repo; tag v1.0.0; tag 1.0.0-rc1; tag 1.0; commit one; run_step ""
check "only non-version tags" 0 "version=" 0

# 2. The pushed SHA already carries a version tag and no override: skip (a re-run, or a blank dispatch).
new_repo; commit one; tag 1.0.0; run_step ""
check "tag at HEAD" 0 "version=" 0
grep -q '^::notice::' "$STUB/stdout" || fail "tag at HEAD: no ::notice:: explaining the skip"
new_repo; commit one; tag 1.0.0; tag v9.9.9; run_step ""
check "tag at HEAD plus a non-version tag" 0 "version=" 0
# A non-version tag at HEAD is not a release.
new_repo; tag 1.0.0; commit one; tag v2.0.0; run_step ""
check "non-version tag at HEAD" 0 "version=1.0.1" 1

# 3. A tag behind HEAD: the labels of EVERY commit in latest..SHA are united and the highest wins.
new_repo; tag 1.0.0; commit one; commit two; run_step ""
check "two unlabelled commits" 0 "version=1.0.1" 2
new_repo; tag 1.0.0; commit one; commit two
label HEAD~1 "bug"; label HEAD "semver:minor"; run_step ""
check "minor on the newest" 0 "version=1.1.0" 2
new_repo; tag 1.0.0; commit one; commit two
label HEAD~1 "semver:major"; label HEAD "semver:minor,docs"; run_step ""
check "major on a replaced run" 0 "version=2.0.0" 2
new_repo; tag 1.0.0; commit one; commit two
label HEAD "semver:major"; label HEAD~1 "semver:minor"; run_step ""
check "major on the newest" 0 "version=2.0.0" 2
new_repo; tag 1.0.0; commit one; run_step ""
check "single commit" 0 "version=1.0.1" 1
grep -q "commits/$(git -C "$R" rev-parse HEAD)/pulls" "$STUB/calls" || fail "single commit: the API was not asked about HEAD"
# Only commits after the tag are asked about, never the tagged commit or its ancestors.
new_repo; commit before; tag 1.0.0; commit one; run_step ""
grep -q "commits/$(git -C "$R" rev-parse HEAD~1)/" "$STUB/calls" && fail "the tagged commit was asked about"
# The newest of several version tags is the base (version sort, not text sort).
new_repo; tag 1.9.0; commit one; tag 1.10.0; commit two; label HEAD "semver:minor"; run_step ""
check "version sort" 0 "version=1.11.0" 1

# 4. An override wins, without any API call, and is allowed on a tagged commit (recovery).
new_repo; tag 1.0.0; commit one; commit two; run_step "3.0.0"
check "override" 0 "version=3.0.0" 0
new_repo; commit one; run_step "1.0.0"
check "first release by override" 0 "version=1.0.0" 0
new_repo; commit one; tag 1.0.0; run_step "1.0.1"
check "override on a tagged commit" 0 "version=1.0.1" 0

# 5. A malformed override fails the step and writes no version.
new_repo; tag 1.0.0; commit one; run_step "v1.0.1"
check "malformed override" 2 none 0
new_repo; commit one; run_step "1.0"
check "malformed override, no tag" 2 none 0

# 6. An API failure fails the step; it never falls back to a patch release.
new_repo; tag 1.0.0; commit one; commit two; : > "$STUB/fail"; run_step ""
check "API failure" nonzero none 1

# 7. Only tags reachable from the pushed SHA count: a tag on unrelated history is no base, so nothing
# is released and the API is not called.
new_repo; tag 1.0.0; git -C "$R" checkout -q --orphan other; commit island; run_step ""
check "unrelated history" 0 "version=" 0

# 8. A higher tag that is NOT an ancestor of the pushed SHA (a hand-made tag on a side branch) is
# ignored: the version comes from the highest REACHABLE tag, and only its commits are asked about.
new_repo; tag 1.0.0
git -C "$R" checkout -q -b side; commit sidework; tag 2.0.0; git -C "$R" checkout -q main
commit one; run_step ""
check "side-branch tag ignored" 0 "version=1.0.1" 1
grep -q "commits/$(git -C "$R" rev-parse HEAD)/pulls" "$STUB/calls" || fail "side-branch tag: the API was not asked about HEAD"
grep -q "commits/$(git -C "$R" rev-parse side)/" "$STUB/calls" && fail "side-branch tag: the side commit was asked about"
# ...and the labels still raise the bump from the reachable tag.
new_repo; tag 1.4.0
git -C "$R" checkout -q -b side; commit sidework; tag 3.0.0; git -C "$R" checkout -q main
commit one; label HEAD "semver:minor"; run_step ""
check "side-branch tag, minor label" 0 "version=1.5.0" 1
# A side-branch tag that is LOWER than the reachable one changes nothing either.
new_repo; commit a; tag 1.2.0
git -C "$R" checkout -q -b side HEAD~1; commit sidework; tag 1.1.0; git -C "$R" checkout -q main
commit one; run_step ""
check "lower side-branch tag" 0 "version=1.2.1" 1
# A reachable tag that is not strict X.Y.Z (a pre-release) is not the base.
new_repo; tag 1.0.0; commit one; tag 1.1.0-rc1; commit two; run_step ""
check "reachable pre-release tag" 0 "version=1.0.1" 2

# 9. A prerelease tag is not a release: it is ignored as a base and as a tag at HEAD.
new_repo; tag 1.0.0; commit one; tag 2.0.0-alpha.1; run_step ""
check "prerelease tag at HEAD is not a release tag" 0 "version=1.0.1" 1

# The latest tag sits on a release commit, off the branch: the next version follows it, and a re-run of its source
# commit releases nothing.
release_commit() { # release_commit <version>: tags a stamped commit on top of HEAD and returns to main
  git -C "$R" checkout -q --detach
  echo "version = \"$1\"" > "$R/Cargo.toml"; git -C "$R" add -A; git -C "$R" commit -q -m "Release $1"
  tag "$1"; git -C "$R" checkout -q main
}
new_repo; tag 1.0.0; commit one; release_commit 1.0.1; commit two; run_step ""
check "latest tag on a release commit" 0 "version=1.0.2" 1
new_repo; tag 1.0.0; commit one; release_commit 1.0.1; run_step ""
check "HEAD already released through a release commit" 0 "version=" 0

# The release is made from the release commit: tag first, then a release that requires that tag.
"$PYTHON" - "$WORKFLOW" <<'PY'
import sys, yaml
steps = yaml.safe_load(open(sys.argv[1]))['jobs']['publish']['steps']
names = [step.get('name') for step in steps]
assert names[-2:] == ['Tag the release commit', 'Create the release'], f'publish must end by tagging, then releasing: {names}'
tag, release = steps[-2:]
assert tag['if'] == release['if'] == "steps.version.outputs.version != ''", 'both steps run only when there is a version'
assert tag['run'] == 'scripts/release/tag-release-commit.sh "$VERSION" "$SHA" Cargo.toml Cargo.lock', tag['run']
assert release['run'] == 'gh release create "$VERSION" --verify-tag --title "$VERSION" --generate-notes', release['run']
PY

# A failed run rerun after a later commit was released: its old history does not show that release, so without a check
# it computes that version again, or a lower one, and publishes old code. Nothing is released.
new_repo; tag 1.0.0; commit one; old="$(git -C "$R" rev-parse HEAD)"; commit two; tag 1.0.1
git -C "$R" checkout -q "$old"; run_step ""
check "rerun older than a release" 0 "version=" 0
grep -q '^::notice::1.0.1 ' "$STUB/stdout" || fail "rerun older than a release: the notice does not name 1.0.1"
new_repo; tag 1.0.0; commit one; old="$(git -C "$R" rev-parse HEAD)"; commit two; tag 1.1.0
git -C "$R" checkout -q "$old"; run_step ""
check "rerun older than a minor release" 0 "version=" 0
# ...also when the old run was a dispatch with a version,
new_repo; tag 1.0.0; commit one; old="$(git -C "$R" rev-parse HEAD)"; commit two; tag 1.0.2
git -C "$R" checkout -q "$old"; run_step "1.0.1"
check "rerun of an override older than a release" 0 "version=" 0
# ...while a later tag that is not a version does not count.
new_repo; tag 1.0.0; commit one; old="$(git -C "$R" rev-parse HEAD)"; commit two; tag 2.0.0-alpha.1
git -C "$R" checkout -q "$old"; run_step ""
check "a later prerelease tag does not count" 0 "version=1.0.1" 1

# ...including a release tagged on its release commit.
new_repo; tag 1.0.0; commit one; old="$(git -C "$R" rev-parse HEAD)"; commit two; release_commit 1.0.1
git -C "$R" checkout -q "$old"; run_step ""
check "rerun older than a release commit" 0 "version=" 0

# A failed publish job still has its version output, so signing must also require its success: otherwise it attests an
# archive for a commit this run did not release.
"$PYTHON" - "$WORKFLOW" <<'PY'
import sys, yaml
job = yaml.safe_load(open(sys.argv[1]))['jobs']['sign']
condition = ' '.join(job['if'].split())
assert condition == "${{ !cancelled() && needs.publish.result == 'success' && needs.publish.outputs.version != '' }}", \
    f'job sign must run only after a successful publish: {condition}'
PY

echo PASS
