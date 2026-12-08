# Independent review of security run `lumen-2026-12-05`

Reviewer role: independent application-security and Rust review of the completed three-stage cycle. This review did not implement fixes and did not modify the Stage 1–3 reports.

| Field | Value |
| --- | --- |
| Run reviewed | `lumen-2026-12-05` (Lumen 0.4.2) |
| Earlier run, used only as background | `lumen-2026-12-03` (LAN input limits). Its findings are not re-adjudicated here. |
| Stage 1 claimed tree | `2c6d40b` (`Release Lumen 0.4.2.`) |
| Remediation commit | `a5123a3` (`Defer address persistence until relocate sync succeeds.`) |
| Stage 3 claimed tree | `a5123a3` |
| Tree inspected | `2c2c2db` (`Record Stage 3 security verification for lumen-2026-12-05.`), branch `security-regression-tests` |
| Code delta after Stage 3's tree | Documentation only (`SECURITY_REAUDIT.md` and one line in `docs/security/README.md`) |
| Review date | 2026-12-05 |
| Working tree during this review | Clean |

## A. Executive summary

**Verdict: NOT APPROVED.**

The cycle correctly describes Lumen's shape: a single-user GTK controller for an unauthenticated, unencrypted LAN protocol, with useful bounds already present from run `lumen-2026-12-03` (message size, device cap, private-address and port policy, live-session address hold, sanitized bulb text). Stage 1's twelve findings are real or correctly classified. The low-severity code fixes for probe-port restriction, name cleanup, relocate policy, debug truncation, the yanked `pin-project-lite` crate, and a CI `cargo audit` job match the diffs and, where tests exist, the tests that were re-run here.

The medium finding does not. **LUMEN-SEC-001** asked Lumen to stop treating a post-outage discovery packet as proof of a device's new address. Stage 2 defers `DeviceSeen` on the packet that *changes* the address. The next advertisement for that same address is admitted immediately, and the UI persists it, before any TCP sync. Yeelight devices advertise repeatedly, and an on-LAN imposter can send two datagrams back to back. The manager handles both before a TCP handshake can finish. Stage 3's statement that an SSDP-only relocate no longer persists is not supported by the code. The regression test checks one probe and the first event after it.

Stage 3 did find two real gaps the remediation report omitted: address hold is off until the first `Online` (**NEW-001**), and `Online` is announced when `get_prop` returns an error (**NEW-002**). Those findings are confirmed. They are not a complete account of the hole in the deferral.

The resulting tree is somewhat safer on several low-severity items. It is not in the security state the verification report describes. The medium identity control is still bypassable, and calling this cycle complete would ratify that overclaim.

This verdict does not say Lumen can take over the host, and it does not treat the absence of TLS on Yeelight bulbs as a bug Lumen can remove. Anyone already on the LAN can still speak the protocol to a bulb directly. The failed control is the one Lumen claimed to add around that protocol: do not save or refresh a relocated device from discovery until the new endpoint has completed a sync.

## B. Review scope and evidence

### Inspected directly

Stage 1 artifact (gitignored): `.cursor/plans/lumen_comprehensive_security_assessment_2026-12-05.plan.md`. It lists the same twelve `LUMEN-SEC-*` findings as the committed audit.

Committed reports, read in full:

- `docs/security/runs/lumen-2026-12-05/SECURITY_AUDIT.md`
- `docs/security/runs/lumen-2026-12-05/REMEDIATION_REPORT.md`
- `docs/security/runs/lumen-2026-12-05/SECURITY_REAUDIT.md`
- `docs/security/README.md`
- `docs/SECURITY.md`
- `docs/TESTING.md`
- `docs/security/dependency-audits/2026-12-04-233924/CARGO_AUDIT.md`
- `docs/security/dependency-audits/2026-12-04-233924/cargo-audit-output.txt`
- `docs/security/dependency-audits/2026-12-04-233924/REMEDIATION_PLAN.md`

Background only, not mixed into the finding matrix: `docs/security/runs/lumen-2026-12-03/` and the 2026-12-03 dependency audit.

Git history from `2c6d40b` through `2c2c2db`, including the full diff of the remediation commits `a611999` and `a5123a3`. `2c2c2db` adds the Stage 3 report only. The implementation reviewed is the implementation Stage 3 reviewed.

Source read for the network, persistence, and UI paths:

- `crates/yeelight/src/manager.rs`
- `crates/yeelight/src/connection.rs`
- `crates/yeelight/src/discovery.rs`
- `crates/yeelight/src/discovery_msg.rs`
- `crates/yeelight/src/limits.rs`
- `crates/yeelight/src/lan.rs`
- `crates/yeelight/src/protocol.rs` (framing, JSON parse, command encoding)
- `crates/yeelight/src/props.rs` (control-channel name cap)
- `crates/yeelight/tests/security_regressions.rs`
- `crates/yeelight/tests/session.rs` (`live_session_ignores_a_second_address_until_it_fails` and the cap test)
- `src/store.rs`
- `src/commands.rs`
- `src/main.rs`
- `src/portals.rs`
- `src/widgets/window.rs` (event handling, probe, power send, group save)
- `src/widgets/device_card.rs` (controls while unavailable)
- `src/widgets/group_dialog.rs`
- `src/model/device_object.rs` (state apply)
- `src/group_icons.rs`
- `Cargo.toml`, relevant `Cargo.lock` entries
- `.github/workflows/ci.yml`
- `build-aux/io.github.bruno_srio.Lumen.json` and the Devel manifest (`finish-args`)

