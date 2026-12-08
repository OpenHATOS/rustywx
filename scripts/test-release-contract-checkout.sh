#!/usr/bin/env bash
# Exercise the contract in a checkout without a local main branch.
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
base=$(git -C "$root" rev-parse HEAD^)
git clone -q --no-local --depth 1 --no-checkout "file://$root" "$tmp/checkout"
git -C "$tmp/checkout" checkout -q --detach HEAD
git -C "$tmp/checkout" fetch -q --unshallow
# Test the current fixture, including uncommitted changes.
cp "$root/scripts/test-release-contract.sh" "$tmp/checkout/scripts/"
cp "$root/.github/workflows/release-please.yml" "$tmp/wf.good"
cp "$tmp/wf.good" "$tmp/checkout/.github/workflows/release-please.yml"
cd "$tmp/checkout"
if git show-ref --verify --quiet refs/heads/main; then
  echo "local main branch unexpectedly exists" >&2
  exit 1
fi
RELEASE_CONTRACT_BASE=$base scripts/test-release-contract.sh
if RELEASE_CONTRACT_BASE=0000000000000000000000000000000000000000 scripts/test-release-contract.sh >/dev/null 2>&1; then
  echo 'invalid base unexpectedly passed' >&2; exit 1
fi
sed -i 's@googleapis/release-please-action@@g' .github/workflows/release-please.yml
if RELEASE_CONTRACT_BASE=$base scripts/test-release-contract.sh >/dev/null 2>&1; then
  echo 'missing release-please action unexpectedly passed' >&2; exit 1
fi
cp "$tmp/wf.good" .github/workflows/release-please.yml

# Lock extra-files, draft, and force-tag-creation deltas: base without them (positive), then mutations (negative).
cfg=release-please-config.json
cp "$cfg" "$tmp/cfg.good"
jq 'del(.packages.app["extra-files"], .draft, .["force-tag-creation"])' "$tmp/cfg.good" > "$cfg"
git -c user.name=t -c user.email=t@t commit -q -am 'fixture base without documented deltas'
fbase=$(git rev-parse HEAD)
cp "$tmp/cfg.good" "$cfg"
git -c user.name=t -c user.email=t@t commit -q -am 'fixture add documented deltas'
RELEASE_CONTRACT_BASE=$fbase scripts/test-release-contract.sh >/dev/null \
  || { echo 'documented release-please-config.json deltas unexpectedly failed' >&2; exit 1; }
mutate() { # name, jq filter
  jq "$2" "$tmp/cfg.good" > "$cfg"
  if RELEASE_CONTRACT_BASE=$fbase scripts/test-release-contract.sh >/dev/null 2>&1; then
    echo "mutation unexpectedly passed: $1" >&2; exit 1
  fi
}
mutate 'missing force-tag-creation' 'del(.["force-tag-creation"])'
mutate 'force-tag-creation false' '.["force-tag-creation"] = false'
mutate 'missing draft' 'del(.draft)'
mutate 'extra-files path' '.packages.app["extra-files"][0].path = "/other/Cargo.lock"'
mutate 'extra-files jsonpath' '.packages.app["extra-files"][0].jsonpath = "$.package[0].version"'
mutate 'extra extra-files entry' '.packages.app["extra-files"] += [{"type":"json","path":"/x.json","jsonpath":"$.v"}]'
mutate 'unrelated config key' '.["bump-minor-pre-major"] = true'
cp "$tmp/cfg.good" "$cfg"
sed -i 's@googleapis/release-please-action@@g' .github/workflows/release-please.yml
if RELEASE_CONTRACT_BASE=$fbase scripts/test-release-contract.sh >/dev/null 2>&1; then
  echo 'missing release-please action with lock delta unexpectedly passed' >&2; exit 1
fi
cp "$tmp/wf.good" .github/workflows/release-please.yml
sed -i 's@refs/heads/main@refs/heads/other@g' .github/workflows/release-please.yml
if RELEASE_CONTRACT_BASE=$fbase scripts/test-release-contract.sh >/dev/null 2>&1; then
  echo 'missing refs/heads/main guard unexpectedly passed' >&2; exit 1
fi
cp "$tmp/wf.good" .github/workflows/release-please.yml

# Negative fixtures for cold-build, ancestry guard, fetch-depth, and helper ref.
python3 - <<'PY'
with open(".github/workflows/release-please.yml") as f:
    text = f.read()
needle = "      - name: Check the committed lock is current\n"
cache_step = (
    "      - uses: Swatinem/rust-cache@42dc69e1aa15d09112580998cf2ef0119e2e91ae  # v2\n"
    "        with:\n"
    "          lookup-only: true\n"
)
assert needle in text
with open(".github/workflows/release-please.yml", "w") as f:
    f.write(text.replace(needle, cache_step + needle, 1))
PY
if RELEASE_CONTRACT_BASE=$fbase scripts/test-release-contract.sh >/dev/null 2>&1; then
  echo 'reintroduced rust-cache unexpectedly passed' >&2; exit 1
fi
cp "$tmp/wf.good" .github/workflows/release-please.yml

sed -i 's@git merge-base --is-ancestor@true@g' .github/workflows/release-please.yml
if RELEASE_CONTRACT_BASE=$fbase scripts/test-release-contract.sh >/dev/null 2>&1; then
  echo 'missing ancestry guard unexpectedly passed' >&2; exit 1
fi
cp "$tmp/wf.good" .github/workflows/release-please.yml

sed -i 's@fetch-depth: 0@fetch-depth: 1@g' .github/workflows/release-please.yml
if RELEASE_CONTRACT_BASE=$fbase scripts/test-release-contract.sh >/dev/null 2>&1; then
  echo 'shallow resolve checkout unexpectedly passed' >&2; exit 1
fi
cp "$tmp/wf.good" .github/workflows/release-please.yml

sed -i '0,/ref: \${{ github.sha }}/s//ref: ${{ needs.resolve.outputs.helper_sha }}/' .github/workflows/release-please.yml
if RELEASE_CONTRACT_BASE=$fbase scripts/test-release-contract.sh >/dev/null 2>&1; then
  echo 'indirect helper_sha checkout ref unexpectedly passed' >&2; exit 1
fi
cp "$tmp/wf.good" .github/workflows/release-please.yml
echo 'checkout regression passed'
