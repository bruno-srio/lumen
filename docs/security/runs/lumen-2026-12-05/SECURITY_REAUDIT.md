# Stage 3 independent verification

Run: `lumen-2026-12-05`

Date: 5 December 2026

Reviewed tree: `a5123a3` (`Defer address persistence until relocate sync succeeds.` on branch `security-regression-tests`). The working tree was clean. Stage 1 and Stage 2 reports in this directory were not modified.

This is an independent check of the current code and tests. The Stage 2 remediation report was treated as a claim to test, not as evidence.

## A. Executive summary

Remediation on `security-regression-tests` materially reduces the highest-priority issue from this audit (**LUMEN-SEC-001**): after a failed session, a discovery packet that changes a device’s control address no longer triggers `DeviceSeen` (and therefore GTK `remember_seen` / `devices.json` persistence) until the relocated TCP session reaches **`ConnectionState::Online`**, which requires at least one completed Yeelight RPC round-trip (`get_prop` sync) in normal operation.

No **critical** or **high** exploitable issues were found in application logic beyond the inherited plaintext Yeelight protocol. Several Stage 1 items are **resolved** with high confidence (**SEC-003**, **SEC-006**, **SEC-010**, **SEC-011**, **SEC-012** partial). **SEC-001** is **partially resolved**: persistence deferral works as implemented and is regression-tested, but `Online` can still be reached on some non-success sync outcomes, and a LAN imposter that speaks minimal valid JSON can still win after outage once sync completes. Accepted or **open** items (**SEC-002**, **SEC-004**, **SEC-005**, **SEC-007**, **SEC-008** partial, **SEC-009**) match Stage 1 expectations.

| Outcome | Count |
| --- | --- |
| Original findings reviewed | 12 |
| Resolved | 5 |
| Partially resolved | 2 |
| Not resolved / accepted open | 5 |
| Regressions introduced | 0 (one behavioral hardening trade-off noted as NEW-001) |
| Newly identified findings | 2 |

**Overall posture:** Appropriate for a trusted-home-LAN desktop utility after this branch merges; residual risk remains protocol identity weakness and dependency advisories.

## B. Original findings verification matrix

| Finding ID | Original severity | Verification status | Confidence | Notes |
| --- | --- | --- | --- | --- |
| LUMEN-SEC-001 | Medium | PARTIALLY RESOLVED | High | Relocate defers `DeviceSeen` until `Online`; not user confirmation; sync success not strictly required for `Online` |
| LUMEN-SEC-002 | Low | NOT RESOLVED (accepted) | High | 64-cap unchanged; no bulk forget / rate limit |
| LUMEN-SEC-003 | Low | RESOLVED | High | `try_relocate` in `dispatch_waiting`; unit test |
| LUMEN-SEC-004 | Informational | NOT RESOLVED (inherited) | High | By design; documented |
| LUMEN-SEC-005 | Low | NOT RESOLVED | High | `gettext-rs` 0.7.7; `cargo audit` still reports RUSTSEC-2026-0244 |
| LUMEN-SEC-006 | Low | RESOLVED | High | `pin-project-lite` 0.2.19 in lockfile; absent from current audit warnings |
| LUMEN-SEC-007 | Informational | NOT RESOLVED | High | zbus_names / zvariant* unmaintained in audit output |
| LUMEN-SEC-008 | Informational | PARTIALLY RESOLVED | High | CI `audit` job added; Actions still floating tags |
| LUMEN-SEC-009 | Informational | NOT RESOLVED | Medium | Advert bind on `0.0.0.0` unchanged |
| LUMEN-SEC-010 | Low | RESOLVED | High | `parse_probe_address` requires UDP 1982 on LAN |
| LUMEN-SEC-011 | Low | RESOLVED | High | `sanitize_group` / custom names; dialog 64-char cap |
| LUMEN-SEC-012 | Informational | PARTIALLY RESOLVED | Medium | Truncated debug payload; still up to 96 chars of JSON |