Commands executed in this review, and no others:

| Command | Exit | What it showed |
| --- | --- | --- |
| `cargo test -p yeelight -p yeelight-sim --offline` | 0 | 37 crate tests, 3 security regressions, 10 session tests, 0 simulator unit tests |
| `cargo clippy -p yeelight -p yeelight-sim --all-targets --offline -- -D warnings` | 0 | Re-checked both crates after `cargo clean -p yeelight -p yeelight-sim` |
| `cargo fmt --all --check` | 0 | Workspace formatting matches |
| `cargo audit` (cargo-audit 0.23.0) | 0 | 4 warnings, 0 vulnerability errors. Advisory DB `7720381ba` (2026-12-05 00:15 +0100), 1617 advisories, 174 lockfile crates |
| `cargo tree -i` for `gettext-rs`, `pin-project-lite`, `zbus_names`, `zvariant`, `zvariant_derive` | 0 | Chains recorded in section H |
| `pkg-config --exists gtk4` and `libadwaita-1` | non-zero | GTK is not installed in this environment |
| `toolbox list` | no containers | `cargo test -p lumen` was not started |

`cargo audit` was re-run outside the sandbox after an in-sandbox attempt failed to lock `~/.cargo/advisory-db.lock`. The database HEAD is the same commit recorded in the 2026-12-04 audit. This scan did not pull a newer advisory set.

There is no `deny.toml` and no `.cargo/audit.toml`.

### Not treated as evidence

Stage 2's "50 tests passed" and Stage 3's clippy, fmt, and audit narrative were checked by re-running the yeelight suite, clippy, fmt, and `cargo audit`. They match those yeelight and audit results. Stage 3's `cargo test -p lumen` result was **not** reproduced. GTK 4 and libadwaita are absent here, and no toolbox container was available. Flatpak was not built. No packet was sent to a network, bulb, or simulator outside the in-process session tests.

### Timeline the reports understate

| Commit | Time (2026-12-05 UTC) | Role |
| --- | --- | --- |
| `2c6d40b` | before this branch | Tree Stage 1 says it reviewed |
| `a611999` | 10:59 | `try_relocate`, store/name hardening, security regression file. Before the Stage 1 document was committed |
| `c619c0c` | 11:10 | Commits `SECURITY_AUDIT.md` |
| `a5123a3` | 11:24 | Stage 2 code and `REMEDIATION_REPORT.md` |
| `2c2c2db` | 11:29 | Stage 3 report |

All four commits are by the same author. Stage 3 was recorded five minutes after the remediation commit. The report does inspect code and it did catch NEW-001 and NEW-002. It is not a separate review, and its central persistence claim does not survive the second-advertisement path below.

`a611999` landing before `SECURITY_AUDIT.md` does not make SEC-003 or the store half of SEC-011 false. The diff from `2c6d40b` shows `dispatch_waiting` assigning `*addr = new_addr` with no `allows_control` check, and custom/group names persisted without `clean_text`. Those were the behaviors Stage 1 described. Stage 2's "already resolved on `a611999`" is accurate relative to the later remediation commit.

## C. Stage 1 assessment

Stage 1 is a credible read-only review of this application. It does not mistake the Yeelight protocol's missing TLS and authentication for an application bug. SEC-004 is informational and points at `docs/SECURITY.md`. It distinguishes prior `lumen-2026-12-03` fixes from new findings, and those prior controls are still present in the tree: `read_limited_line` with `MAX_MESSAGE_BYTES` (8 KiB), `MAX_TRACKED_DEVICES` (64), `allows_control`, source/location binding in `validate_discovery`, live `hold_address` once `Online`, and `clean_text` on control-channel names.

Coverage of the real boundaries is appropriate: UDP discovery, outbound TCP, `devices.json`, Flatpak finish-args, portals, logging, and the dependency audit that already existed. Accounts, CORS, uploads, and a database are correctly out of scope. The plan file and the committed audit agree on the twelve findings and on `2c6d40b` as the reviewed tree.

Findings that were technically right:

- **SEC-001** matches `2c6d40b`. After `Unavailable`, `hold_address` was cleared and the next different `Location` updated the in-memory address, emitted `DeviceSeen`, and therefore `remember_seen`, before TCP sync. Confidence in the original finding is high. Severity medium is fair: the impact is which host receives the user's lighting commands and what is stored as that light, on a network the protocol already treats as trusted. It is not host compromise.
- **SEC-002** matches the cap plus persistent `remember_seen` with no expiry. Low is fair.
- **SEC-003** matches the pre-`a611999` `dispatch_waiting` path. The audit's own confidence (medium) and "no current remote exploit" are right: the only sender was `ensure_device`, which already called `allows_control`. This was defense in depth, correctly not inflated.
- **SEC-005, SEC-006, SEC-007** match the 2026-12-04 `cargo audit` record and the lockfile at `2c6d40b`. Stage 1 did not re-run `cargo audit` (advisory DB lock). That limitation is disclosed. The classification of unsound versus unmaintained versus yanked is consistent with the advisory text, not a claim that each warning is a remotely exploitable CVE.
- **SEC-008** matches `.github/workflows/ci.yml` at `2c6d40b`: floating action tags, no audit job, Flatpak `--privileged`.
- **SEC-009** matches `bind_advert_socket` on `0.0.0.0`. Informational is right because `validate_discovery` still drops non-LAN sources.
- **SEC-010** matches `parse_probe_address` before the port check. The user-controlled probe could send a Yeelight search to any UDP port on a LAN address. Low is fair: the destination is still LAN-only, and a reply still has to pass `validate_discovery` before a control connection.
- **SEC-011** matches the pre-change store. Bulb fields were cleaned; user group names and the custom-name write path were not.
- **SEC-012** matches `debug!("send {bytes}")` logging the full command JSON.

