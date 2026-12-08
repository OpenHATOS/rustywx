# Production release pipeline (issue #41)

Status: **The production release workflow (`release-please.yml`) is draft-first, staged, and gated before any asset upload, release promotion, or crates.io publication.**

## Production release flow

`release-please-config.json` configures `release-type: rust`, `include-v-in-tag: true`, `include-component-in-tag: false`, `draft: true`, `force-tag-creation: true`, and the root `/Cargo.lock` `extra-files` updater. `force-tag-creation: true` ensures the lightweight git tag `vX.Y.Z` is created alongside the draft GitHub release so `resolve` and `release-inspect.yml` can bind the exact tag commit before promotion. If `release-please` creates the tag and the subsequent `POST /releases` fails, an orphan tag is left behind (`releases_created` remains `false`) and can be recovered via `workflow_dispatch`, where `publish-release` creates the draft release.

`.github/workflows/release-please.yml` runs two entry paths into a five-stage pipeline, with `cancel-in-progress: false` concurrency and job timeouts. Workflow-level `concurrency` separates pushes (`release-please-refs/heads/main`) from dispatches (`release-please-dispatch-<tag>`), while cross-run per-tag serialization comes from the three job-level groups (`release-gate-<tag>`, `release-publish-<tag>`, and `release-crate-<tag>`):

