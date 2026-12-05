# Stage 2 remediation report

Run: `lumen-2026-12-05`

Source assessment: [SECURITY_AUDIT.md](SECURITY_AUDIT.md), copied from `.cursor/plans/lumen_comprehensive_security_assessment_2026-12-05.plan.md`. That plan file is not modified by this report.

Branch: `security-regression-tests` (uncommitted remediation delta on top of commits `c619c0c` / `a611999`).

## Executive summary

| Metric | Count |
| --- | --- |
| Findings reviewed | 12 (LUMEN-SEC-001 … LUMEN-SEC-012) |
| Confirmed / partially confirmed | 8 |
| Fixed or materially mitigated in this stage | 6 |
| Already resolved before this stage | 2 (SEC-003, SEC-011 store path) |
| Documented / deferred | 4 |
| False positives | 0 |

**Highlights:** **LUMEN-SEC-001** (medium) is mitigated in the backend: after an address relocate, `DeviceSeen` (and therefore GTK `remember_seen` persistence) is deferred until the control session reports `Online`. **LUMEN-SEC-003**, **SEC-010**, **SEC-011**, and **SEC-012** received code fixes and regression coverage. **SEC-008** adds a `cargo audit` CI job; **SEC-006** updates `pin-project-lite` in `Cargo.lock`.

**Validation:** `cargo test -p yeelight -p yeelight-sim` — **50 tests passed** (37 unit + 3 security regressions + 10 session integration). `cargo test -p lumen` was not run here (no GTK in the agent environment); CI `app` job covers it.

**Residual:** Protocol plaintext (SEC-004), dependency upgrades (SEC-005, SEC-007), discovery bind hardening (SEC-009), CAP exhaustion UX (SEC-002), optional user confirmation on IP change (SEC-001), and pinning GitHub Actions to SHAs (SEC-008) remain open or partial.

---

## LUMEN-SEC-001 — Post-outage device identity takeover via discovery

**Original severity / confidence:** Medium / High

**Validation:** **PARTIALLY CONFIRMED.** Live-session hold (LUMEN-03) blocks mid-session hijack; the audit correctly identified immediate `DeviceSeen` + persistence on relocate after `Unavailable`.

**Root cause:** `ensure_device` emitted `DeviceSeen` as soon as discovery returned a new `Location`, before the relocated TCP session completed.

**Changes:**

- `crates/yeelight/src/manager.rs` — On address change when `!hold_address`, set `pending_seen`, skip immediate `DeviceSeen`, emit deferred `DeviceSeen` after `ConnectionChanged(Online)`. New devices use `hold_address: false` until first `Online`.
- `docs/SECURITY.md` — Documents deferral until sync after relocate.
- `crates/yeelight/tests/session.rs` — `live_session_ignores_a_second_address_until_it_fails` extended: no immediate `DeviceSeen` on post-outage relocate probe; deferred `DeviceSeen` after `Online` with expected control address; simulator `sim_b` started only after `sim_a` is online to avoid duplicate-id probe races.

**Regression tests:** Session test above; existing live-session hold behaviour retained.

**Test results:** Pass (see executive summary).

**Remaining concerns:** No UI prompt when IP changes; attacker on LAN can still claim an id after outage once sync succeeds (protocol limitation). Full fix would need stronger identity proof than SSDP.

---

## LUMEN-SEC-002 — LAN peer can exhaust 64-device cap

**Original severity / confidence:** Low / High

**Validation:** **CONFIRMED** (accepted risk).

**Root cause:** `MAX_TRACKED_DEVICES` + persistent `remember_seen` without bulk forget or expiry.

**Changes:** None in this stage (cap and `discovery_stops_at_the_device_cap` test already present).

**Remaining concerns:** Operational mitigation only; consider bulk “remove unreachable” or per-source rate limits in a follow-up.

---

## LUMEN-SEC-003 — `Relocate` during backoff omits `allows_control`

**Original severity / confidence:** Low / Medium

**Validation:** **ALREADY RESOLVED** (branch `a611999`).

**Root cause:** `dispatch_waiting` applied `Relocate` without re-checking `allows_control`.

**Changes:** `crates/yeelight/src/connection.rs` — `try_relocate()` shared helper; `connection::tests::relocate_honors_control_policy_during_backoff`.

**Test results:** Pass.

---

## LUMEN-SEC-004 — Yeelight LAN protocol has no authentication

**Original severity / confidence:** Informational / High

**Validation:** **CONFIRMED** (inherited).

**Changes:** Documentation only ([SECURITY.md](../../../SECURITY.md)); no code change appropriate.

---

