# Security Policy

## Supported Versions

Security fixes are applied to the latest released version. Please upgrade to the
most recent [release](https://github.com/OpenHATOS/rustywx/releases) before
reporting.

| Version | Supported |
|---------|-----------|
| latest  | ✅        |
| older   | ❌        |

## Reporting a Vulnerability

**Please do not open a public issue for security vulnerabilities.**

Report privately through either channel:

- GitHub's [private vulnerability reporting](https://github.com/OpenHATOS/rustywx/security/advisories/new)
  (**Security → Report a vulnerability**), or
- Email **kerry@kerryhatcher.com** with details and, if possible, steps to
  reproduce.

## What to Expect

- **Acknowledgement** within 7 days.
- An assessment of the report and, if confirmed, a fix timeline.
- Credit in the release notes once a fix ships, unless you prefer to remain
  anonymous.

## Handling Process

- **Intake owner:** the maintainers listed in [`.github/CODEOWNERS`](.github/CODEOWNERS)
  triage every report, whether it arrives through GitHub private vulnerability
  reporting or by email. Email reports are mirrored into a draft GitHub
  security advisory so there is one record per report.
- **Escalation:** if a report is not acknowledged within the 7-day target, the
  reporter may ping the maintainers again on the advisory or by email. A
  confirmed vulnerability that is being exploited is handled as an emergency:
  a fix and release are prepared on a private branch and shipped ahead of
  other work.
- **Coordinated disclosure:** we ask for up to 90 days to ship a fix before
  public disclosure and will agree on a date with the reporter. The advisory
  is published, with a CVE where applicable, when the fixed release is
  available.
- **Corrective actions:** each advisory records the root cause, the fix, the
  regression test added, and any follow-up hardening (for example a new CI
  check or dependency policy change). Follow-ups are opened as issues and
  linked from the advisory.

## Scope

rustywx fetches data over the network from public NOAA/NWS/NHC endpoints and the
public `unidata-nexrad-level2` S3 bucket. It requires no credentials and stores
no secrets. Reports involving parsing untrusted network responses (malformed
Level II volumes, alert/tropical feeds) are in scope and especially welcome.
