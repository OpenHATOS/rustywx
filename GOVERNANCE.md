# Governance

## Maintainers and ownership

- Maintainer: @kerryhatcher (see [`.github/CODEOWNERS`](.github/CODEOWNERS)).
- Security intake and release ownership: the maintainer. Workflow files,
  `release-please-config.json`, `scripts/`, `packaging/` and `deny.toml` are
  owned explicitly in CODEOWNERS.

## Branch and tag protection

The `Main` repository ruleset on the default branch:

- blocks deletion and force pushes;
- requires a pull request, with all review conversations resolved;
- requires these checks to pass: `cargo fmt`, `cargo clippy`, `cargo check`,
  `cargo deny`, `cargo audit`, `typos` and `cargo test (x86_64-unknown-linux-gnu)`.

The `Release tags` ruleset blocks deleting, moving or force-updating `v*` tags.
Tags are created by the release automation.

Required approving reviews are set to 0 while the project has a single
maintainer, because GitHub does not let an author approve their own pull
request. Raise it to 1 when a second maintainer joins.

## Release pull requests

Release Please opens its pull requests with the repository's default token.
GitHub holds workflow runs triggered by such pull requests until a user with
write access approves them, so the required checks do not start by themselves.
Approve the pending workflow runs on the release pull request (or push an empty
commit from a maintainer account) before merging it.

## Bypass policy

Repository administrators can bypass the `Main` ruleset on a pull request for an
emergency (for example a security fix whose CI is broken by an outside
outage). Record the reason in the pull request. Release Please opens its
release pull requests under the normal rules and they pass the same checks.
Admins can also bypass the `Release tags` ruleset to repair a release; record
the reason in the release notes.

## Workflow permissions

Workflows declare least-privilege `permissions:` blocks. Release jobs request
`contents: write` only where they publish. Workflow files are checked with
`zizmor` (`just zizmor`).
