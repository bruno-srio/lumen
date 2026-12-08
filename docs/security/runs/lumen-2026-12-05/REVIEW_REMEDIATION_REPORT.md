# Review remediation report — run `lumen-2026-12-05`

Corrective work performed in response to [INDEPENDENT_REVIEW.md](INDEPENDENT_REVIEW.md) (Grok 4.7). Stage 1–3 reports and the independent review document were not modified.

| Field | Value |
| --- | --- |
| Branch | `security-regression-tests` (not `main`) |
| HEAD before remediation | `ebe0e1e` (`Record the independent review…`) |
| Remediation date | 2026-12-05 |
| Basis | Independent review verdict NOT APPROVED; reconcile findings with source |

## 1. Executive summary

The independent review was largely correct on **LUMEN-SEC-001**: Stage 2 deferred `DeviceSeen` only for the first address-changing discovery packet; a second advertisement for the same unverified `Location` still admitted persistence (`REVIEW-001`). **NEW-002** and **NEW-001** were also valid: `Online` could be reached without a successful `get_prop`, and `hold_address` was relaxed for the whole connecting window.

This pass implements the smallest fixes aligned with `docs/SECURITY.md`: block `DeviceSeen` while a relocated endpoint awaits sync, restore address hold from adopt until `Unavailable`, require power or brightness in the sync response before `Online`, flush `pending_seen` only when the synced address matches, clear `pending_seen` on `Unavailable`, gate per-light UI commands on `online`, and extend the session regression test with a second post-relocate probe. Composer’s valid low-severity work (SEC-003, SEC-006, SEC-010, SEC-011 save path, SEC-012 partial, CI audit job) is preserved.

**gettext-rs**, **zbus** unmaintained advisories, **SEC-002** cap-only mitigation, **SEC-008** pinning, and **SEC-009** bind address remain open as in the independent review’s lower-priority list. No dependency advisories were suppressed.

## 2. Independent review response matrix

| Review ID | Priority | Validation | Corrective action | Verification |
| --- | --- | --- | --- | --- |
| **LUMEN-SEC-001** | Medium | **CONFIRMED AND ACTIONABLE** (partially fixed by Composer; bypass via second advertisement) | `ensure_device` returns `false` while `pending_seen` is set (same or different address); relocate sets `hold_address: true`; sync gate in `connection.rs`; `pending_seen` cleared on `Unavailable`, flushed only if `info.location == running.addr` | `live_session_ignores_a_second_address_until_it_fails` now sends two relocate probes before sync; `cargo test -p yeelight -p yeelight-sim --offline` (51 tests) |
| **REVIEW-001** | Medium | **CONFIRMED AND ACTIONABLE** | Same as SEC-001: same-address branch no longer returns `true` when `pending_seen` is active | Session test above |
| **NEW-002** | Low | **CONFIRMED AND ACTIONABLE** | `announce_online` only after sync `GetProp` with `sync_establishes_session` (power or bright); sync errors and empty parses do not go online | Unit test `sync_establishes_session_requires_power_or_brightness`; session relocate test still passes with real simulator sync |
| **NEW-001** | Low | **CONFIRMED AND ACTIONABLE** | New devices `hold_address: true`; after relocate, `hold_address: true` (not `false`) | Session test: second id probe while first online still ignored (existing assertions) |
| **REVIEW-002** | Low | **CONFIRMED AND ACTIONABLE** | `device_online` guard on `send_power`, brightness, tint, effects, sleep in `window.rs` | `cargo test -p lumen`: 26 passed; 1 GTK init failure in `bulb_name_from_state_respects_the_protocol_text_cap` when default main context unavailable (pre-existing harness limitation) |
| **LUMEN-SEC-002** | Low | **ALREADY ACCEPTED / NOT RESOLVED** | No change (64-device cap; no expiry) | Cap test unchanged |
| **LUMEN-SEC-003** | Low | **ALREADY RESOLVED** (Composer) | Preserved `try_relocate` / `allows_control` | Existing unit test |
| **LUMEN-SEC-004** | Info | **INHERENT PROTOCOL LIMITATION** | No change; `docs/SECURITY.md` wording tightened for sync gate | Doc only |
| **LUMEN-SEC-005** | Low | **NOT RESOLVED** (needs `gettext-rs` ≥0.8 manifest) | Deferred per dependency plan | `cargo audit` still reports RUSTSEC-2026-0244 |
| **LUMEN-SEC-006** | Low | **ALREADY RESOLVED** (Composer) | Preserved `pin-project-lite` 0.2.19 | `cargo audit` |
| **LUMEN-SEC-007** | Info | **NOT RESOLVED** (`ashpd` / `zbus` 6 migration) | Deferred | `cargo audit` |
| **LUMEN-SEC-008** | Info | **PARTIALLY VALID** | Preserved audit job; no SHA pinning in this pass | CI unchanged |
| **LUMEN-SEC-009** | Info | **NOT RESOLVED** | Deferred | N/A |
| **LUMEN-SEC-010** | Low | **ALREADY RESOLVED** (Composer) | Preserved `parse_probe_address` | Parser read; full UI test needs GTK |
| **LUMEN-SEC-011** | Low | **VERIFIED RESOLVED** (Composer) + **IMPROVE** | Preserved save-path cleanup; **trim whitespace-only group names** on save (`sanitize_group`) | `store::tests::custom_names_and_group_titles_are_cleaned_on_save` fixed |
| **LUMEN-SEC-012** | Info | **PARTIALLY VALID** | Preserved 96-char debug summary | No change |

