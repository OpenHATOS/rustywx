# Supply Chain Security

This document describes the dependency and supply-chain controls for `rustywx`, how exceptions and audits are reviewed, and how target-specific dependencies are verified across all shipped platforms.

## Controls Overview

1. **`cargo-deny` (`deny.toml`)**
   - Checks advisories, licenses, bans (wildcards, duplicates), and crate sources across all four shipped targets (`all-features = true`):
     - `x86_64-unknown-linux-gnu`
     - `aarch64-unknown-linux-gnu`
     - `aarch64-apple-darwin`
     - `x86_64-pc-windows-msvc`
   - Every `[advisories].ignore` entry carries an inline metadata comment with:
     - `owner: @kerryhatcher`
     - `review-by: YYYY-MM-DD` (90-day review window)
     - a one-line rationale
   - `scripts/check-advisory-exceptions.sh` fails CI if any `review-by` date has passed or if `.github/workflows/ci.yml`'s `audit` job ignore list drifts from `deny.toml`.

2. **`cargo-audit` (`.github/workflows/ci.yml` & `.github/workflows/supply-chain.yml`)**
   - Scans `Cargo.lock` against the RustSec advisory database.
   - Uses the same `RUSTSEC-*` ignore list as `deny.toml`, verified by `scripts/check-advisory-exceptions.sh`.

3. **`cargo-vet` (`supply-chain/`)**
   - `supply-chain/config.toml` imports audits from:
     - `mozilla` (`https://raw.githubusercontent.com/mozilla/supply-chain/main/audits.toml`)
     - `google` (`https://raw.githubusercontent.com/google/rust-crate-audits/main/audits.toml`)
     - `bytecode-alliance` (`https://raw.githubusercontent.com/bytecodealliance/wasmtime/main/supply-chain/audits.toml`)
   - `supply-chain/imports.lock` pins the imported audit state so CI and scheduled scans run `cargo vet --locked` without unreviewed remote changes.
   - Baseline `[[exemptions.*]]` entries created at initialization are **not** machine-time-limited: cargo-vet has no expiry field, so nothing enforces a deadline for them, unlike the advisory exceptions in `deny.toml`, whose review-by dates are enforced by `scripts/check-advisory-exceptions.sh`. The owner is `@kerryhatcher` and the manual review target is `2027-03-08`.
  - Honest baseline: of the locked crate versions, 535 are covered only by exemptions (not reviewed), 87 are fully audited through imported upstream audits and 2 partially. No audits were written in this repository. `cargo vet --locked` passing means the exemptions and imports cover the lockfile, not that the dependencies were reviewed here.

4. **Dependabot (`.github/dependabot.yml`)**
   - Weekly grouped updates (Mondays 09:00 UTC) for both `cargo` and `github-actions` ecosystems.
   - Enforces a 7-day publication cooldown (`cooldown: default-days: 7`). Because `rustywx` targets Rust MSRV `1.88.0`, publication-age gating is handled in Dependabot rather than Cargo's nightly-only `minimal-versions`/publication-age options.
   - `cargo` updates are grouped into `iced-graphics`, `nexrad`, `networking-async`, `dev-dependencies`, and `minor-and-patch`.

5. **Scheduled Weekly Scan (`.github/workflows/supply-chain.yml`)**
   - Runs every Monday at 09:00 UTC (and on `workflow_dispatch`) with least-privilege `contents: read` permissions, SHA-pinned actions, and `persist-credentials: false`.
   - Executes `cargo deny check`, `scripts/check-advisory-exceptions.sh`, `cargo audit`, and `cargo vet --locked`.

## Ownership & Review Process

- **Owner:** `@kerryhatcher` triages all `cargo-deny`, `cargo-audit`, `cargo-vet`, and Dependabot security findings.
- **Advisory exceptions:** When adding or renewing a `RUSTSEC-*` ignore in `deny.toml`:
  1. Add an entry with `# owner: @kerryhatcher | review-by: YYYY-MM-DD | <rationale>` (90 days out).
  2. Update the `ignore:` list in `.github/workflows/ci.yml`'s `audit` job to match.
  3. Run `scripts/check-advisory-exceptions.sh` to confirm formatting, dates, and sync.