## C. Detailed verification results

### LUMEN-SEC-001 — Post-outage device identity takeover via discovery

**Original vulnerability:** After `Unavailable`, the next discovery packet for the same `id` with a new `Location` emitted `DeviceSeen` immediately, persisting the address and updating the UI before TCP sync proved the endpoint.

**Implemented remediation:**

- `ensure_device` (`crates/yeelight/src/manager.rs`, relocate branch): on address change when `!hold_address`, sets `pending_seen`, returns `false` (no immediate `DeviceSeen`).
- `device_rx` handler: on `ConnectionState::Online`, takes `pending_seen` and sends `BackendEvent::DeviceSeen` **after** `ConnectionChanged(Online)` (`manager.rs` ~291–316).
- `docs/SECURITY.md` documents deferral until control sync.

**Independent verification:**

1. Read the manager packet path: `if !admitted { continue; }` prevents `DeviceSeen` on relocate (`manager.rs` ~280–283, ~388–392).
2. Traced UI persistence: `handle_event` calls `store.remember_seen(&info)` only on `DeviceSeen` (`src/widgets/window.rs` ~624–639).
3. Traced `Online`: `announce_online` runs after the initial `get_prop` **result** is parsed (`connection.rs` ~313–325 sync send, ~569–579 success path). **However**, `announce_online` is also invoked on quota and on `GetProp` **error** results (`connection.rs` ~592–601), so a fake TCP endpoint that returns well-formed error JSON can still reach `Online` without a successful property read.
4. Regression test `live_session_ignores_a_second_address_until_it_fails` (`session.rs` ~820–958): asserts no `DeviceSeen` immediately after post-outage probe to spoof sim; asserts deferred `DeviceSeen` after `Online` with spoof control port and name.

**Supporting evidence:** Session test passed in verifier run; aligns with Stage 2 intent for the primary attack path (SSDP-only relocate no longer persists).

**Verification result:** **PARTIALLY RESOLVED.**

**Remaining concerns:** No user prompt on IP change. Attacker on LAN can still claim an `id` after outage if their host completes a TCP + JSON exchange. Stage 1 asked for persistence only after successful `get_prop` OK; code treats several non-OK outcomes as `Online`. **NEW-002** documents the error-path `Online` behaviour.

### LUMEN-SEC-002 — LAN peer can exhaust 64-device cap

**Original vulnerability:** Up to 64 distinct ids can be remembered in `devices.json` with manual forget only.

**Implemented remediation:** None beyond existing `MAX_TRACKED_DEVICES` and `discovery_stops_at_the_device_cap` test.

**Independent verification:** `ensure_device` still caps at 64 (`manager.rs` ~397–399). Store sanitization still trims on load (`store.rs`).

**Verification result:** **NOT RESOLVED** (risk accepted; matches product design).

### LUMEN-SEC-003 — `Relocate` during backoff omits `allows_control`

**Original vulnerability:** `dispatch_waiting` could apply `Relocate` without policy check.

**Implemented remediation:** `try_relocate` (`connection.rs` ~258–262); used from `dispatch_waiting` (~276).

**Supporting evidence:** `connection::tests::relocate_honors_control_policy_during_backoff` passed.

**Verification result:** **RESOLVED.**

### LUMEN-SEC-004 — Yeelight LAN protocol has no authentication

**Verification result:** **NOT RESOLVED** (inherited); `docs/SECURITY.md` accurate.

### LUMEN-SEC-005 — `gettext-rs` unsound

**Independent verification:** `Cargo.toml` pins `gettext-rs = "0.7"`. `cargo audit` reports RUSTSEC-2026-0244 (unsound), solution >= 0.8.0.

**Verification result:** **NOT RESOLVED.**

### LUMEN-SEC-006 — Yanked `pin-project-lite`

**Independent verification:** `Cargo.lock` lists `pin-project-lite` **0.2.19**. Current `cargo audit` output does not list pin-project-lite/yanked warning.

**Verification result:** **RESOLVED.**