1. **Normal release (`push` to `main`)**: `release-please` maintains the release PR and, on merge, creates the `vX.Y.Z` tag and a **draft** GitHub release.
2. **Recovery dispatch (`workflow_dispatch`)**: restricted to `refs/heads/main` (enforced before checkout in both `recovery` and `resolve`). Takes `tag_name` (`vX.Y.Z`) and optional boolean `overwrite_assets` (default `false`). Validates the tag regex and that `app/Cargo.toml` and `.release-please-manifest.json` at the tag match the tag version.
3. **`resolve`**: enforces `refs/heads/main` before checkout, checks out `github.sha` with `fetch-depth: 0`, peels the tag to `source_sha`, and enforces `git merge-base --is-ancestor "$source_sha" "$HELPER_SHA"` (failing closed with no exceptions) so only commits reviewed on `main` can be built with release credentials. It locks `source_sha` and `helper_sha` (`github.sha` on `main`), and checks required helper scripts and `.github/release/manifest.production.txt`. The build jobs and `publish-crate` check out the helper tree directly at `github.sha` and verify `HEAD` against `helper_sha`; `gate` and `publish-release` check out `github.sha` and consume `helper_sha` for artifact `--head-sha` verification without re-checking `HEAD`.
4. **Target builds (4 jobs, `timeout-minutes: 60`)**: `build-linux-x86_64`, `build-linux-aarch64`, `build-macos-aarch64`, and `build-windows-x86_64` check out `source_sha` and `github.sha` (verified against `helper_sha`) separately, run cold without `Swatinem/rust-cache` (even `lookup-only: true` still runs the post-job cache save; removing the action removes its restore and save calls but does not deny the runner's cache access, see Known gaps), verify `--locked` builds, package release artifacts (with `RELEASE_SIGN_MODE=production` on Linux and `.deb`/`.rpm`/`.flatpak` distro packages), and upload immutable run-attempt artifacts.
5. **`gate` (`timeout-minutes: 30`)**: fetches the four target artifacts with `scripts/fetch-artifact.sh` (verifying run ID, attempt, artifact ID, head SHA, and raw ZIP SHA-256 digest) and runs `scripts/release-gate.sh --mode production` against `.github/release/manifest.production.txt`. Fails closed on any missing or unverified target.
6. **`publish-release` (`timeout-minutes: 30`)**: runs only when `gate` succeeds with `pass == 'true'`. Fetches both the gated target artifacts and the Linux distro package artifacts, verifies all 16 files exist locally before any upload, and creates a draft release if none exists for the tag. On a draft release, it uploads all assets with `--clobber` and promotes the draft via `gh release edit --draft=false`. On an already-published release with `overwrite_assets=false` (default), it uploads only assets not already present on the release (no `--clobber`, existing assets untouched, skipped assets logged, no-op when all exist); with `overwrite_assets=true`, it uploads all assets with `--clobber`.
7. **`publish-crate` (`timeout-minutes: 60`)**: runs only after `gate` and `publish-release` succeed (including on `workflow_dispatch` recovery runs). Runs cold without `Swatinem/rust-cache`, checks `scripts/crates-index-check.sh --crate rustywx --version "$VERSION"`, and skips `cargo publish -p rustywx --locked` when that exact version is already on crates.io.

## What is in the tree

| Piece | Role | Writes? |
|---|---|---|
| `release-please.yml`, `release-please-config.json` | Draft-first, staged, and gated production release pipeline | yes (`publish-release`, `publish-crate`, `release-please`) |
| `release-rehearsal.yml`, `release-gate.sh`, `fetch-artifact.sh` | Native rehearsal build and production/rehearsal release gate | no |
| `release-inspect.yml` | Standalone dispatch-only, main-only, `contents: read` inspection (`guard`, `preflight`, `resolve`) | no |
| `release-preflight.sh` | Reads environments, reviewers, branch policy, and `APPIMAGE_GPG_FINGERPRINT`; fails closed | no (GET only) |
| `release-resolve.sh` | Binds one immutable draft candidate (release ID, lightweight tag, SHAs, versions) | no (GET only) |
| `crates-index-check.sh` | Exact-version sparse-index check; prints `skip` or `publish`, never publishes | no |
| `.github/release/manifest.production.txt` | The strict 10-asset production set validated by `release-gate.sh` | n/a |

When rerunning a rehearsal or release, rerun all jobs. The gate requires every build artifact to belong to the current attempt; rerunning only failed jobs leaves older artifacts and the gate rejects them.

`scripts/test-release-readonly.sh` (fixtures with stub `gh`/`curl` that fail on any non-GET request), `scripts/test-release-publish.sh` (fixtures for `publish-release` upload-selection logic), `scripts/test-release-contract.sh` (static contract checks against `RELEASE_CONTRACT_BASE`), and `scripts/test-release-contract-checkout.sh` run in `ci.yml`.

Note: `release-inspect.yml` `preflight` is expected to **fail** until the owner creates the environments and variable it reads. That is the safe outcome, not a bug. Whether `GITHUB_TOKEN` can read the environment endpoints is unconfirmed.

## Evidence recorded for #41

| Item | Result |
|---|---|
| Hosted rehearsal on `b9f5f50` (run 46230311586) | Passed (gate record `pass: true`), with native launch smoke failures recorded for macOS and Windows. |
| Exact-tag rehearsal `v0.11.0` (run 46230818912) | Passed gate; same macOS and Windows launch smoke failures. |
| Deliberately failed gate (fault injection) | Gate failed as intended and the assert job was green (run 46230783469): the gate fails closed. |
| macOS and Windows native launch smoke | **Failing** (recorded, not gated, not formally waived): GL context (pixel format) creation fails on the hosted runners. |
| AppImage signing key and approvals | **Pending** owner: committed public key `.github/release/appimage-signing.pub.asc`, `APPIMAGE_GPG_FINGERPRINT`, environments and reviewers. |

## Known gaps

1. **Linux distro packages bypass the gate.** `publish-release` fetches and uploads the six `.deb`, `.rpm`, and `.flatpak` packages (`release-linux-packages-*-attempt-N`) with `fetch-artifact.sh` digest authentication and a `test -s` size check, while `gate` only validates the 10 assets listed in `.github/release/manifest.production.txt`. A corrupt distro package can therefore be published with `gate.json` `pass: true`.
2. **Signing-key trust root is self-referential by default.** `.github/release/appimage-signing.pub.asc` is not yet committed in the repository, so `gate` falls back to deriving the trusted public key from `APPIMAGE_GPG_PRIVATE_KEY`, and both `scripts/release-package-linux.sh` and `gate` only compare `APPIMAGE_GPG_FINGERPRINT` when that repository variable is non-empty.
3. **macOS and Windows `launch-smoke` failures are recorded, not gated.** `build-macos-aarch64` and `build-windows-x86_64` record `launch-smoke` (`pass|fail`) and `release-gate.sh` lists failures in `launch_smoke_failures` without blocking `pass: true` and without a formal waiver or GL-capable runner.
4. **Production signing path is untested in CI fixtures.** `scripts/test-release-gate.sh` tests production gate verification on signed fixtures, but no automated test invokes `RELEASE_SIGN_MODE=production scripts/release-package-linux.sh` (key import, passphrase requirement, fingerprint check, and absence of `rehearsal-pubkey`).
5. **Recovery dispatches also run `publish-crate`.** `workflow_dispatch` has no separate `publish_crate` toggle, so repairing assets on a tag whose version is not yet on crates.io also runs `cargo publish -p rustywx --locked` once `publish-release` succeeds.
6. **Secrets exposure during build and crate publish.** The Linux jobs (`build-linux-*`) still run `cargo` on the tag source in the same job that holds the AppImage signing key (`APPIMAGE_GPG_PRIVATE_KEY`/`APPIMAGE_GPG_PASSPHRASE`) while `scripts/release-package-linux.sh` runs `linuxdeploy`, `appimagetool`, and the packaged AppImage's `xvfb` smoke test, and `publish-crate` runs `cargo publish` on tag source code with `CARGO_REGISTRY_TOKEN` in the environment. Splitting unprivileged builds from signing and publishing is a planned follow-up.
7. **Cache access is not denied.** Removing `Swatinem/rust-cache` removes that action's calls, but `push` and `workflow_dispatch` are trusted triggers, so code running in the release jobs (build scripts and proc macros from the tag source, third-party actions) can still reach the Actions cache service. Workflow-level `cache-mode: none` is not adopted: `actionlint` currently rejects the key and CodeQL 2.27.6 ignores it. CodeQL therefore still reports `actions/cache-poisoning/poisonable-step` on the macOS and Windows build steps, and on `release-rehearsal.yml` on `main`. The planned fix is to split unprivileged builds (no secrets, minimal permissions, artifacts only) from signing and publishing.
8. **`v0.12.0` is not buildable by this pipeline.** The existing signed `v0.12.0` tag peels to a pre-merge bump commit that is not an ancestor of `main`, so `resolve` fails closed for it. Releasing 0.12.0 requires a maintainer to delete or repoint that tag to a commit on `main` (an administrator bypass of the `Release tags` ruleset), or to let release-please cut the next version. `v0.11.0` is an ancestor of `main` and can be recovered.