Weaknesses of Stage 1, short of wrong findings:

- No runtime check against the simulator for the relocate path. The finding was still visible in the source.
- Dependency conclusions were carried forward from the 2026-12-04 record. The lockfile between that record (`711d458`) and `2c6d40b` did not change those five crate versions. Carrying them forward was reasonable.
- The attack write-up for SEC-001 stops at the first discovery packet. That was the bug at the time. It did not need to anticipate the later, incomplete fix.
- Individual light controls are not tied to `online`, while group fan-out is. That makes a queued command follow a relocate. It is part of how SEC-001 becomes user-visible, and Stage 1 did not spell it out. See REVIEW-002.

No Stage 1 finding is a false positive. No critical or high application vulnerability was missed in the areas this review covered. The inherited protocol exposure is documented rather than missed.

## D. Stage 2 assessment

Stage 2's disposition table is more honest than Stage 3 about SEC-001 ("mitigated" with an explicit residual), and it correctly leaves SEC-002, SEC-004, SEC-005, SEC-007, and SEC-009 open. The code changes are small and localized. Several of them do what they say.

What holds:

- **SEC-003.** `try_relocate` refuses an address `allows_control` rejects, and `dispatch_waiting` uses it. The in-session path in `run_device` already rechecked `allows_control`. The unit test covers the helper.
- **SEC-006.** `Cargo.lock` moves `pin-project-lite` from 0.2.17 to 0.2.19 and changes only that version and checksum. `Cargo.toml` is untouched. Current `cargo audit` no longer reports the yanked crate.
- **SEC-010.** `parse_probe_address` requires UDP 1982 on a LAN IPv4 address. The probe UI uses that parser. The unit test rejects `:9999`.
- **SEC-011, save path.** `save_group` and `set_custom_name` go through `clean_text` and `MAX_TEXT_CHARS`. The dialog truncates a new group name to 64 scalars. Store tests cover a newline and a long name on save, and a poisoned custom name on load.
- **SEC-012, partial.** Debug logging no longer prints an unbounded command body. It still prints up to 96 characters of JSON.
- **SEC-008, partial.** An `audit` job runs `cargo install cargo-audit --locked` and `cargo audit`.

What does not hold:

- **SEC-001.** The first address-changing packet sets `pending_seen` and returns `false`, so that packet does not emit `DeviceSeen`. That is the behavior the new session assertions check. It is not the behavior of the following packet. See section G, REVIEW-001.
- The same change sets `hold_address` to `false` on insert and again on relocate, and sets it back to `true` only on `Online`. Before this commit, insert and relocate set `hold_address` to `true` immediately. A second, different location during the first connection was ignored. It is now accepted. That is NEW-001, and it is a regression of the previous hold.
- `announce_online` runs for a `get_prop` error result as well as a success. `docs/SECURITY.md` says the new address is saved only after "a Yeelight sync." The code treats a JSON error line as that sync. That is NEW-002.
- A rejected `Relocate` returns `false` from `dispatch_waiting`, and both wait loops treat `false` as "stop the device task." The recommended behavior was to ignore the bad address. Today `ensure_device` will not send an address that fails `allows_control`, so this is not reachable from discovery. If it were reached, the task would exit rather than keep the old address. The unit test never calls `dispatch_waiting`.

Maintainability: the doc comment `Returns false when the address is outside the LAN control policy.` sits on `summarize_command`, which returns a `String`. The comment belongs on `try_relocate`. It does not change runtime behavior.

Side effects that are visible:

- A relocated session still moves its TCP destination immediately. Deferral applies to `DeviceSeen`, not to the socket.
- New devices keep `hold_address: false` until the first `Online`, so the first connection can be redirected.
- `DeviceStore::open` still sanitizes devices and still does not sanitize groups already in the file. Saving a group cleans it. Opening a file that was edited or written by an older build does not. That is local-file integrity, the same trust as the user account, and it is weaker than the device path. It does not reopen SEC-011's UI entry path.

No dependency was suppressed. `gettext-rs` and `ashpd` were left on the versions the dependency plan already said need a manifest edit and an MSRV decision. Leaving them unresolved is appropriate inside a review that was told not to perform broad upgrades. Recording them as open is correct.

## E. Stage 3 assessment

Stage 3 is the strongest of the three write-ups and still not reliable on the finding that mattered.

What it got right, and what this review re-checked in the source:

- SEC-003, SEC-006, SEC-010, and the SEC-011 save path match the code.
- SEC-002, SEC-004, SEC-005, SEC-007, and SEC-009 are still open, with the versions and the bind address this review observed.
- SEC-008 is partial: the audit job exists; action tags are still `@v5` / `@v6`; the Flatpak job is still `--privileged`.
- SEC-012 is partial: `summarize_command` keeps 96 characters.
- NEW-001 and NEW-002 are real. See section G.
- The yeelight test counts (37 + 3 + 10) match a fresh `cargo test -p yeelight -p yeelight-sim` run.
- `cargo audit` still exits 0 with the four remaining warnings and without `pin-project-lite`.

What it overclaimed:

> SSDP-only relocate no longer persists.