### LUMEN-SEC-007 — Unmaintained zbus transitive crates

**Independent verification:** `cargo audit` reports unmaintained `zbus_names`, `zvariant`, `zvariant_derive` (RUSTSEC-2026-0370–0372), no fixed upgrade in lockfile.

**Verification result:** **NOT RESOLVED** (informational maintenance debt).

### LUMEN-SEC-008 — CI supply chain hygiene

**Implemented remediation:** `.github/workflows/ci.yml` adds `audit` job running `cargo install cargo-audit --locked` and `cargo audit`.

**Independent verification:** Workflow file inspected; main `test` job unchanged; Actions remain `@v5`/`@v6` floating tags; Flatpak job still `--privileged`.

**Verification result:** **PARTIALLY RESOLVED.**

### LUMEN-SEC-009 — Discovery socket binds `0.0.0.0`

**Independent verification:** `bind_advert_socket` unchanged (`discovery.rs`).

**Verification result:** **NOT RESOLVED.**

### LUMEN-SEC-010 — Manual UDP probe to arbitrary LAN port

**Implemented remediation:** `parse_probe_address` (`src/commands.rs` ~33–39) requires `addr.port() == DISCOVERY_PORT` for IPv4 LAN. Unit test `probe_address_requires_the_yeelight_discovery_port` covers rejection of `:9999`.

**Independent verification:** `window.rs` probe UI uses the same parser (`grep` / read).

**Verification result:** **RESOLVED.**

### LUMEN-SEC-011 — Group/custom names lack `clean_text` on persist

**Implemented remediation:** `save_group` → `sanitize_group` with `clean_text` (`store.rs` ~232–276); `stored_custom_name` on custom names; `group_dialog.rs` caps entry to 64 chars on save. Store regression tests in `store.rs` mod tests (e.g. `reopening_sanitizes_poisoned_custom_names`).

**Verification result:** **RESOLVED** for persist path; dialog cap is UI-layer (store still sanitizes on save).

### LUMEN-SEC-012 — Debug logs may include full command JSON

**Implemented remediation:** `summarize_command` truncates to 96 characters (`connection.rs` ~249–256); debug log uses byte length + summary (~629–632).

**Independent verification:** `src/main.rs` has no debug command logging. Truncated JSON may still contain `set_name` user strings within 96 characters.

**Verification result:** **PARTIALLY RESOLVED.**

## D. Newly identified vulnerabilities

### NEW-001 — Address hold relaxed until first `Online`

**Severity:** Low  
**Confidence:** Medium  
**Affected components:** `crates/yeelight/src/manager.rs` (`hold_address: false` on new `Running` until `Online`).

**Description:** Prior LUMEN-03 held the address from device insertion (`hold_address: true` on insert). The remediated tree sets `hold_address: false` until the first `Online` event. While a device is **connecting** (after first `DeviceSeen` but before `Online`), a second discovery packet with the same `id` and a different `Location` can trigger **relocate** rather than being ignored.

**Attack scenario:** On a noisy LAN, two advertisements for the same new `id` arrive during the first connection attempt; the second may redirect the control task before the user sees a stable “online” state. Persistence for the **first** `DeviceSeen` still occurs immediately for brand-new devices (only relocate defers persistence).

**Impact:** UX / integrity during initial pairing window; narrower than post-outage takeover but a behaviour change from pre-remediation hold-on-insert.

**Recommended remediation:** Consider `hold_address: true` from insert until first successful `Online`, while keeping `pending_seen` deferral on relocate after `Unavailable`.

**Suggested tests:** Session test: probe two loopback sims with same `id` before first `Online`; assert control stays on first address until unavailable.

### NEW-002 — `Online` after failed `get_prop` sync

**Severity:** Low  
**Confidence:** High  
**Affected components:** `crates/yeelight/src/connection.rs` (`handle_line`, `announce_online`).