- **`cargo-vet` audits and exemptions:**
  - Identify small review candidates: `cargo vet suggest`
  - Inspect version deltas: `cargo vet diff <crate> <old> <new>`
  - Record a maintainer audit: `cargo vet certify <crate> <version>`
  - Prune exemptions satisfied by upstream imports or dependency updates: `cargo vet prune`
  - Reformat store if edited: `cargo vet fmt`
  - Verify CI behavior locally: `cargo vet --locked`

## Verifying Target-Specific Dependencies

To verify that platform-specific crates are included in the resolved dependency graph for each shipped target, run `cargo tree --locked --all-features --target <triple>`:

```sh
for t in \
  x86_64-unknown-linux-gnu \
  aarch64-unknown-linux-gnu \
  aarch64-apple-darwin \
  x86_64-pc-windows-msvc
do
  echo "=== $t ==="
  cargo tree --locked --all-features --target "$t" --prefix none \
    | grep -E '^(wayland-client|x11rb|objc2-core-location|windows-sys|windows-link|core-foundation|smithay-client-toolkit) ' \
    | sort -u
done
```

Observed platform-specific crates per target:

- `x86_64-unknown-linux-gnu` / `aarch64-unknown-linux-gnu`: `smithay-client-toolkit` (`v0.19.2`, `v0.20.0`), `wayland-client` (`v0.31.15`), `x11rb` (`v0.13.2`)
- `aarch64-apple-darwin`: `core-foundation` (`v0.9.4`, `v0.10.1`), `objc2-core-location` (`v0.3.2`)
- `x86_64-pc-windows-msvc`: `windows-link` (`v0.2.1`), `windows-sys` (`v0.52.0`, `v0.61.2`)

## Verification Log (2026-12-08)

| Command | Result | Notes / Existing Findings |
|---|---|---|
| `scripts/check-advisory-exceptions.sh` | Passed (exit 0) | 7 entries verified, all `review-by` dates `>= 2026-12-08`, synced with `.github/workflows/ci.yml` |
| `cargo deny --locked check --hide-inclusion-graph` | Passed (exit 0) | `advisories ok, bans ok, licenses ok, sources ok`; reports existing warnings for duplicate crate versions, 5 unused license allowances (`CC-BY-SA-4.0`, `CDLA-Permissive-2.0`, `OFL-1.1`, `OpenSSL`, `Ubuntu-font-1.0`), and yanked `pin-project-lite 0.2.17` |
| `cargo audit` | Exited 0 with 10 warnings | Reports existing `unmaintained` warnings (`chrono 0.4.45` `RUSTSEC-2026-0543`, `paste 1.0.15` `RUSTSEC-2024-0436`, `rustybuzz 0.20.1` `RUSTSEC-2026-0206`, `ttf-parser 0.21.1`/`0.25.1` `RUSTSEC-2026-0192`, `zbus_names 4.3.5` `RUSTSEC-2026-0371`, `zvariant 5.15.1` `RUSTSEC-2026-0370`, `zvariant_derive 5.15.1` `RUSTSEC-2026-0372`), `unsound` warning (`lru 0.16.4` `RUSTSEC-2026-0253` via `cryoglyph -> iced_wgpu`), and `yanked` warning (`pin-project-lite 0.2.17`) |
| `cargo vet --locked` | Passed (exit 0) | `Vetting Succeeded (87 fully audited, 2 partially audited, 535 exempted)` |
| `actionlint .github/workflows/*.yml` | Passed (exit 0) | No findings |
| `zizmor --format plain .github/workflows` | Passed (exit 0) | No findings (`3 ignored, 58 suppressed`) |
| `typos --config typos.toml` | Passed (exit 0) | No findings |
