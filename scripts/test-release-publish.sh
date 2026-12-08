#!/usr/bin/env bash
# Fixture tests for the publish-release upload-selection logic in
# .github/workflows/release-please.yml against a stub `gh`. No network, no credentials.
set -uo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$here/.." && pwd)
python3 -I -c 'import yaml' 2>/dev/null || { echo 'FAILED: python3 yaml module is required (apt: python3-yaml)' >&2; exit 1; }

work=$(mktemp -d) || exit 2
trap 'rm -rf "$work"' EXIT

upload_script="$work/upload.sh"
python3 -I - "$root/.github/workflows/release-please.yml" "$upload_script" <<'PY'
import sys, yaml
w = yaml.safe_load(open(sys.argv[1]))
steps = w["jobs"]["publish-release"]["steps"]
step = next(s for s in steps if s.get("name") == "Upload assets and promote release")
open(sys.argv[2], "w").write(step["run"])
PY

mkdir -p "$work/bin"
cat >"$work/bin/gh" <<'GH'
#!/usr/bin/env bash
set -euo pipefail
case "${1:-} ${2:-}" in
  "api --paginate")
    cat "$STUB_RELEASES_FILE"
    ;;
  "release upload")
    shift 2
    printf '%s\n' "---CALL---" >>"$STUB_UPLOAD_LOG"
    printf '%s\n' "$@" >>"$STUB_UPLOAD_LOG"
    ;;
  "release view")
    # Final state: assets already on the release plus everything uploaded.
    # STUB_DROP_ASSET simulates an asset that vanished.
    {
      jq -sr --arg t "$3" '.[][] | select(.tag_name == $t) | .assets[]?.name' "$STUB_RELEASES_FILE"
      { grep -v -e '^---CALL---$' -e '^--' "$STUB_UPLOAD_LOG" || true; } | xargs -r -n1 basename
    } | { if [ -n "${STUB_DROP_ASSET:-}" ]; then grep -vxF -- "$STUB_DROP_ASSET" || true; else cat; fi; }
    ;;
  "release edit")
    shift 2
    printf '%s\n' "$@" >>"$STUB_EDIT_LOG"
    ;;
  "release create")
    shift 2
    printf '%s\n' "$@" >>"$STUB_CREATE_LOG"
    ;;
  *)
    echo "unexpected gh invocation: $*" >&2
    exit 99
    ;;
esac
GH
chmod +x "$work/bin/gh"

total=0
bad=0
check() {
  local name=$1 ok=$2
  total=$((total + 1))
  if [[ $ok == 0 ]]; then
    echo "ok: $name"
  else
    echo "FAILED: $name" >&2
    bad=$((bad + 1))
  fi
}

ver=0.11.0
tag="v$ver"
win_zip="rustywx-${ver}-x86_64-pc-windows-msvc.zip"

