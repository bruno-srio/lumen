# Security documentation

This directory is the history of Lumen's security reviews. It is separate from [the user-facing security note](../SECURITY.md), which describes what the installed application does on the network.

The records below are kept as they were written. A later review does not replace an earlier one. A dependency warning stays in the history after it disappears from a scan; closing it takes a recorded version change, not only a clean log.

## Application reviews

### Run `lumen-973a26da` (Lumen 0.4.1 LAN input limits)

| Stage | Date | What it is | Result | Report |
| --- | --- | --- | --- | --- |
| 1. Assessment | Recorded with the remediation | Read-only review of discovery, control connections, and the device list | 5 findings, none critical or high. LUMEN-01 through LUMEN-03 medium, LUMEN-04 low, LUMEN-05 informational | [SECURITY_AUDIT.md](runs/lumen-973a26da/SECURITY_AUDIT.md) |
| 2. Remediation | Same run | Fixes for those five findings | All five confirmed and changed in tree `53c17c0` | [REMEDIATION_REPORT.md](runs/lumen-973a26da/REMEDIATION_REPORT.md) |
| 3. Independent verification | 2026-12-03 | Re-check of the fixes and the tests, without taking the remediation report as evidence | All five resolved. One new low finding, NEW-001, for control-channel display names | [SECURITY_REAUDIT.md](runs/lumen-973a26da/SECURITY_REAUDIT.md) |

NEW-001 was fixed after that verification. Control-channel names now use the same 64-character cleanup as discovery. See [NEW-001_REMEDIATION.md](runs/lumen-973a26da/NEW-001_REMEDIATION.md). The verification also left these as accepted residuals: a full list of 64 remembered lights, an address change after a session drops, the discovery socket on every interface, floating GitHub Action tags, the privileged Flatpak job, and `--socket=fallback-x11`.

### Run `lumen-2026-12-05` (Lumen 0.4.2 comprehensive assessment)

Full-repository Stage 1 assessment on tree `2c6d40b` (`main`). Twelve new findings (**LUMEN-SEC-001** through **LUMEN-SEC-012**): one medium, five low, six informational; none critical or high. Prior run **lumen-973a26da** mitigations remain in place.

| Stage | Date | What it is | Result | Report |
| --- | --- | --- | --- | --- |
| 1. Assessment | 2026-12-05 | Read-only review of LAN control, persistence, UI, dependencies, and CI | 12 findings; highest priority LUMEN-SEC-001 (post-outage id takeover) | [SECURITY_AUDIT.md](runs/lumen-2026-12-05/SECURITY_AUDIT.md) |
| 2. Remediation | Pending | Fixes for LUMEN-SEC-* per the assessment roadmap | Not started | [REMEDIATION_REPORT.md](runs/lumen-2026-12-05/REMEDIATION_REPORT.md) (placeholder) |
| 3. Independent verification | — | Re-check after Stage 2 | — | To be added after remediation |

**Cursor workflow:** Stage 1 plan artifact (local, gitignored): `.cursor/plans/lumen_comprehensive_security_assessment_2026-12-05.plan.md`. The committed source of truth for Stage 2 is [runs/lumen-2026-12-05/SECURITY_AUDIT.md](runs/lumen-2026-12-05/SECURITY_AUDIT.md). Run `/security-remediate` against run id `lumen-2026-12-05` to implement fixes and fill in [REMEDIATION_REPORT.md](runs/lumen-2026-12-05/REMEDIATION_REPORT.md).

Work on branch `security-regression-tests` already addresses parts of **LUMEN-SEC-003** and **LUMEN-SEC-011** with regression tests; Stage 2 should mark those findings confirmed/fixed and record any remaining gaps (for example group dialog length limits).

## Dependency audits

`cargo audit` records live under [dependency-audits/](dependency-audits/). Each directory is one execution. A later scan gets its own directory and does not rewrite an older one.

| Date | Warnings | Categories | Remediation status | Report |
| --- | --- | --- | --- | --- |
| 2026-12-04 23:39 UTC | 5 | 3 unmaintained (`zbus_names`, `zvariant`, `zvariant_derive`), 1 unsound (`gettext-rs`), 1 yanked (`pin-project-lite`). No vulnerability errors. Exit code 0. | All five still open. Same locked versions as 2026-12-03. Planning only; nothing remediated. Highest planned priority is P2. | [CARGO_AUDIT.md](dependency-audits/2026-12-04-233924/CARGO_AUDIT.md), [REMEDIATION_PLAN.md](dependency-audits/2026-12-04-233924/REMEDIATION_PLAN.md) |
| 2026-12-03 | 5 | 3 unmaintained (`zbus_names`, `zvariant`, `zvariant_derive`), 1 unsound (`gettext-rs`), 1 yanked (`pin-project-lite`). No vulnerability errors. Exit code 0. | All five still open at the time of that record. `gettext-rs` 0.8.0 and `pin-project-lite` 0.2.19 exist and are not in the lockfile. The three zbus crates have no patched release. Recommendations are in that report; it has no separate remediation plan. | [CARGO_AUDIT.md](dependency-audits/2026-12-03/CARGO_AUDIT.md) |

The original scanner text for the 2026-12-04 run is [cargo-audit-output.txt](dependency-audits/2026-12-04-233924/cargo-audit-output.txt). The original scanner text for the 2026-12-03 run is [cargo-audit-output.txt](dependency-audits/2026-12-03/cargo-audit-output.txt).
