#!/usr/bin/env bash
# (GNU date required: Linux and CI only.)
# Verify every advisory exception in deny.toml has an owner, review-by date,
# and rationale, has not passed its review-by date, and stays in sync with
# .github/workflows/ci.yml's cargo audit ignore list.
set -euo pipefail
cd "$(dirname "$0")/.."

today=$(date -u +%Y-%m-%d)
fail=0

# Extract lines inside [advisories] -> ignore = [ ... ]
ignore_block=$(awk '
  /^\[advisories\]/ { in_adv = 1; next }
  /^\[/ && in_adv { in_adv = 0 }
  in_adv && /^ignore[[:space:]]*=/ { in_ign = 1; next }
  in_ign && /^\]/ { in_ign = 0; next }
  in_ign { print }
' deny.toml)

if [ -z "$ignore_block" ]; then
  echo "error: could not find [advisories] ignore list in deny.toml" >&2
  exit 1
fi

deny_ids=()
while IFS= read -r line; do
  # Skip blank lines and standalone comments
  trimmed=$(printf '%s' "$line" | sed 's/^[[:space:]]*//')
  if [ -z "$trimmed" ] || [[ "$trimmed" == \#* ]]; then
    continue
  fi

  if [[ "$trimmed" =~ ^\"(RUSTSEC-[0-9]{4}-[0-9]+)\",[[:space:]]*#[[:space:]]*owner:[[:space:]]*(@[A-Za-z0-9_-]+)[[:space:]]*\|[[:space:]]*review-by:[[:space:]]*([0-9]{4}-[0-9]{2}-[0-9]{2})[[:space:]]*\|[[:space:]]*(.+)$ ]]; then
    id="${BASH_REMATCH[1]}"
    owner="${BASH_REMATCH[2]}"
    review_by="${BASH_REMATCH[3]}"
    rationale="${BASH_REMATCH[4]}"
    deny_ids+=("$id")

    if ! date -u -d "$review_by" +%Y-%m-%d >/dev/null 2>&1; then
      echo "error: $id ($owner) has invalid review-by date: $review_by" >&2
      fail=1
      continue
    fi

    if [[ "$review_by" < "$today" ]]; then
      echo "error: $id ($owner) review-by date $review_by has passed (today: $today) — $rationale" >&2
      fail=1
    fi
  else
    echo "error: malformed advisory ignore entry in deny.toml: $trimmed" >&2
    echo "       expected: \"RUSTSEC-YYYY-NNNN\", # owner: @handle | review-by: YYYY-MM-DD | rationale" >&2
    fail=1
  fi
done <<< "$ignore_block"

# Extract ignore list from .github/workflows/ci.yml's audit job
ci_ignore=$(awk '
  /^[[:space:]]*audit:/ { in_audit = 1; next }
  /^[[:space:]]*[a-zA-Z0-9_-]+:/ && !/^[[:space:]]{4,}/ && in_audit { in_audit = 0 }
  in_audit && /^[[:space:]]*ignore:[[:space:]]*/ {
    sub(/^[[:space:]]*ignore:[[:space:]]*/, "")
    print
    exit
  }
' .github/workflows/ci.yml)

if [ -z "$ci_ignore" ]; then
  echo "error: could not find audit ignore list in .github/workflows/ci.yml" >&2
  exit 1
fi

IFS=',' read -r -a ci_ids <<< "$ci_ignore"

deny_sorted=$(printf '%s\n' "${deny_ids[@]}" | sort -u)
ci_sorted=$(printf '%s\n' "${ci_ids[@]}" | tr -d ' \t\r' | grep -v '^$' | sort -u || true)

if [ "$deny_sorted" != "$ci_sorted" ]; then
  echo "error: advisory ignore list drift between deny.toml and .github/workflows/ci.yml:" >&2
  diff -u <(printf '%s\n' "$deny_sorted") <(printf '%s\n' "$ci_sorted") >&2 || true
  fail=1
fi

if [ "$fail" -eq 0 ]; then
  echo "advisory exceptions ok (${#deny_ids[@]} entries, all review-by dates >= $today, synced with ci.yml)"
fi
exit "$fail"