That sentence is true for the single probe in `live_session_ignores_a_second_address_until_it_fails`. It is false for the next datagram with the same `Location`. The verifier traced `if !admitted { continue; }` and the relocate branch that returns `false`. It did not trace the same-address branch, which returns `true` while `pending_seen` is still set. The test never sends that second datagram. A passing test of the first event is not evidence about the second.

The verification also treats "independent" as a method (do not take the remediation report as proof). The commit history is one author, one branch, five minutes after the fix. Catching NEW-001 and NEW-002 shows the pass was not empty. Missing a straight-line bypass of the medium fix shows it was not sufficient.

`cargo test -p lumen` is honestly marked not run. This review could not run it either. Store and command tests therefore remain unexecuted in this environment. Their source was read. That is weaker than a run.

A clean yeelight build, a green clippy run, and `cargo audit` exit 0 do not close SEC-001. `cargo audit` exits 0 while RUSTSEC-2026-0244 and the three unmaintained zbus warnings are still present, so the new CI job would be green on this lockfile too.

## F. Original findings review matrix

| Finding ID | Original severity | Independent assessment | Final status | Evidence |
| --- | --- | --- | --- | --- |
| LUMEN-SEC-001 | Medium | The post-outage, address-changing packet no longer emits `DeviceSeen` by itself. A second advertisement for the new address does, and `Online` is not tied to a successful `get_prop`. The in-memory TCP destination still moves on the first packet. | PARTIALLY RESOLVED | `manager.rs` 379–395 and 280–316; `connection.rs` 568–614; `window.rs` 624–639; session test at `session.rs` 903–916 (one probe). Bypass: REVIEW-001. Error-path `Online`: NEW-002. |
| LUMEN-SEC-002 | Low | The 64-device cap and load-time trim remain. There is no expiry, bulk forget, or per-source rate limit. A LAN peer that can pass `validate_discovery` can still fill the list. | NOT RESOLVED | `manager.rs` 397–399; `store.rs` `remember_seen` / `sanitize_devices`; session test `discovery_stops_at_the_device_cap` passed and only checks the cap. Accepted in Stage 2. The risk is unchanged. |
| LUMEN-SEC-003 | Low | `try_relocate` applies `allows_control` on the backoff path. The only production sender already checked the same policy. A rejected relocate would stop the device task rather than ignore the command; that sender does not emit a rejected address. | VERIFIED RESOLVED | `connection.rs` 258–276 and 159–163; `connection::tests::relocate_honors_control_policy_during_backoff` passed. Pre-fix assignment confirmed in the `2c6d40b` diff. |
| LUMEN-SEC-004 | Informational | Discovery and control are plaintext and unauthenticated. Lumen documents that and limits where it will connect. The protocol limitation is unchanged. | NOT RESOLVED | `docs/SECURITY.md`; `discovery_msg.rs` `validate_discovery`; `limits.rs` `allows_control`. Inherited. Closing it is not an application change. |
| LUMEN-SEC-005 | Low | `gettext-rs` 0.7.7 is still a direct dependency. `init_locale` still calls `setlocale`. RUSTSEC-2026-0244 still warns, patched in `>= 0.8.0`. The call is on the main thread before GTK and the portal runtime. That reduces the chance of a race with Lumen's own threads. It leaves the unsound safe API in the build. | NOT RESOLVED | `Cargo.toml` `gettext-rs = "0.7"`; `Cargo.lock` 0.7.7; `src/main.rs` 34–35; this review's `cargo audit`; advisory text in the local DB. |
| LUMEN-SEC-006 | Low | Lockfile now contains `pin-project-lite` 0.2.19 only. `cargo audit` does not report a yanked `pin-project-lite`. | VERIFIED RESOLVED | `Cargo.lock` checksum `f120c8d5…`; `cargo tree -i pin-project-lite`; `cargo audit` output from this review. |
| LUMEN-SEC-007 | Informational | `zbus_names` 4.3.5, `zvariant` 5.15.1, and `zvariant_derive` 5.15.1 remain, via `ashpd` 0.13.13 and `zbus` 5.19.0. Advisories are unmaintained, with no patched standalone release. No functional defect in Lumen was shown. | NOT RESOLVED | `cargo tree` and `cargo audit` in this review. Clearing them is the `ashpd` 0.14 / `zbus` 6 migration already planned, which raises the stated Rust minimum. |
| LUMEN-SEC-008 | Informational | CI now runs `cargo audit`. The job uses floating action tags, installs an unpinned `cargo-audit`, and exits 0 when only warnings are present. Flatpak `--privileged` is unchanged. | PARTIALLY RESOLVED | `.github/workflows/ci.yml` `audit` job; this review's audit exit code 0 with four warnings. |
| LUMEN-SEC-009 | Informational | Advertisements are still bound to `0.0.0.0` and joined on `INADDR_ANY`. Non-LAN sources are dropped later. | NOT RESOLVED | `discovery.rs` `bind_advert_socket` 190–197; `validate_discovery` 126–144. |
| LUMEN-SEC-010 | Low | The UI parser accepts a LAN IPv4 address only on UDP 1982. The manager `Probe` arm still sends whatever LAN address it is given, which the simulator tests need. The local user path that Stage 1 identified is closed. | VERIFIED RESOLVED | `src/commands.rs` 33–39; `window.rs` probe call uses `parse_probe_address`; unit test passed as part of the yeelight/lumen split — the test lives in `src/commands.rs` and was **not** executed here because `cargo test -p lumen` needs GTK. The parser was read. Yeelight session probes still use the manager directly and passed. |
| LUMEN-SEC-011 | Low | User-entered custom names and group names are cleaned and length-capped on save. Control characters are stripped. An empty cleaned group name is dropped. GTK labels use `set_label`, not markup. Groups already stored in `devices.json` are not cleaned on open. | VERIFIED RESOLVED | `store.rs` `stored_custom_name`, `sanitize_group`, `save_group`; `group_dialog.rs` 88–97; `device_object.rs` `apply_state`. Store tests were not executed in this environment (GTK). The implementation matches the tests' assertions on the save path. Load-path gap for groups is a residual, recorded in section K as optional. |
| LUMEN-SEC-012 | Informational | Full command bodies are no longer logged. Debug output still includes up to 96 characters of the encoded JSON, which can contain a short `set_name` value, plus the byte length. Default filter in `main` is `info`. | PARTIALLY RESOLVED | `connection.rs` 249–256 and 629–633. No regression test. |