## LUMEN-SEC-005 — `gettext-rs` unsound (RUSTSEC-2026-0244)

**Original severity / confidence:** Low / Medium

**Validation:** **CONFIRMED** (dependency advisory).

**Changes:** None — bump to ≥ 0.8 needs MSRV / build verification on gettext stack.

**Remaining concerns:** Follow [dependency-audits REMEDIATION_PLAN](../../dependency-audits/2026-12-04-233924/REMEDIATION_PLAN.md).

---

## LUMEN-SEC-006 — Yanked `pin-project-lite`

**Original severity / confidence:** Low / High

**Validation:** **CONFIRMED.**

**Changes:** `Cargo.lock` — `pin-project-lite` 0.2.17 → 0.2.19 via `cargo update -p pin-project-lite`.

**Test results:** Full yeelight test suite pass after update.

---

## LUMEN-SEC-007 — Unmaintained zbus transitive crates

**Original severity / confidence:** Informational / High

**Validation:** **CONFIRMED.**

**Changes:** None — requires `ashpd` / portal stack upgrade with MSRV review.

---

## LUMEN-SEC-008 — CI supply chain hygiene

**Original severity / confidence:** Informational / High

**Validation:** **PARTIALLY CONFIRMED.**

**Root cause:** No advisory scan in CI; floating Action tags; privileged Flatpak builder.

**Changes:** `.github/workflows/ci.yml` — new `audit` job (`cargo install cargo-audit --locked` + `cargo audit`).

**Remaining concerns:** Pin Actions to commit SHAs; revisit Flatpak `options: --privileged` when builder supports safer caching.

---

## LUMEN-SEC-009 — Discovery socket binds `0.0.0.0`

**Original severity / confidence:** Informational / Medium

**Validation:** **CONFIRMED** (defence in depth).

**Changes:** None — bind to `lan_ipv4_interfaces()` only needs platform testing on multi-homed hosts.

---

## LUMEN-SEC-010 — Manual UDP probe to arbitrary LAN port

**Original severity / confidence:** Low / High

**Validation:** **CONFIRMED.**

**Root cause:** CLI probe accepted any LAN UDP port; control still gated but probe could harass arbitrary UDP services.

**Changes:** `src/commands.rs` — `parse_probe_address` requires LAN IP and **UDP 1982** (`DISCOVERY_PORT`); test renamed to `probe_address_requires_the_yeelight_discovery_port`.

**Test results:** Covered by `src/commands.rs` unit test; yeelight session probe tests pass.

---

## LUMEN-SEC-011 — Group/custom names lack `clean_text` on persist

**Original severity / confidence:** Low / Medium

**Validation:** **PARTIALLY CONFIRMED → FIXED in tree.**

**Root cause:** User-entered names persisted without `clean_text` / length caps on groups.

**Changes:**

- `src/store.rs` (commit `a611999`) — `sanitize_group`, custom name sanitization, regression tests.
- `src/widgets/group_dialog.rs` — 64-character cap on new group names (this stage).

**Test results:** Store tests in `a611999`; GTK dialog not unit-tested here.

---

## LUMEN-SEC-012 — Debug logs may include full command JSON

**Original severity / confidence:** Informational / High

**Validation:** **CONFIRMED.**

**Changes:** `crates/yeelight/src/connection.rs` — `summarize_command()` logs method name and truncated length instead of full JSON at debug level.

**Test results:** No new test (logging behaviour); connection tests pass.

---

## Outstanding issues (summary)

| ID | Status | Next action |
| --- | --- | --- |
| SEC-001 | Mitigated | Optional user confirmation on IP change |
| SEC-002 | Open | Bulk forget / expiry / rate limits |
| SEC-004 | Accepted | User/network guidance only |
| SEC-005 | Open | Upgrade `gettext-rs` ≥ 0.8 |
| SEC-007 | Open | `ashpd` / zbus stack upgrade |
| SEC-008 | Partial | Pin Action SHAs; Flatpak privileges |
| SEC-009 | Open | Interface-scoped discovery bind |

---

## Files touched in Stage 2 (working tree)

| File | SEC IDs |
| --- | --- |
| `crates/yeelight/src/manager.rs` | 001 |
| `crates/yeelight/tests/session.rs` | 001 |
| `crates/yeelight/src/connection.rs` | 003, 012 |
| `src/commands.rs` | 010 |
| `src/widgets/group_dialog.rs` | 011 |
| `docs/SECURITY.md` | 001 |
| `.github/workflows/ci.yml` | 008 |
| `Cargo.lock` | 006 |

Prior branch commit `a611999` also contains SEC-003 and SEC-011 store/tests and `crates/yeelight/tests/security_regressions.rs`.