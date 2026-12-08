#!/usr/bin/env bash
# Static contract checks for the #41 read-only release inspection. They keep the
# inspect workflow and scripts free of repository, release, and registry
# mutation paths, and compare the release config against an explicit base commit.
set -uo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$root" || exit 2
python3 -c 'import yaml' 2>/dev/null || { echo 'FAILED: python3 yaml module is required (apt: python3-yaml)' >&2; exit 1; }
total=0 bad=0
t() { total=$((total+1)); if [[ $2 == 0 ]]; then echo "ok: $1"; else echo "FAILED: $1" >&2; bad=$((bad+1)); fi; }
rc() { "$@" >/dev/null 2>&1 && echo 0 || echo 1; }
none() { grep -qE -e "$1" && echo 1 || echo 0; } # 0 when the pattern is absent from the files

live=release-please-config.json
insp=.github/workflows/release-inspect.yml legacy=.github/workflows/release-please.yml
code() { sed -e 's/[[:space:]]#.*$//' -e '/^[[:space:]]*#/d' "$@"; }

# Production flow: draft-first, staged and gated before publishing.
t "live config keeps rust release-type, v-tags and the app package" \
  "$(rc jq -e '."release-type" == "rust" and ."include-v-in-tag" == true and ."include-component-in-tag" == false and .packages.app."package-name" == "rustywx"' "$live")"
t "live config is draft-first while release-please.yml gates before promotion" "$(rc jq -e '.draft == true' "$live")"
t "live config forces tag creation for draft releases" "$(rc jq -e '."force-tag-creation" == true' "$live")"
t "release-please workflow still drives release-please" "$(rc grep -q 'googleapis/release-please-action@' "$legacy")"
# The live config must
# match the base except for the documented deltas: draft: true,
# force-tag-creation: true, and the root Cargo.lock extra-files entry
# (release-please's rust updater targets the nonexistent app/Cargo.lock). Any
# other config change, or any other extra-files value, fails.
lock_extra='[{"type":"toml","path":"/Cargo.lock","jsonpath":"$.package[?(@.name.value==\u0027rustywx\u0027)].version"}]'
strip_deltas='del(.packages.app["extra-files"], .draft, .["force-tag-creation"])'
legacy_unchanged() {
  local base=${RELEASE_CONTRACT_BASE:-} ancestor
  [[ $base =~ ^[0-9a-f]{40}$ ]] && git cat-file -e "$base^{commit}" 2>/dev/null || return 1
  ancestor=$(git merge-base HEAD "$base" 2>/dev/null) || return 1
  if git diff --quiet "$ancestor" -- "$live"; then return 0; fi
  [[ $(git show "$ancestor:$live" | jq -S -c "$strip_deltas") == "$(jq -S -c "$strip_deltas" "$live")" ]] || return 1
  [[ $(git show "$ancestor:$live" | jq -c '.draft // null') == null || $(git show "$ancestor:$live" | jq -c '.draft // null') == true ]] || return 1
  [[ $(jq -c '.draft' "$live") == true ]] || return 1
  [[ $(git show "$ancestor:$live" | jq -c '.["force-tag-creation"] // null') == null || $(git show "$ancestor:$live" | jq -c '.["force-tag-creation"] // null') == true ]] || return 1
  [[ $(jq -c '.["force-tag-creation"]' "$live") == true ]] || return 1
  local base_extra
  base_extra=$(git show "$ancestor:$live" | jq -S -c '.packages.app["extra-files"] // null')
  [[ $base_extra == null || $base_extra == "$(jq -S -c . <<<"$lock_extra")" ]] || return 1
  [[ $(jq -S -c '.packages.app["extra-files"]' "$live") == "$(jq -S -c . <<<"$lock_extra")" ]]
}
t "live config differs only by the documented draft, force-tag-creation and Cargo.lock extra-files deltas" \
  "$(rc legacy_unchanged)"
t "release-please manifest and Cargo version agree" \
  "$(rc test "$(jq -r .app .release-please-manifest.json)" = "$(awk -F '"' '/^version = / { print $2; exit }' app/Cargo.toml)")"
t "nothing dispatches or reruns the legacy workflow" \
  "$(code .github/workflows/*.yml $(find scripts -maxdepth 1 -name '*.sh' ! -name 'test-release-contract.sh' -print) | grep -qE 'gh (workflow run|run rerun)|actions/workflows/release-please|release-please\.yml/(dispatches|rerun)' && echo 1 || echo 0)"

# Manifests
t "production manifest is exactly 10 unique assets" \
  "$(rc test "$(grep -vE '^(#|$)' .github/release/manifest.production.txt | sort -u | wc -l)" = 10)"
rows() { grep -vE '^(#|$)' "$1" | LC_ALL=C sort; }
extra=$(LC_ALL=C comm -13 <(rows .github/release/manifest.production.txt) <(rows .github/release/manifest.rehearsal-signed.txt))
missing=$(LC_ALL=C comm -23 <(rows .github/release/manifest.production.txt) <(rows .github/release/manifest.rehearsal-signed.txt))
t "signed rehearsal manifest = production + exactly the two throwaway pubkeys" \
  "$([[ -z $missing && $(grep -c . <<<"$extra") == 2 && $(grep -c rehearsal-pubkey <<<"$extra") == 2 ]] && echo 0 || echo 1)"