Stage 3's NEW-001 and NEW-002 are not original Stage 1 IDs. They are confirmed in section G.

## G. Newly identified findings

### Confirmed from Stage 3

#### NEW-001 — Address hold relaxed until first `Online`

**Severity:** Low. **Confidence:** High. **Status:** REGRESSION INTRODUCED.

**Location:** `crates/yeelight/src/manager.rs`, `Running` insert at lines 417–425, and the relocate assignment at lines 388–392.

Before `a5123a3`, a new `Running` device and a relocate both set `hold_address: true`. A different advertisement could not move the device until the session became `Unavailable`. The remediated code sets `hold_address` to `false` until `ConnectionState::Online`.

While a device is connecting — including a device just restored from `devices.json`, and a device just relocated — another valid discovery packet with the same id and a different `Location` calls `Relocate` and replaces `pending_seen`. The first `DeviceSeen` for a brand-new id is still emitted immediately (`ensure_device` returns `true` on insert). Persistence of that first sighting is not deferred. Only a later conflicting address is.

**Impact:** During the connect timeout (default 3 seconds) and any backoff, a LAN advertisement can redirect a light that the user has not yet seen as online. This is narrower than a full post-outage takeover and it is a real weakening of LUMEN-03's hold-on-adopt behavior.

**Remediation:** Keep `hold_address: true` from the moment a location is adopted until that session is `Unavailable`, and use `pending_seen` only to defer persistence of a relocate that was allowed because the previous session had already failed. Add a session test that delivers two loopback advertisements with the same id and different ports before the first `Online`, and assert the control socket stays on the first address.

#### NEW-002 — `Online` after a failed or empty `get_prop`

**Severity:** Low. **Confidence:** High. **Status:** confirmed, still present. This is why SEC-001 stays partial even on the single-packet path.

**Location:** `crates/yeelight/src/connection.rs` `handle_line` lines 568–614.

`announce_online` runs when the in-flight command's result is `Ok`, when it is a quota error, and when it is any other device error. The first command on a connection is `Command::sync()` (`get_prop`). A peer that accepts TCP and returns a matching JSON line becomes `Online`. Any of these is enough:

- `{"id":1,"result":[]}`
- `{"id":1,"result":["ok"]}`
- `{"id":1,"error":{"code":-1,"message":"no"}}`

The manager then takes `pending_seen` and emits `DeviceSeen`. `docs/SECURITY.md` describes this as a completed Yeelight sync. The code does not require the property values the sync asked for.

Quota errors also announce online, then may later transition to stuck. A single error line is enough to flush `pending_seen` first.

**Impact:** After an outage, a host that can complete a TCP handshake and write one JSON line is stored and shown as the light. That is a small imposter, and it is ordinary for a protocol with no authentication. It is a weaker gate than Stage 1 requested.

**Remediation:** Announce online and flush `pending_seen` only after the sync `get_prop` returns a result array that was applied as a property read. Leave the session in `Connecting` or `Unavailable` on error. Test with a peer that returns an error line and with a peer that returns an empty `result` array; assert no `DeviceSeen` for the relocated address and no `Online`.

Stage 3 described the error branches. The empty `result` array is the same gate, and it also qualifies.

### Found in this review

#### REVIEW-001 — Repeated discovery for a relocated address persists before sync

**Severity:** Medium. **Confidence:** High.

**Location:**

- `crates/yeelight/src/manager.rs` `ensure_device` lines 379–395
- caller at lines 280–288
- flush at lines 293–316
- persistence in `src/widgets/window.rs` lines 624–639 (`remember_seen`)

**What the code does:**

1. A known id with `hold_address == false` and a new `Location` sends `Relocate`, stores the new address in `Running.addr`, saves the advertisement in `pending_seen`, and returns `false`. The packet loop does not emit `DeviceSeen`.
2. `hold_address` stays `false`.
3. Another advertisement with the same id and the same `Location` takes the branch at lines 394–395 and returns `true`.
4. The packet loop emits `DeviceSeen` and `StateChanged` built from that advertisement.
5. The window writes `devices.json` and updates the card from `DeviceSeen`.

Nothing in step 3 consults `pending_seen` or waits for `Online`. `Unavailable` does not clear `pending_seen` either (lines 297–299). A later `Online` from whichever socket happens to complete an RPC flushes whatever advertisement is stored, with no check that `Running.addr` is the socket that synced.