setup_case() {
  local case_dir="$work/case"
  rm -rf "$case_dir"
  mkdir -p "$case_dir/.github/release"
  cp "$root/.github/release/manifest.production.txt" "$case_dir/.github/release/manifest.production.txt"
  while IFS=' ' read -r job name; do
    [[ -z $job || $job == \#* ]] && continue
    local path="$case_dir/artifacts/$job/${name//@VERSION@/$ver}"
    mkdir -p "$(dirname "$path")"
    printf 'dummy-%s\n' "$name" >"$path"
  done <"$case_dir/.github/release/manifest.production.txt"
  for arch in x86_64 aarch64; do
    for ext in deb rpm flatpak; do
      local path="$case_dir/artifacts/distro-$arch/rustywx-${ver}-${arch}.${ext}"
      mkdir -p "$(dirname "$path")"
      printf 'dummy-%s-%s\n' "$arch" "$ext" >"$path"
    done
  done
  export STUB_RELEASES_FILE="$case_dir/releases.json"
  export STUB_UPLOAD_LOG="$case_dir/upload.log"
  export STUB_EDIT_LOG="$case_dir/edit.log"
  export STUB_CREATE_LOG="$case_dir/create.log"
  : >"$STUB_UPLOAD_LOG"
  : >"$STUB_EDIT_LOG"
  : >"$STUB_CREATE_LOG"
}

run_upload() {
  local overwrite=$1
  local case_dir="$work/case"
  (
    cd "$case_dir" || exit 2
    PATH="$work/bin:$PATH" \
    GH_TOKEN=stub-token \
    REPO=o/r \
    TAG="$tag" \
    VERSION="$ver" \
    OVERWRITE_ASSETS="$overwrite" \
    bash "$upload_script"
  ) >"$case_dir/stdout.log" 2>"$case_dir/stderr.log"
}

# Case 1: Published release with only Windows zip, OVERWRITE_ASSETS=false -> upload 15 missing files without --clobber
setup_case
jq -n --arg t "$tag" --arg w "$win_zip" '[{tag_name: $t, draft: false, assets: [{name: $w}]}]' >"$STUB_RELEASES_FILE"
run_upload false
rc=$?
upload_calls=$(grep -c '^---CALL---$' "$STUB_UPLOAD_LOG" || true)
uploaded_files=$(grep -v -e '^---CALL---$' -e "^$tag$" -e '^--clobber$' "$STUB_UPLOAD_LOG" || true)
uploaded_count=$(grep -c . <<<"$uploaded_files" || true)
has_clobber=$(grep -cx -- '--clobber' "$STUB_UPLOAD_LOG" || true)
has_win=$(grep -Fq "$win_zip" "$STUB_UPLOAD_LOG" && echo 1 || echo 0)
has_notice=$(grep -Fq "::notice::" "$work/case/stdout.log" && grep -Fq "$win_zip" "$work/case/stdout.log" && echo 0 || echo 1)
no_edit_create=$([[ ! -s $STUB_EDIT_LOG && ! -s $STUB_CREATE_LOG ]] && echo 0 || echo 1)
check "case 1: published release with Windows zip only + overwrite=false exits 0" "$([[ $rc == 0 ]] && echo 0 || echo 1)"
check "case 1: uploads once with 15 missing files and no --clobber" "$([[ $upload_calls == 1 && $uploaded_count == 15 && $has_clobber == 0 && $has_win == 0 ]] && echo 0 || echo 1)"
check "case 1: logs skipped Windows zip via ::notice:: and does not edit/create" "$([[ $has_notice == 0 && $no_edit_create == 0 ]] && echo 0 || echo 1)"

# Case 2: Published release with all 16 assets present, OVERWRITE_ASSETS=false -> no-op
setup_case
all_names=()
while IFS=' ' read -r job name; do
  [[ -z $job || $job == \#* ]] && continue
  all_names+=("${name//@VERSION@/$ver}")
done <"$work/case/.github/release/manifest.production.txt"
for arch in x86_64 aarch64; do
  for ext in deb rpm flatpak; do
    all_names+=("rustywx-${ver}-${arch}.${ext}")
  done
done
printf '%s\n' "${all_names[@]}" | jq -R . | jq -s --arg t "$tag" '[{tag_name: $t, draft: false, assets: [.[ ] | {name: .}]}]' >"$STUB_RELEASES_FILE"
run_upload false
rc=$?
check "case 2: published release with all 16 assets + overwrite=false is a no-op" \
  "$([[ $rc == 0 && ! -s $STUB_UPLOAD_LOG ]] && grep -Fq 'nothing to upload' "$work/case/stdout.log" && echo 0 || echo 1)"

# Case 3: Published release with Windows zip, OVERWRITE_ASSETS=true -> --clobber all 16 files, no edit
setup_case
jq -n --arg t "$tag" --arg w "$win_zip" '[{tag_name: $t, draft: false, assets: [{name: $w}]}]' >"$STUB_RELEASES_FILE"
run_upload true
rc=$?
uploaded_count=$(grep -v -e '^---CALL---$' -e "^$tag$" -e '^--clobber$' "$STUB_UPLOAD_LOG" | grep -c . || true)
has_clobber=$(grep -cx -- '--clobber' "$STUB_UPLOAD_LOG" || true)
check "case 3: published release + overwrite=true uses --clobber for all 16 files without edit" \
  "$([[ $rc == 0 && $uploaded_count == 16 && $has_clobber == 1 && ! -s $STUB_EDIT_LOG ]] && echo 0 || echo 1)"

# Case 4: Draft release with Windows zip, OVERWRITE_ASSETS=false -> --clobber all 16 files + promote
setup_case
jq -n --arg t "$tag" --arg w "$win_zip" '[{tag_name: $t, draft: true, assets: [{name: $w}]}]' >"$STUB_RELEASES_FILE"
run_upload false
rc=$?
uploaded_count=$(grep -v -e '^---CALL---$' -e "^$tag$" -e '^--clobber$' "$STUB_UPLOAD_LOG" | grep -c . || true)
has_clobber=$(grep -cx -- '--clobber' "$STUB_UPLOAD_LOG" || true)
edited=$(tr '\n' ' ' <"$STUB_EDIT_LOG")
check "case 4: draft release uploads all 16 with --clobber and promotes" \
  "$([[ $rc == 0 && $uploaded_count == 16 && $has_clobber == 1 && $edited == "$tag --draft=false " ]] && echo 0 || echo 1)"

# Case 5: Published release with Windows zip, one missing local file -> fails before any upload
setup_case
jq -n --arg t "$tag" --arg w "$win_zip" '[{tag_name: $t, draft: false, assets: [{name: $w}]}]' >"$STUB_RELEASES_FILE"
rm "$work/case/artifacts/build-macos-aarch64/rustywx-${ver}-aarch64-apple-darwin.tar.gz"
run_upload false
rc=$?
check "case 5: missing local file fails before any upload" \
  "$([[ $rc != 0 && ! -s $STUB_UPLOAD_LOG ]] && echo 0 || echo 1)"

# Case 6: an expected asset is missing from the release after upload -> job fails
setup_case
jq -n --arg t "$tag" --arg w "$win_zip" '[{tag_name: $t, draft: false, assets: [{name: $w}]}]' >"$STUB_RELEASES_FILE"
STUB_DROP_ASSET="rustywx-${ver}-aarch64-apple-darwin.tar.gz" run_upload false
rc=$?
check "case 6: asset missing after upload fails the step" \
  "$([[ $rc != 0 ]] && grep -Fq 'missing from release' "$work/case/stderr.log" && echo 0 || echo 1)"

echo "$total checks, $bad failed"
[[ $bad == 0 ]]