t "production manifest has no globs or rehearsal files" "$(rows .github/release/manifest.production.txt | none '[*?]|rehearsal')"

# Inspect workflow: read-only by construction
py_file() { local f=$1; shift; python3 -I - "$f" <<PY >/dev/null 2>&1 && echo 0 || echo 1
import sys, yaml
w = yaml.safe_load(open(sys.argv[1]))
on = w.get(True, w.get('on'))
jobs = w['jobs']
$1
PY
}
py() { py_file "$insp" "$1"; }
t "release-please restricts workflow_dispatch recovery and resolve to refs/heads/main before checkout" \
  "$(py_file "$legacy" '
for job_name in ("recovery", "resolve"):
    steps = jobs[job_name]["steps"]
    guard_idx = next(
        (i for i, s in enumerate(steps) if "GITHUB_REF == refs/heads/main" in s.get("run", "")),
        None,
    )
    checkout_indices = [
        i for i, s in enumerate(steps) if str(s.get("uses", "")).startswith("actions/checkout@")
    ]
    assert guard_idx is not None and checkout_indices and guard_idx < min(checkout_indices)
')"
t "release-please runs cold without rust-cache or actions/cache" \
  "$(py_file "$legacy" '
for j in jobs.values():
    for s in j.get("steps", []):
        uses = str(s.get("uses", ""))
        assert not uses.startswith(("Swatinem/rust-cache", "actions/cache"))
')"
t "release-please checks out helpers at github.sha and enforces main ancestry in resolve" \
  "$(py_file "$legacy" '
resolve_steps = jobs["resolve"]["steps"]
resolve_co = next(s for s in resolve_steps if str(s.get("uses", "")).startswith("actions/checkout@"))
assert resolve_co["with"]["ref"] == "$" + "{{ github.sha }}"
assert resolve_co["with"]["fetch-depth"] == 0
assert resolve_co["with"]["persist-credentials"] is False
resolve_run = next(s["run"] for s in resolve_steps if s.get("id") == "resolve")
guard = "git merge-base --is-ancestor \"$source_sha\" \"$HELPER_SHA\""
lines = [l.strip() for l in resolve_run.splitlines()]
gi = lines.index("if ! " + guard + "; then")  # live, uncommented guard
assert "exit 1" in lines[gi + 1:gi + 4] and "fi" in lines[gi + 1:gi + 5]
assert resolve_run.index(guard) < resolve_run.index(">> \"$GITHUB_OUTPUT\"")
for job_name, job in jobs.items():
    if not job_name.startswith(("build-", "publish-", "gate")):
        continue
    for s in job["steps"]:
        if str(s.get("uses", "")).startswith("actions/checkout@"):
            with_ = s["with"]
            assert with_["persist-credentials"] is False
            expected = "needs.resolve.outputs.source_sha" if with_.get("path") == "source" else "github.sha"
            assert with_["ref"] == "$" + "{{ " + expected + " }}"
')"
t "release-please overwrite_assets dispatch input defaults to false" \
  "$(py_file "$legacy" '
inp = on["workflow_dispatch"]["inputs"]["overwrite_assets"]
assert inp["type"] == "boolean" and inp["default"] is False
')"
t "release-inspect triggers only on workflow_dispatch" "$(py 'assert set(on) == {"workflow_dispatch"}')"
t "release-inspect top-level permissions are empty" "$(py 'assert w["permissions"] == {}')"
t "release-inspect has exactly the guard, preflight and resolve jobs" "$(py 'assert set(jobs) == {"guard", "preflight", "resolve"}')"
t "every job is contents: read only, with no environment" \
  "$(py 'assert all(j["permissions"] == {"contents": "read"} and "environment" not in j for j in jobs.values())')"
t "release-inspect has no write scope, environment, secret or writer switch" \
  "$(code "$insp" | none 'write|environment:|secrets\.|RELEASE_WRITERS_ENABLED|CRATES_PUBLISH_ENABLED')"
t "release-inspect runs no cargo" "$(code "$insp" | none '(^|[[:space:]])cargo[[:space:]]')"
t "every checkout is pinned to a SHA with persist-credentials: false" \
  "$(py 'import re
for j in jobs.values():
    for s in j["steps"]:
        if str(s.get("uses", "")).startswith("actions/checkout@"):
            assert re.fullmatch(r"actions/checkout@[0-9a-f]{40}", s["uses"]) and s["with"]["persist-credentials"] is False')"

# Scripts: no repository, release, or registry mutation path
t "no stage or promote script exists" "$(ls scripts/release-stage.sh scripts/release-promote.sh >/dev/null 2>&1 && echo 1 || echo 0)"
t "release scripts have no write, delete, upload, publish or --apply path" \
  "$(code scripts/release-preflight.sh scripts/release-resolve.sh scripts/release-common.sh scripts/crates-index-check.sh | none 'release upload|-X|--method|--input|gh release|git (tag|push)|cargo publish|--clobber|--apply|gh api[^|]*[[:space:]]-[fF][[:space:]]')"
t "release scripts call gh only as 'gh api <GET path>'" \
  "$(code scripts/release-preflight.sh scripts/release-resolve.sh scripts/release-common.sh | grep -E '(^|[^a-z_-])gh ' | grep -vE 'gh api|need_tools|command -v' | grep -q . && echo 1 || echo 0)"

echo "$total checks, $bad failed"
[[ $bad == 0 ]]