**Why this is deterministic:** The manager loop processes discovery packets one at a time on the same task that would observe `Online`. `Online` cannot be produced until TCP connects and a JSON line comes back. Two UDP datagrams already queued, or sent back to back, are both applied first. The default scan sends three searches (`searches_per_scan: 3`). A bulb that answers more than once, or an imposter that sends two `NOTIFY`s, hits step 3 before sync.

**Attack:** The attacker has already seen the bulb's id on the LAN. The real session is `Unavailable` (Wi-Fi blip, bulb powered off, or Lumen's own timeout). The attacker sends two discovery messages whose source address equals `Location`, using the victim id and the attacker's `ip:55443`. The first message only redirects the socket. The second message persists the attacker's address, model, firmware, and name, and applies discovery power and brightness to the card. A later process start tracks that saved address. If the attacker then answers `get_prop` with any matching JSON result or error, NEW-002 marks the card online and `hold_address` sticks, so the real bulb's advertisements are ignored until that session drops.

**Impact:** Integrity of the saved device list and of the card the user treats as that light. Commands follow the relocated socket once a connection completes. This does not cross a host boundary and does not bypass `allows_control` or the private-address check. It removes the property Stage 2 and Stage 3 say they added.

**The existing test does not cover it.** `live_session_ignores_a_second_address_until_it_fails` sends one probe after `Unavailable` and asserts that the first event is not `DeviceSeen`. That assertion matches step 1. The test then waits until `Online` and expects the deferred `DeviceSeen`. It never delivers a second advertisement.

**Remediation:** While `pending_seen` is set, or more simply whenever the current location has not yet reached a successful sync, do not return `true` from `ensure_device` for that id. Same-address advertisements can refresh `pending_seen` and must not emit `DeviceSeen`. Clear `pending_seen` when the attempt becomes `Unavailable` without an `Online`. Flush it only if the `Online` session's address is the pending location. Add a session test that probes the relocated simulator twice before it accepts TCP, and assert that no `DeviceSeen` carries the new address until a successful `get_prop`.

#### REVIEW-002 — Per-light controls enqueue commands while the card is unavailable

**Severity:** Low. **Confidence:** High.

**Location:** `src/widgets/window.rs` lines 292–295 and `send_power` / `send_brightness` (403–418); `src/widgets/device_card.rs` `sync_visuals` (336–343) adds the `unavailable` CSS class and does not disable the switch or slider. Group fan-out does check `receives_power` (`src/commands.rs` 43–44), which requires `online`.

**Behavior:** A power or brightness change on a card calls the backend even when `ConnectionState` is `Unavailable` or `Connecting`. `dispatch_waiting` queues that command on the scheduler. `connect_and_serve` sends `get_prop` first and sends the queued command after the in-flight result completes. The result can be the error path in NEW-002.

**Impact:** After REVIEW-001 or a successful relocate, a toggle the user makes while the card still looks unavailable is delivered to the new endpoint once that endpoint answers one JSON line. Group actions do not have this gap. This is local UX, not a remote injection into the application.

**Remediation:** Ignore per-light power, brightness, color, effect, and timer actions unless the device is `Online`, matching the group fan-out rule. Drop scheduler entries that were queued before the session that just became online.

## H. Rust dependency security

This review ran `cargo audit` 0.23.0 against the current lockfile. Exit code **0**. No vulnerability-class advisories. Four warnings. The advisory database commit is `7720381ba`, the same commit cited by the 2026-12-04 record, so this is not a newer database. 174 crate dependencies. No audit ignore file.

| Advisory | Crate | Locked | Class | Chain | This run |
| --- | --- | --- | --- | --- | --- |
| RUSTSEC-2026-0244 | `gettext-rs` 0.7.7 | direct, requirement `^0.7` | unsound, informational. Affected functions: `setlocale`, `TextDomain::init`, fixed in `>= 0.8.0` by making them `unsafe` | `lumen` → `gettext-rs` | Open. Lumen calls `setlocale` once in `init_locale` before GTK and before the portal runtime. It does not call `TextDomain::init`. |
| RUSTSEC-2026-0371 | `zbus_names` 4.3.5 | transitive | unmaintained, no patched release | `lumen` → `ashpd` 0.13.13 → `zbus` 5.19.0 | Open. No defect is stated. |
| RUSTSEC-2026-0370 | `zvariant` 5.15.1 | transitive | unmaintained, no patched release | same `zbus` 5.19.0 | Open. |
| RUSTSEC-2026-0372 | `zvariant_derive` 5.15.1 | transitive proc-macro | unmaintained, no patched release | `zvariant` | Open. |
| (no RustSec id) | `pin-project-lite` | was 0.2.17, now **0.2.19** | yanked warning | tokio, futures, tracing, glib/gio, `zbus` via the parents listed by `cargo tree` | **Cleared** in this scan. |

The 2026-12-04 record's five warnings were three unmaintained crates, one unsound crate, and one yanked crate. They were not five CVEs. Stage 1 repeated that classification. Stage 2 updated only the yanked crate. That update is the one that did not need a manifest edit, which matches the dependency remediation plan. This review's scan shows the yanked warning gone and the other four unchanged.

`cargo update -p gettext-rs` cannot reach 0.8 or 0.9 while the requirement is `^0.7`. `ashpd` 0.13 cannot select `zbus` 6. Both points in the existing remediation plan are still accurate. This review did not modify manifests and did not re-check crates.io for newer releases than that plan recorded.

Required action: keep SEC-005 and SEC-007 open until the planned manifest changes are compiled and re-audited. Do not add advisory ignores to make CI green. The new CI job, as written, already exits 0 on this lockfile.