**Description:** `announce_online` is called when `GetProp` returns **success**, but also when the bulb returns a **quota** error or a generic **rejected** error (`connection.rs` ~582–601). Deferred `DeviceSeen` after relocate therefore keys off “completed one RPC”, not “successful property read”.

**Attack scenario:** After outage, attacker’s imposter accepts TCP, responds to sync `get_prop` with a valid JSON error line; Lumen marks `Online` and persists spoofed discovery metadata from `pending_seen`.

**Impact:** Weakens the intended “verified endpoint” bar for SEC-001; realistic only if imposter implements enough of the Yeelight JSON protocol.

**Recommended remediation:** Only call `announce_online` (and flush `pending_seen`) when sync `GetProp` succeeds, or add an explicit “synced” gate before persistence.

**Suggested tests:** Simulator or mock that returns error to `get_prop`; assert no deferred `DeviceSeen` / no `remember_seen`.

## E. Test and validation results

| Check | Result | Evidence / notes |
| --- | --- | --- |
| Unit tests (`yeelight`) | PASS | 37 tests |
| Security regressions | PASS | 3 tests (`security_regressions.rs`) |
| Session integration | PASS | 10 tests; includes SEC-001 relocate deferral |
| `yeelight-sim` | PASS | 0 unit tests; used by session harness |
| Clippy (`yeelight`, `yeelight-sim`, `-D warnings`) | PASS | Verifier run |
| `cargo fmt --check` | PASS | Verifier run |
| App tests (`lumen`) | NOT RUN | No GTK/pkg-config in verifier environment; CI `app` job uses `xvfb-run cargo test -p lumen` |
| `cargo audit` | PASS (exit 0) | 4 warnings: gettext-rs unsound, 3× unmaintained zbus stack; **no** pin-project-lite yanked |
| Flatpak build | NOT RUN | Out of scope for local verifier |

## F. Remaining security risks

- **SEC-001 residual:** LAN identity spoof after session loss once TCP + JSON sync succeeds (or on error-path `Online` per NEW-002).
- **SEC-002:** Cap flooding and manual recovery burden unchanged.
- **SEC-004 / protocol:** Any LAN peer can control bulbs with LAN mode enabled.
- **SEC-005 / SEC-007:** Dependency advisories remain in lockfile.
- **SEC-008:** CI advisory scan added; supply-chain pinning incomplete.
- **SEC-009:** Discovery listens on all interfaces.
- **Initial connect window (NEW-001):** Relocate possible before first `Online`.

## G. Final remediation recommendations

1. **SEC-001 / NEW-002 (medium/low):** Gate `pending_seen` / `Online` on successful `get_prop` sync (or document acceptance of error-path `Online`).
2. **NEW-001 (low):** Restore hold-on-insert or ignore conflicting addresses until first `Online`.
3. **SEC-005 (low):** Upgrade `gettext-rs` to ≥ 0.8 with build/MSRV validation.
4. **SEC-007 (informational):** Plan `ashpd` / zbus upgrades per dependency remediation plan.
5. **SEC-008 (informational):** Pin GitHub Actions to SHAs.
6. **SEC-002 / SEC-009 (low/informational):** Product follow-ups (bulk forget, interface-scoped discovery).

## H. Audit coverage and limitations

| Area | Coverage |
| --- | --- |
| `yeelight` manager / connection / discovery | Fully reviewed (code + tests) |
| `lumen` GTK UI / store / commands | Reviewed via grep and store/command tests; **not** executed in GTK environment |
| CI / Flatpak | Workflow read; jobs not executed |
| Dependency advisories | `cargo audit` run on reviewed lockfile |
| Production deployment | Not verified |

**Limitations:** Verification did not run `cargo test -p lumen` locally. Independent runtime confirmation of Flatpak sandbox behaviour was not repeated. Attack scenarios were reasoned from code paths and simulator tests, not live LAN exploitation.

---

Stage 1: [SECURITY_AUDIT.md](SECURITY_AUDIT.md)  
Stage 2: [REMEDIATION_REPORT.md](REMEDIATION_REPORT.md)