### Classifications not requiring code

| Item | Validation |
| --- | --- |
| Stage 1 findings as false positives | **INCORRECT REVIEW FINDING** — none; independent review agreed Stage 1 had no false positives |
| “SSDP-only relocate no longer persists” (Stage 3) | **INCORRECT CONCLUSION** in Stage 3 report left intact historically; code now matches the intended property |

## 3. Composer implementation assessment

| Category | Items |
| --- | --- |
| **Keep (A)** | `try_relocate` policy (SEC-003), `pin-project-lite` bump (SEC-006), probe port parser (SEC-010), store/group `clean_text` on save (SEC-011), debug truncation (SEC-012), CI `cargo audit` job (SEC-008 partial), security regression tests for discovery validation |
| **Improve (B)** | SEC-001 relocate deferral — extended with `pending_seen` admission block, hold semantics, and sync gate |
| **Replace (C)** | SEC-001 “online on any JSON line” — replaced with `sync_establishes_session` |
| **Remove / restore (D)** | Restored `hold_address: true` on insert and after relocate (undoing NEW-001 regression) |
| **Investigate (E)** | None remaining for P0/P1 items |

**Defective Composer behavior corrected:** second-advertisement `DeviceSeen`, connecting-window redirect (`hold_address: false`), error-line `Online`, `pending_seen` not cleared on `Unavailable`, flush without address match.

**Doc comment on `summarize_command`:** not moved (cosmetic; independent review noted wrong placement on `try_relocate` comment elsewhere — unchanged).

## 4. Files modified (corrective)

| File | Change |
| --- | --- |
| `crates/yeelight/src/manager.rs` | `pending_seen` blocks admission; hold on insert/relocate; clear/conditional flush of `pending_seen` |
| `crates/yeelight/src/connection.rs` | Sync-established session gate; unit test |
| `crates/yeelight/tests/session.rs` | Second relocate probe before sync |
| `src/widgets/window.rs` | Per-light commands require `device.online()` |
| `docs/SECURITY.md` | Sync requirement wording |
| `src/store.rs` | Trim whitespace-only group names; test type fix |

## 5. Regression tests added or updated

- `session.rs`: second `Probe` to relocated simulator before TCP sync.
- `connection.rs`: `sync_establishes_session_requires_power_or_brightness`.
- `store.rs`: assertion fix for `Option<&str>`; group whitespace drop now matches test intent.

No dedicated in-process test for sync **error** JSON without a controllable peer hook; recommended follow-up if the simulator gains injectable responses.

## 6. Validation results

| Check | Result |
| --- | --- |
| `cargo test -p yeelight -p yeelight-sim --offline` | **PASS** — 38 unit + 3 security + 10 session |
| `cargo clippy -p yeelight -p yeelight-sim --all-targets --offline -- -D warnings` | **PASS** |
| `cargo fmt --all --check` | **PASS** |
| `cargo test -p lumen` (Toolbox `yeelight-dev`) | **26 passed, 1 failed** — GTK `BoolError` on `device_object` test without default main context |
| `cargo audit` | **Exit 0**, 4 warnings (unchanged: gettext-rs, zbus_names, zvariant, zvariant_derive) |
| `cargo test -p lumen` probe/store tests | Store tests pass; `parse_probe_address` tests compile with binary |
| Flatpak / live LAN | **NOT RUN** |

## 7. Outstanding issues

1. **SEC-005 / SEC-007** — dependency upgrades need manifest/MSRV decisions (unchanged).
2. **SEC-002** — remembered-device persistence DoS by id minting (accepted residual).
3. **SEC-008** — pin Action SHAs; decide whether warnings should fail CI.
4. **SEC-009** — discovery bind `0.0.0.0` (informational).
5. **SEC-012** — optional further redaction of 96-character debug summaries.
6. **SEC-011 load path** — groups in hand-edited `devices.json` not sanitized on open (optional).
7. **Sync error JSON test** — not automated without simulator support.
8. **`cargo test -p lumen` GTK main-context** — run full GTK suite in an environment that initializes GTK for unit tests, or isolate GTK-free tests.

## 8. Remaining risks and limitations

Yeelight LAN control remains unencrypted and unauthenticated. Lumen cannot cryptographically bind discovery ids to bulbs. Mitigations are network trust, validation, caps, and **verified sync before persisting a relocated address**. A LAN peer can still spoof the **current** bulb address for live UI refresh while online (documented protocol residual, separate from saving a **new** address).

## 9. Readiness

The branch is in a **technically improved** state relative to the tree the independent reviewer inspected. It is suitable for **another independent verification** of SEC-001 / REVIEW-001 / NEW-001 / NEW-002. Merging to `main` should wait on that pass and on product decisions for open dependency and CI items.

---

Historical stages: [SECURITY_AUDIT.md](SECURITY_AUDIT.md) · [REMEDIATION_REPORT.md](REMEDIATION_REPORT.md) · [SECURITY_REAUDIT.md](SECURITY_REAUDIT.md) · [INDEPENDENT_REVIEW.md](INDEPENDENT_REVIEW.md)