The `pin-project-lite` 0.2.19 bump is a one-crate lockfile change. Yeelight tests and clippy passed after it. That does not prove every macro expansion in tokio or glib changed; it does prove this workspace still compiles and its yeelight tests pass on 0.2.19.

## I. Yeelight protocol security

### Inherited limitations

Yeelight LAN control, as implemented and as documented in `docs/SECURITY.md`, uses UDP discovery and TCP control with no encryption and no client authentication. A device id is a string the speaker chooses. Lumen cannot add mutual authentication or confidentiality that the bulb will enforce. Network isolation, and not forwarding UDP 1982 or TCP 55443, is the control that actually keeps strangers off the bulbs. SEC-004 stays an accepted inherited risk.

An on-LAN attacker who can spoof a source address can still satisfy `validate_discovery`, because that check compares the datagram's source IP to the `Location` IP. It is not proof the speaker owns that address. The documentation says this plainly. That residual is correct.

### Controls that are actually implemented

- Discovery payloads are copied into a 2048-byte buffer. Non-UTF-8, `M-SEARCH` requests, non-IPv4 sources, location/source mismatches, non-LAN addresses, and disallowed control ports are dropped in `validate_discovery` / `dispatch`.
- `allows_control` allows loopback on any port (simulator) and other private or link-local IPv4 addresses only on TCP 55443. Public IPv4 and all IPv6 are refused. `run_device` and `transact` check it before connect. Relocate checks it again in-session and on the backoff helper.
- TCP reads go through `read_limited_line` with an 8 KiB cap. There is no `read_line` left in the Rust sources. JSON parse failures are ignored per line rather than panicking (`malformed_json_is_an_error_not_a_panic` passed).
- Command ids are matched to the in-flight command. A mismatched id does not clear the in-flight slot.
- Command encoding uses `serde_json`, so a bulb name cannot break out of the JSON string by quoting.
- At most 64 tracked devices. Ids must be short and free of control characters. Discovery and control-channel names are capped at 64 scalars with control characters removed.
- Connect and command timeouts exist (`connect_timeout` default 3 seconds, `command_timeout` default 5 seconds) with backoff. The scheduler caps command rate.
- No listening TCP control port. Music mode is not implemented.
- Flatpak requests `--share=network`, Wayland, IPC, fallback X11, and `dri`. It does not request home or the session bus as a filesystem permission. Portals are how background mode and shortcuts are requested. That network share is required for LAN discovery; the sandbox cannot express "LAN only."
- User-facing probe entry no longer chooses an arbitrary UDP port.

### Weaknesses that remain application-level

- REVIEW-001 and NEW-002: relocated identity is persisted on a repeated advertisement, and `Online` does not mean a successful property read.
- NEW-001: the connecting window does not hold the address.
- REVIEW-002: card controls are live while the session is down.
- SEC-002: the 64-slot list is still a persistence DoS by any LAN speaker who can mint ids.
- SEC-009: the advert socket is on every IPv4 interface. Filtering happens after receive. A multi-homed host still accepts a spoofed LAN-looking datagram on a public interface if the packet arrives.
- Same-address advertisements always refresh UI state from discovery, including while the TCP session is online, because `hold_address` is only consulted when the address changes. A speaker who can spoof the bulb's current source IP can push name and power into the card without the TCP channel. That limitation is the protocol's, and Lumen already documents source spoofing. It is separate from REVIEW-001, which is the unverified *new* address being saved.
- `devices.json` is written with `glib::file_set_contents` under the XDG config directory. Contents are names and LAN addresses, not credentials. Permissions follow the user's umask.

### Outside the application

- Keep bulbs and this host on a network the operator trusts. Do not port-forward 1982 or 55443.
- Client isolation or a separate SSID limits who can spoof discovery. Lumen cannot enforce that.
- A cryptographic device identity would be a protocol change. Recommending it as a Lumen patch would be the wrong layer.

## J. Testing and validation results

| Check | Result | Evidence |
| --- | --- | --- |
| Unit tests (`yeelight`) | PASS | `cargo test -p yeelight -p yeelight-sim --offline`. 37 passed in `yeelight` lib tests. |
| Integration tests (session) | PASS | Same command. 10 passed in `crates/yeelight/tests/session.rs`, including `live_session_ignores_a_second_address_until_it_fails`. |
| Regression tests | PASS | Same command. 3 passed in `security_regressions.rs`. They pin LAN policy constants and `validate_discovery`. They do not exercise relocate deferral. |
| `yeelight-sim` unit tests | PASS | 0 tests in the simulator crate. The simulator is used by the session harness. |
| App tests (`lumen`, including store and `parse_probe_address`) | NOT RUN | `pkg-config` cannot see GTK 4 or libadwaita. `toolbox list` showed no container. Not started, so no compile of the GTK crate was left half-done as a fake result. |
| Build (`yeelight`, `yeelight-sim`) | PASS | The test and clippy runs compiled both crates. |
| Build (`lumen`) | NOT RUN | Same missing GTK dependency. |
| Clippy (`yeelight`, `yeelight-sim`, `-D warnings`) | PASS | Re-run after `cargo clean -p yeelight -p yeelight-sim`. Exit 0. |
| Clippy (`lumen`) | NOT RUN | Needs the GTK crates. |
| `cargo fmt --all --check` | PASS | Exit 0. |
| Cargo Audit | PASS (exit 0, warnings remain) | 4 warnings: RUSTSEC-2026-0244, RUSTSEC-2026-0370, RUSTSEC-2026-0371, RUSTSEC-2026-0372. No yanked `pin-project-lite`. No vulnerability errors. DB `7720381ba`. |
| Flatpak build | NOT RUN | Out of scope for this local review; manifest was read. |
| Two-packet relocate test | NOT RUN | No such test exists. This review did not add one and did not send LAN traffic. REVIEW-001 is from the control flow in `ensure_device`, which is straight-line. |

The session test that Stage 2 cites is real and it passed. It establishes only that the first post-outage probe does not emit `DeviceSeen` as its first event, and that `DeviceSeen` follows `Online` when the second simulator speaks valid Yeelight. That is the path the imposter wants the reviewer to look at.

## K. Outstanding actions

Ordered by what has to be true before this remediation can be treated as complete.

1. **REVIEW-001 / LUMEN-SEC-001.** Risk: a second discovery datagram saves an unverified address and card state. Correction: `ensure_device` must not admit `DeviceSeen` for an id whose latest location is not yet synced; same-address packets during `pending_seen` must not return `true`. Files: `crates/yeelight/src/manager.rs`, `src/widgets/window.rs` (persistence follows `DeviceSeen`), `crates/yeelight/tests/session.rs`. Validation: a session test with two advertisements before TCP accept, asserting no `DeviceSeen` for the new address and no reliance on event order alone.

2. **NEW-002 / LUMEN-SEC-001.** Risk: one JSON error or an empty `result` marks the relocated peer online and flushes `pending_seen`. Correction: require a successful sync property read. Also clear `pending_seen` on `Unavailable`, and flush it only when the online address is the pending address. Files: `crates/yeelight/src/connection.rs`, `crates/yeelight/src/manager.rs`, `docs/SECURITY.md` (the sentence at line 25 currently overstates the check). Validation: simulator or local peer returning an error line and an empty result; assert the card stays offline and the address is not saved.

3. **NEW-001.** Risk: the connecting window can be redirected, which the previous hold forbade. Correction: `hold_address: true` from adopt until `Unavailable`, without giving up the persistence deferral on a relocate that happens after a failed session. Files: `crates/yeelight/src/manager.rs`. Validation: two different locations before the first `Online`; control remains on the first.

4. **REVIEW-002.** Risk: an unavailable card still queues commands for the relocated socket. Correction: gate per-light actions on `online`, and drop pre-sync queued commands. Files: `src/widgets/window.rs`, `src/widgets/device_card.rs`. Validation: `cargo test -p lumen` once GTK is available, plus a session test that a `SetPower` issued before `Online` is not written to the new socket.

5. **Re-run the GTK suite.** Risk: SEC-010 and SEC-011 tests in `src/commands.rs` and `src/store.rs` were not executed in Stage 3 or here. Correction: `cargo test -p lumen` in an environment with GTK 4, libadwaita, and `blueprint-compiler`. This does not replace items 1–3.

6. **LUMEN-SEC-005.** Risk: unsound `setlocale` remains in process startup. Correction: depend on `gettext-rs` 0.9 (or at least 0.8), mark the call `unsafe` with the crate's conditions, rebuild. Files: `Cargo.toml`, `Cargo.lock`, `src/main.rs`. Validation: `cargo audit` no longer lists RUSTSEC-2026-0244; the app still initializes gettext.

7. **LUMEN-SEC-008.** Risk: the audit job does not fail on the warnings above, and Actions are floating tags. Correction: pin action SHAs; decide explicitly whether warnings fail the job after SEC-005/007 are handled, rather than treating exit 0 as a clean bill. The Flatpak `--privileged` option remains a separate, already-documented builder constraint.

8. **LUMEN-SEC-002, SEC-007, SEC-009, SEC-012.** Lower urgency. Bulk removal or expiry of unseen devices; `ashpd` 0.14 with the Rust minimum raised as the dependency plan describes; interface-scoped discovery bind after multi-homed testing; shorten or redact the 96-character debug summary. Optional: run stored groups through `sanitize_group` on open so a hand-edited file matches the device sanitizer.

SEC-004 needs no code change. The user-facing note in `docs/SECURITY.md` should stay aligned with whatever gate items 1 and 2 actually implement.

## L. Final verdict

**NOT APPROVED.**

The low-severity remediation that can be checked in this tree is largely real: relocate policy on the backoff path, discovery-port probe parsing, saved name cleanup, yanked `pin-project-lite` removed, debug bodies truncated, and a CI audit job added. Dependency warnings were interpreted as warnings. The Yeelight protocol was not misclassified as something Lumen could encrypt.

The medium finding was the point of the cycle. Its fix returns `false` for the packet that changes the address and `true` for the next packet that repeats it, and the verification's test never sends that next packet. Stage 3 then reported that an SSDP-only relocate no longer persists. That conclusion is not justified. `Online` is also reachable without a successful property read, and the change turned address hold off for the whole connecting period.

Until REVIEW-001, NEW-002, and NEW-001 are fixed and covered by tests that fail on the bypass, this remediation is not complete. A green `cargo test -p yeelight` run and a `cargo audit` exit code of 0 do not change that.

---

Stage 1: [SECURITY_AUDIT.md](SECURITY_AUDIT.md)

Stage 2: [REMEDIATION_REPORT.md](REMEDIATION_REPORT.md)

Stage 3: [SECURITY_REAUDIT.md](SECURITY_REAUDIT.md)
