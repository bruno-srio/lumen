# Follow-up verification of security run `lumen-2026-12-05`

Independent check of the corrective remediation that followed [INDEPENDENT_REVIEW.md](INDEPENDENT_REVIEW.md). This review did not modify application source, tests, dependencies, or earlier reports. The only file added by this review is this document.

| Field | Value |
| --- | --- |
| Run | `lumen-2026-12-05` (Lumen 0.4.2) |
| Earlier run, background only | `lumen-2026-12-03`. Its findings are not re-adjudicated. |
| Tree the previous independent review inspected | `ebe0e1e` (implementation identical to `2c2c2db` / `a5123a3`; that commit only added the review) |
| Corrective commit | `639ae3d` (`Hold a relocated light until a real property sync succeeds.`) |
| Tree inspected | `639ae3d` on branch `security-regression-tests` |
| `main` and `origin/main` | `2c6d40b` (`Release Lumen 0.4.2.`). Unchanged. |
| Review date | 2026-12-05 |
| Working tree at the start of this review | Clean. The branch has no upstream. |

## A. Executive summary

**Verdict: APPROVED WITH CONDITIONS.**

**Merge readiness: READY FOR FURTHER DEVELOPER REVIEW.**

The corrective commit does the thing the previous review said was missing. While a relocated address is waiting for a control sync, `ensure_device` no longer admits `DeviceSeen` for a second advertisement of that address. `hold_address` is true from the moment a location is adopted until that session is `Unavailable`. `Online`, and therefore the flush of `pending_seen` into the saved device list, is no longer reached by an error line, a quota error, or an empty `get_prop` result on their own. Per-light power, brightness, color, effect, and sleep actions return before they reach the backend when the card is not online. The earlier low-severity fixes (relocate policy, probe port, saved-name cleanup, yanked `pin-project-lite`, debug truncation, CI audit job) are still present. `main` was not moved.

That is enough to retire the previous **NOT APPROVED** verdict. The hole that verdict rested on was deterministic: two discovery datagrams saved an unverified address before any TCP sync. That path now returns without a `DeviceSeen`.

Two limits keep this from an unqualified approval.

A failed sync does not end the connection. The manager has already set `hold_address`, so the unverified peer keeps the id until the socket closes or the process restarts. Search does not drop that socket. The address is not written to `devices.json` unless something later produces `Online`.

`Online` is still produced by a successful command that is not the sync. The scheduler is not cleared when a session drops, and saving a name onto the bulb is not covered by the new online check. A brightness or name command left queued across the outage can still promote the relocated peer and flush `pending_seen` after `get_prop` itself was rejected. The idle case from the previous review (two datagrams, then one error or empty result, nothing else queued) no longer persists.

`docs/SECURITY.md` now describes the property-read gate in terms that match the sync path. It does not describe the queued-command exception or the stuck connecting session.

Dependency warnings are unchanged: `gettext-rs` 0.7.7 unsound, three unmaintained `zbus` crates, no vulnerability-class advisories, no suppressions. Those were already accepted as follow-up work.

This verdict is about the security of the corrective diff. It is not permission to merge. The protocol crate's tests, clippy, and formatting pass. `cargo test -p lumen` fails one GTK test on a second `gtk::init()` call. That failure predates `639ae3d` and does not exercise the relocate logic. The app CI job runs that suite and would fail until the harness is fixed.

## B. Review scope and evidence

### Inspected directly

Reports, read in full for this run:

- `docs/security/runs/lumen-2026-12-05/INDEPENDENT_REVIEW.md`
- `docs/security/runs/lumen-2026-12-05/REVIEW_REMEDIATION_REPORT.md`
- `docs/security/README.md`
- `docs/SECURITY.md`

Used to confirm the finding list and that earlier dispositions were not silently rewritten:

- `docs/security/runs/lumen-2026-12-05/SECURITY_AUDIT.md`
- `docs/security/runs/lumen-2026-12-05/REMEDIATION_REPORT.md`
- `docs/security/runs/lumen-2026-12-05/SECURITY_REAUDIT.md`
- `docs/security/dependency-audits/2026-12-04-233924/CARGO_AUDIT.md` (background; this review re-ran `cargo audit`)

Git, read-only. No checkout, reset, or commit.

- `main` and `origin/main` both `2c6d40b585aef31fc4ffe36c26cbf1d276c2b439`
- `HEAD` `639ae3dafc9eedb0f5df387829ef27f5919319f4`
- `git merge-base main HEAD` is `2c6d40b`
- Branch `security-regression-tests`, no upstream, clean before this report
- History from `main` is linear: `a611999`, `c619c0c`, `a5123a3`, `2c2c2db`, `ebe0e1e`, `639ae3d`. One author. The corrective work is the last commit only.
- Full diff `ebe0e1e..639ae3d` (the corrective delta) and `main...HEAD` (the whole branch)

Source read against that diff and the surrounding paths:

- `crates/yeelight/src/manager.rs` (`ensure_device`, event flush, `hold_address`, `pending_seen`)
- `crates/yeelight/src/connection.rs` (`handle_line`, `sync_establishes_session`, `try_relocate`, `dispatch_waiting`, scheduler use across reconnect)
- `crates/yeelight/src/scheduler.rs`
- `crates/yeelight/src/discovery.rs`, `discovery_msg.rs`, `limits.rs`, `protocol.rs`, `props.rs`
- `crates/yeelight/tests/session.rs`, `security_regressions.rs`
- `crates/yeelight-sim/src/lib.rs` (`get_prop` returns real property strings)
- `src/widgets/window.rs`, `src/widgets/device_card.rs`
- `src/store.rs`, `src/commands.rs`, `src/model/device_object.rs`, `src/main.rs`
- `.github/workflows/ci.yml`
- `Cargo.toml`, `Cargo.lock` entries for `gettext-rs`, `pin-project-lite`, `ashpd`, `zbus`, `zbus_names`, `zvariant`, `zvariant_derive`

No `unsafe` blocks in the workspace Rust sources. No `deny.toml` and no `.cargo/audit.toml`.

### Claims checked, not adopted

`REVIEW_REMEDIATION_REPORT.md` describes the diff accurately: pending admission block, hold restored, sync predicate, conditional flush, UI guards, group-name trim. Those functions are in the tree. The report's test narrative is weaker than the diff. The second probe was added, and the session test passes, but `wait_for` drops every event that is not the one it is looking for, so a `DeviceSeen` before `Online` would not fail the test. The new unit test calls `sync_establishes_session` on a struct. It does not feed an error line or an empty result through `handle_line`. The reported GTK failure names `bulb_name_from_state_respects_the_protocol_text_cap`. On this machine that test passed, and `status_describes_power_effects_and_failures` failed, because both call `gtk::init()` and GTK allows that call from only one thread.

### Commands executed

| Command | Exit | Where |
| --- | --- | --- |
| `cargo test -p yeelight -p yeelight-sim --offline -- --test-threads=8` | 0 | Host. 38 library + 3 security + 10 session passed. Simulator unit tests: 0. |
| `cargo clippy -p yeelight -p yeelight-sim --all-targets --offline -- -D warnings` | 0 | Host |
| `cargo fmt --all --check` | 0 | Host |
| `cargo audit` (cargo-audit 0.23.0) | 0 | Advisory DB `7720381ba` (2026-12-05 00:15 +0100), 1617 advisories, 174 crates. Four warnings, no vulnerability errors. |
| `cargo tree -i` for `gettext-rs`, `pin-project-lite`, `zbus_names` | 0 | Chains in section F |
| `./scripts/lumen test` | 101 | Toolbox `yeelight-dev`. Wrapper summary is unreliable once a test panics; the embedded cargo line is `26 passed; 1 failed`. |
| `toolbox run -c yeelight-dev cargo test -p lumen -- --test-threads=1` | 101 | Same target dir the script uses (`$LUMEN_WORK/cargo/toolbox`). 26 passed, 1 failed: GTK init on the second device-object test. |
| `toolbox run -c yeelight-dev cargo clippy -p lumen --all-targets -- -D warnings` | 101 | Five lints. None are in the corrective diff. CI does not clippy `lumen`. |
| `pkg-config --exists gtk4` and `libadwaita-1` | missing | Host has no GTK. App tests ran in Toolbox, which is the path `scripts/lumen` uses on this machine. |

No Flatpak build. No packet to a real bulb or to the network outside the in-process simulator used by `session.rs`. No dependency install and no manifest edit. `cargo audit` fetched the existing advisory database and left it on the same commit.

## C. Original independent findings verification

| Original finding ID | Original severity | Corrective action | Final verification status | Confidence |
| --- | --- | --- | --- | --- |
| LUMEN-SEC-001 | Medium | Block `DeviceSeen` while `pending_seen` is set; flush only after `Online` at the same address; require power or brightness on the sync result | PARTIALLY RESOLVED | High |
| LUMEN-SEC-002 | Low | None | NOT RESOLVED | High |
| LUMEN-SEC-003 | Low | Kept `try_relocate` | VERIFIED RESOLVED | High |
| LUMEN-SEC-004 | Informational | Wording in `docs/SECURITY.md` only | NOT RESOLVED | High |
| LUMEN-SEC-005 | Low | None | NOT RESOLVED | High |
| LUMEN-SEC-006 | Low | Kept `pin-project-lite` 0.2.19 | VERIFIED RESOLVED | High |
| LUMEN-SEC-007 | Informational | None | NOT RESOLVED | High |
| LUMEN-SEC-008 | Informational | Kept the audit job; no pinning change | PARTIALLY RESOLVED | High |
| LUMEN-SEC-009 | Informational | None | NOT RESOLVED | High |
| LUMEN-SEC-010 | Low | Kept `parse_probe_address` | VERIFIED RESOLVED | High |
| LUMEN-SEC-011 | Low | Kept save-path cleanup; trim whitespace-only group names | VERIFIED RESOLVED | High |
| LUMEN-SEC-012 | Informational | Kept the 96-character debug summary | PARTIALLY RESOLVED | High |
| NEW-001 | Low | `hold_address: true` on insert and on relocate | VERIFIED RESOLVED | High |
| NEW-002 | Low | `announce_online` only for a sync result that parses power or brightness; errors on that command do not announce | PARTIALLY RESOLVED | High |
| REVIEW-001 | Medium | Same-address branch returns false while `pending_seen` is set | VERIFIED RESOLVED | High |
| REVIEW-002 | Low | `device_online` guard on power, brightness, tint, effects, and sleep | PARTIALLY RESOLVED | High |

SEC-004 stays **NOT RESOLVED** because the protocol still has no authentication. That is the correct classification, not an unfinished patch. The same applies to the accepted residuals SEC-002, SEC-007, and SEC-009: the corrective pass left them as the previous review ranked them, and the code still matches that ranking.

### LUMEN-SEC-001 — post-outage discovery persisted a new address

**Status: PARTIALLY RESOLVED.**

The previous review's bypass is closed. In `ensure_device`, a different address is ignored while `hold_address` is set. After `Unavailable` clears the hold, the first new address sends `Relocate`, stores `pending_seen`, sets the hold again, and returns false. A later advertisement of that same address updates `pending_seen` and also returns false (`manager.rs` lines 383–408). The packet loop therefore does not emit `DeviceSeen`. `Unavailable` now clears `pending_seen` (lines 299–302). `Online` flushes it only when `info.location == running.addr` (lines 293–297).

The session that the previous review described — two discovery messages, no queued command, then a `get_prop` error or an empty result — does not write the new address. Persistence still follows `DeviceSeen` in `window.rs` (`remember_seen` at lines 649–664), and that event is now tied to the flush.

What remains is NEW-002's leftover path, written up below: any later successful non-sync command still emits `Online`, and that `Online` still flushes `pending_seen`. The TCP destination still changes on the first relocating packet. That move is how the sync is attempted. It is not, by itself, the persistence bug.

The regression test sends the second probe (`session.rs` lines 909–914) and asserts that the first following event is not `DeviceSeen` (lines 916–923). It then calls `wait_for` for `Online`. `wait_for` discards non-matching events (lines 41–42). A `DeviceSeen` sitting between `Connecting` and `Online` would be thrown away, and the test would still pass. The fix is visible in straight-line code. The test would not reliably catch a regression. The happy path is real: with the simulator's `get_prop` returning `power` and `bright`, the test reaches `Online` and then a `DeviceSeen` whose name is `Spoof` and whose port is the second simulator. That test passed in this review.

### REVIEW-001 — repeated discovery persisted before sync

**Status: VERIFIED RESOLVED.**

This was the specific second-advertisement branch. It now returns false for as long as `pending_seen` is `Some`. Same-address packets refresh the deferred advertisement and do not emit `DeviceSeen`. A different address during that window hits `hold_address` first and is ignored. The redundant `pending_seen` check on the different-address arm is unreachable while the invariant holds: `pending_seen` is set only together with `hold_address: true`, and `Unavailable` clears both. Unreachable defense is not a remaining bypass.

Confidence is high on the source and only moderate on the test, for the reason in SEC-001. Resolving the finding is based on the control flow, which does not depend on event timing inside the manager task. Discovery packets and device events are handled one at a time on that task. Two datagrams already queued are both applied before a TCP `Online` can be observed.

### NEW-001 — address hold was off until the first `Online`

**Status: VERIFIED RESOLVED.**

Insert sets `hold_address: true` (`manager.rs` lines 432–439). Relocate sets it true again (line 399) instead of false. The only assignment to false is the `Unavailable` arm (line 300). A second location advertised while the first connection is still in progress is ignored. That restores the hold the previous remediation had removed.

The corrective report cites the existing "second probe while the first simulator is online" assertions. Those assertions cover a live session, which already held the address before this commit. They do not send two different locations before the first `Online`. The insert path is still a direct branch, and this review treats the missing test as a coverage gap rather than an open redirect.

The first sighting of a new id still returns true and can be saved before that first sync. The previous review called that out and asked to defer only a relocate that happens after a failed session. The implementation matches that request.

### NEW-002 — `Online` after a failed or empty `get_prop`

**Status: PARTIALLY RESOLVED.**

`handle_line` takes the in-flight command, then:

- A sync `GetProp` whose values parse to `power` or `bright` emits state and `Online` (`connection.rs` lines 572–578). `Command::sync()` asks for `SYNC_PROPS`, which starts with `power` and `bright`.
- A sync result that parses to neither does not announce. `LightState::default()` fails `sync_establishes_session`. An empty array, a bare `"ok"`, or a name-only row stays offline. The unit test covers the default struct and a struct with `power: Some(true)`. It does not cover `bright` alone, and it does not call `handle_line`.
- A sync error, including a quota error, does not announce (lines 596–608). The in-flight slot is already cleared.

Those are the payloads the previous review listed. None of them sets `Online` by itself.

The `else` branches do. A later result that is not `GetProp` still calls `announce_online` on success, on quota, and on any other device error (lines 581–582, 596–597, 601–607). The manager treats that `Online` like a successful sync and flushes `pending_seen` when the addresses match. Nothing records that the property read failed.

The automatic first command is `Command::sync()` and nothing else (`connect_and_serve`). An idle attacker who answers `get_prop` with an error or an empty array does not get `Online` and does not get `DeviceSeen`. The bypass needs another command already in the scheduler:

- The scheduler object lives for the whole device task. `connect_and_serve` drops the in-flight command when the socket dies. It does not clear `pending` or `immediate`.
- Brightness and color wait up to `min_slider_interval` (250 ms) before send. A command still waiting at disconnect is sent on the next connection after the sync result is consumed.
- `SetBulbName`, effects, and the sleep timer use `push_immediate`. Rename-to-bulb in `window.rs` (lines 773–781) does not call `device_online`.

`docs/SECURITY.md` line 25 says the new address is saved only after `get_prop` returns usable power or brightness. That sentence is true when no other command is queued. It is false when one is.

A failed sync also leaves the TCP session up. See FOLLOWUP-001.

### REVIEW-002 — per-light controls enqueued while unavailable

**Status: PARTIALLY RESOLVED.**

`send_power`, `send_brightness`, `send_tint`, `send_effect`, `send_stop_effect`, and `send_sleep` return immediately when `device.online()` is false (`window.rs` lines 403–487). `Connecting` and `Unavailable` both set `online` to false (`device_object.rs` lines 145–160). Group fan-out already required `receives_power`, which requires online, and still does.

The original impact — a toggle or slider move while the card is unavailable is written to the relocated socket — does not happen on those handlers. There is no GTK test that drives the handlers. The conclusion is from reading them.

The rest of the recommendation was not done.

- The scheduler is not drained when the session becomes online, so a command queued before the drop can still ride the next connection. That is the NEW-002 residual above.
- The card still updates optimistic power and brightness in `device_card.rs` before it calls the window. The window then drops the network command. The switch can show the new position with nothing sent.
- The controls stay sensitive. The security check is in the window methods, not in the widget.
- Saving a name onto the bulb is not gated.

### LUMEN-SEC-002 — remembered-device list can be filled

**Status: NOT RESOLVED.** Accepted residual, unchanged.

`MAX_TRACKED_DEVICES` is 64. `discovery_stops_at_the_device_cap` passed. There is still no expiry, bulk forget, or per-source rate limit. A LAN speaker who passes `validate_discovery` can still occupy the list. The corrective diff did not touch this.

### LUMEN-SEC-003 — relocate during backoff skipped the address policy

**Status: VERIFIED RESOLVED.** Preserved.

`try_relocate` still refuses addresses `allows_control` rejects, and `dispatch_waiting` uses it. `relocate_honors_control_policy_during_backoff` passed. The production sender in `ensure_device` also calls `allows_control` before `Relocate`. A rejected `Relocate` still returns false from `dispatch_waiting`, which stops the device task rather than ignoring the command. That sender does not emit a rejected address. The behavior is unchanged from the previous review's accepted resolution.

The comment `Returns false when the address is outside the LAN control policy.` is still attached to `summarize_command` (lines 248–249), which returns a `String`. The corrective report left it. It does not affect runtime behavior.

### LUMEN-SEC-004 — plaintext, unauthenticated LAN protocol

**Status: NOT RESOLVED.** Inherent.

Discovery and control are still UDP and TCP with no encryption and no client authentication. `docs/SECURITY.md` says so. The corrective edit tightens the sentence about when a relocated address is saved. It does not, and cannot, add a protocol the bulbs do not implement. A peer who completes a `get_prop` that includes power or brightness is accepted. That is the gate this remediation chose, and it is not authentication.

### LUMEN-SEC-005 — unsound `gettext-rs` 0.7.7

**Status: NOT RESOLVED.**

`Cargo.toml` still requires `gettext-rs` `0.7`. The lockfile still has 0.7.7. `init_locale` still calls `setlocale` once on the main thread before GTK (`src/main.rs` lines 34–35). This review's `cargo audit` still reports RUSTSEC-2026-0244, fixed in `>= 0.8.0`. No ignore was added. Leaving the upgrade for a manifest and MSRV decision matches the previous review. The warning is still real.

### LUMEN-SEC-006 — yanked `pin-project-lite`

**Status: VERIFIED RESOLVED.** Preserved.

`Cargo.lock` contains `pin-project-lite` 0.2.19, checksum `f120c8d5021b34abd2f2ffd7ee96687cbcd6c54a3e68d86b6169f4a5cd480ffe`. `cargo tree -i pin-project-lite` shows 0.2.19. `cargo audit` does not mention the crate. The corrective commit did not touch the lockfile.

### LUMEN-SEC-007 — unmaintained `zbus` crates

**Status: NOT RESOLVED.**

Locked versions are unchanged: `zbus_names` 4.3.5, `zvariant` 5.15.1, `zvariant_derive` 5.15.1, via `ashpd` 0.13.13 and `zbus` 5.19.0. The three advisories still say unmaintained, with no patched standalone release. No functional defect in Lumen was shown. Clearing them is still the `ashpd` 0.14 / `zbus` 6 migration, which raises the stated Rust minimum.

### LUMEN-SEC-008 — CI audit job, floating actions, privileged Flatpak

**Status: PARTIALLY RESOLVED.** Unchanged by the corrective commit.

`.github/workflows/ci.yml` still runs `cargo install cargo-audit --locked` and `cargo audit` on floating `actions/checkout@v5`, `dtolnay/rust-toolchain@stable`, and `flatpak/flatpak-github-actions/flatpak-builder@v6`. `cargo audit` exits 0 while the four warnings in section F are present, so the job is green on this lockfile. The Flatpak job still uses `--privileged`. The previous review's partial status stands.

### LUMEN-SEC-009 — discovery socket on every IPv4 interface

**Status: NOT RESOLVED.**

`bind_advert_socket` still binds `Ipv4Addr::UNSPECIFIED` and joins the multicast group on `INADDR_ANY` (`discovery.rs` lines 190–197). `validate_discovery` still drops a datagram whose source is not the `Location` address, not a LAN address, or not an allowed control port. Filtering happens after receive. The corrective diff did not change discovery.

### LUMEN-SEC-010 — user probe could target any UDP port

**Status: VERIFIED RESOLVED.** Preserved, and the tests ran this time.

`parse_probe_address` accepts a LAN IPv4 address only on UDP 1982 (`src/commands.rs` lines 23–40). In Toolbox, `probe_address_requires_the_yeelight_discovery_port`, `probe_address_rejects_empty_and_public`, and `probe_address_accepts_a_lan_ip_and_an_explicit_port` passed. The manager `Probe` arm still forwards any LAN address it is given, which the simulator tests use. The UI path Stage 1 identified stays closed.

### LUMEN-SEC-011 — saved names were not cleaned

**Status: VERIFIED RESOLVED.**

Custom names and group names still go through `clean_text` and the 64-scalar cap on save. The corrective commit trims the group name after that cleanup (`store.rs` lines 269–274), so a whitespace-only title is dropped. `custom_names_and_group_titles_are_cleaned_on_save` passed, including the whitespace-only group. `reopening_sanitizes_poisoned_custom_names` and `opening_a_poisoned_file_drops_disallowed_rows_and_the_extras` passed.

`DeviceStore::open` still sanitizes devices and still stores `file.groups` as read (lines 125–135). A hand-edited `devices.json` can still contain a group name that the save path would have cleaned. That is local-file integrity under the user account. It does not reopen the UI entry path. GTK labels still use `set_label`.

### LUMEN-SEC-012 — debug logs contained command bodies

**Status: PARTIALLY RESOLVED.** Unchanged.

`summarize_command` still keeps 96 characters of the encoded JSON. The default tracing filter in `main` is `info`. There is still no regression test. A short `set_name` can appear in a debug log when debug logging is turned on.

## D. Corrective implementation assessment

The corrective diff is small and matches the report's file list. Eight files, 199 lines added, 14 removed, all in `639ae3d`. No `Cargo.toml` or `Cargo.lock` change. No change under `crates/yeelight/src/discovery.rs`, `limits.rs`, or the security-regression file.

What was kept from the earlier remediation, and is still doing the job it claimed:

- `try_relocate` / `allows_control` on the backoff path (SEC-003)
- `pin-project-lite` 0.2.19 (SEC-006)
- `parse_probe_address` limited to UDP 1982 (SEC-010)
- `clean_text` on custom names and group names at save time (SEC-011)
- 96-character command summaries (SEC-012, partial by design of that pass)
- the CI `cargo audit` job (SEC-008, partial)
- `security_regressions.rs` pinning LAN policy, discovery rejection, and the 64-device / 8 KiB constants

What replaced the defective SEC-001 behavior:

- The same-address arm no longer returns true while `pending_seen` is set. That was the bypass.
- `hold_address` is true on adopt and after relocate, which removes the connecting-window redirect.
- `pending_seen` is cleared on `Unavailable` and taken on `Online` only when the locations match.
- `announce_online` for the sync command requires parsed power or brightness.

What was not replaced cleanly:

- Non-sync results still mean "this socket is the light." That reopens persistence if any command is queued. See NEW-002.
- A sync that fails does not transition to `Unavailable`, so the new hold pins the unverified address. See FOLLOWUP-001.
- The recommended scheduler flush was not implemented.
- The doc comment on `summarize_command` was left on the wrong function.

The group-name trim is a small, justified addition. The store test already expected a whitespace-only group to be dropped; the implementation now does that. The `expected` local in the custom-name assertion is a lifetime fix for a temporary, in the same test, and that test passed.

No unrelated feature work showed up in `639ae3d`. The earlier branch commits still contain the Stage 1–3 reports, the independent review, and the original hardening. Those were already on the branch before this pass. They were not rewritten.

Valid behavior that should stay:

- Connecting to the new address in order to run `get_prop` is the right layer. Refusing to connect would make the sync gate impossible.
- Accepting a `get_prop` that actually carries power or brightness is as strong a gate as this protocol supports. Rejecting that response would break real bulbs. The simulator returns those properties, and the relocate session test completes against it.
- Keeping the first sighting of a new id eligible for `DeviceSeen` matches the previous review's own remediation note.

The result is simpler than the code it replaced, except for the split between "sync result" and "any other result." That split is the part that should be one flag: the session is established only after the property read, and a failed read ends the attempt.

## E. Newly discovered findings

| Finding ID | Severity | Confidence | Affected component | Recommended action |
| --- | --- | --- | --- | --- |
| FOLLOWUP-001 | Low | High | `connection.rs` `handle_line`; `manager.rs` hold | On a sync result that does not establish the session, end the attempt as `Unavailable` and clear the hold |
| FOLLOWUP-002 | Low | High | `connection.rs` notifications; `window.rs` `StateChanged` | Ignore property notifications until the session has completed the sync gate |

### FOLLOWUP-001 — a failed sync holds the unverified address

**Severity:** Low. **Confidence:** High.

**Location:** `crates/yeelight/src/connection.rs` `handle_line` (sync arm that does not call `announce_online`, then `LineEffect::Continue`); `connect_and_serve` timeout only while a command is in flight (lines 377–383); `crates/yeelight/src/manager.rs` relocate arm sets `hold_address = true` before the attempt finishes (line 399). `DeviceCommand::Retry` during `connect_and_serve` is `CommandEffect::Continue` and does not drop the socket.

**What happens:**

1. The real session is `Unavailable`, so the hold is clear.
2. One discovery message with the victim id and the attacker's `Location` passes `validate_discovery`. The manager points the device task at that address, sets `hold_address`, and stores `pending_seen`.
3. The attacker accepts TCP and returns `{"id":1,"error":{"code":-1,"message":"no"}}`, or `{"id":1,"result":[]}`, or a result row with no power and no brightness.
4. Lumen does not emit `Online` and does not emit `DeviceSeen`. `devices.json` keeps the previous address.
5. `inflight` is cleared, so the command timeout no longer applies. The read loop waits on the socket. The advertised state stays `Connecting`.
6. Further advertisements for the real bulb are ignored because `hold_address` is true.
7. `Scan` sends `Retry`, which does not reconnect.

The peer can hold that socket open for the life of the process. Restart reads the old address back, because it was never saved, and connects there again if the real bulb answers. Forget also drops the task. Until one of those, the card cannot follow the real light.

**Impact:** Availability of control for that id for the session. No host compromise, no write of the attacker's address, no `Online` flag. This is the interaction of the restored hold (NEW-001) with a sync failure that stays in `Connecting` (the option the previous review allowed). Leaving the session in `Connecting` without a deadline turns the hold into a lock.

**Remediation:** If the sync `get_prop` returns an error, a quota error, or a result that fails `sync_establishes_session`, return `ServeEnd::Lost` so the manager observes `Unavailable`, clears `pending_seen`, and clears the hold. Do not apply a 3600-second idle wait to a session that has not synced.

**Tests:** A loopback peer that accepts TCP and writes an error line, and one that writes `{"id":1,"result":[]}`. Assert the next connection state is `Unavailable`, `hold` no longer suppresses a third address, and no `DeviceSeen` carries the attacker location. Assert that a following advertisement from the original simulator is eligible again.

### FOLLOWUP-002 — notifications update the card before sync

**Severity:** Low. **Confidence:** High.

**Location:** `connection.rs` `Incoming::Notification` sends `DeviceEvent::State` with no online check (lines 555–557). `window.rs` `StateChanged` calls `apply_state` for any current card (lines 671–674).

**What happens:** After FOLLOWUP-001's relocate, the unverified peer can send a Yeelight notification. The card's displayed power, brightness, and name update. `DeviceSeen` is not emitted, so the stored address stays the old one, and `online` stays false, so the gated command helpers still drop user commands.

This path existed before the corrective commit. It matters more now because a peer can sit in `Connecting` indefinitely instead of being marked online or dropped. The displayed light and the saved endpoint can disagree for the whole session.

**Impact:** Integrity of the on-screen state for a light the user already tracks. Commands from the gated handlers are not sent. A speaker who can already spoof the current bulb's source address can push discovery fields too; this finding is the unverified *new* socket, which is the case the sync gate is supposed to cover.

**Remediation:** Drop `DeviceEvent::State` from notifications until `announce_online` has run for a successful sync on this connection. Discovery-driven `StateChanged` for an id with `pending_seen` is already suppressed, because `ensure_device` returns false.

**Tests:** Peer sends a notification with `power: on` before any successful `get_prop`. Assert the backend does not emit `StateChanged` for that notification, does not emit `DeviceSeen`, and does not emit `Online`.

## F. Dependency security assessment

`cargo audit` 0.23.0, exit 0. Database `7720381ba9643c278c87f0a39c94c5e129d1522d`, same commit as the 2026-12-04 record and the previous independent review. 174 crate dependencies. The tool's line `4 allowed warnings found` means the warnings did not fail the process. There is no audit ignore file.

| Advisory | Crate | Locked | Class | Chain | This review |
| --- | --- | --- | --- | --- | --- |
| RUSTSEC-2026-0244 | `gettext-rs` 0.7.7 | direct, `^0.7` | unsound | `lumen` → `gettext-rs` | Open. `setlocale` once at startup. |
| RUSTSEC-2026-0371 | `zbus_names` 4.3.5 | transitive | unmaintained | `lumen` → `ashpd` 0.13.13 → `zbus` 5.19.0 | Open |
| RUSTSEC-2026-0370 | `zvariant` 5.15.1 | transitive | unmaintained | same `zbus` | Open |
| RUSTSEC-2026-0372 | `zvariant_derive` 5.15.1 | transitive proc-macro | unmaintained | `zvariant` | Open |
| (yanked, no id in this scan) | `pin-project-lite` 0.2.19 | transitive | previously yanked at 0.2.17 | tokio, futures, tracing, glib, `zbus` | Cleared |

The corrective commit did not add, remove, or suppress a dependency. `cargo update -p gettext-rs` still cannot reach 0.8 while the requirement is `^0.7`. `ashpd` 0.13 still cannot select `zbus` 6. A clean exit code is not a clean bill: the new CI job is green on this same output.

No vulnerability-class advisory was reported. The unsound `setlocale` call remains the one warning with a patched crate available. The three `zbus` warnings state no defect.

## G. Yeelight protocol security assessment

### Inherited limitations

Yeelight LAN control, as implemented and as described in `docs/SECURITY.md`, is plaintext UDP discovery and plaintext TCP control. A device id is a string the speaker chooses. Lumen cannot add mutual authentication or confidentiality that a stock bulb will enforce. Keeping the bulbs on a network the operator trusts, and not forwarding UDP 1982 or TCP 55443, is the control that keeps strangers off the devices. SEC-004 stays an accepted inherited risk.

`validate_discovery` compares the datagram source to the `Location` address. An on-LAN attacker who can spoof that source still passes. The document says so. A peer at the claimed address who answers `get_prop` with power or brightness will be stored. That is the application gate, not proof the speaker is the bulb the user bought.

### Controls that the current tree actually enforces

- Discovery is copied into a 2048-byte buffer. Non-UTF-8 input, search requests, non-IPv4 sources, location/source mismatches, non-LAN addresses, and disallowed control ports are dropped.
- `allows_control` allows loopback on any port and other private or link-local IPv4 addresses only on TCP 55443. Public IPv4 and all IPv6 are refused. Connect, in-session relocate, and backoff relocate all check it.
- TCP reads go through `read_limited_line` with an 8 KiB cap. Malformed JSON is an error result, not a panic (`malformed_json_is_an_error_not_a_panic` passed).
- Command ids are matched to the in-flight command. A mismatched id does not clear the slot.
- Command encoding uses `serde_json`.
- At most 64 tracked devices. Ids and names are length-capped and stripped of control characters.
- Connect timeout default 3 seconds, command timeout default 5 seconds, with backoff, and a scheduler rate cap. The command timeout does not cover a sync that already completed with a non-establishing result (FOLLOWUP-001).
- No listening TCP control port. Music mode is not implemented.
- A relocated address is not passed to `remember_seen` until `Online`, and the sync result itself must carry power or brightness before that `Online` (subject to the non-sync exception in NEW-002).
- The UI probe parser accepts only LAN IPv4 on UDP 1982.
- Flatpak requests `--share=network`, Wayland, IPC, fallback X11, and `dri`. It does not request the home directory. The sandbox cannot express "LAN only." That network share is required for discovery.

### Application-level gaps that remain

- FOLLOWUP-001 and FOLLOWUP-002: a sync failure holds the new socket, and notifications still paint the card.
- NEW-002: a queued non-sync success still flushes the deferred address.
- REVIEW-002: the named card actions are dropped while offline; rename-to-bulb and already-queued scheduler entries are not.
- SEC-002: the 64-slot list is still a persistence ceiling, not an expiry policy.
- SEC-009: the advert socket is on every IPv4 interface.
- Same-address advertisements for a session that is already online still refresh UI state from discovery, because `hold_address` is consulted only when the address changes. A speaker who can spoof the bulb's current source can push name and power into the card without the TCP channel. That is the documented spoofing residual. It is separate from saving a new address.
- `devices.json` is names and LAN addresses, not credentials, written under the XDG config directory.

### Outside the application

Network isolation, client isolation, or a separate SSID limits who can spoof discovery. Lumen cannot enforce that. A cryptographic device identity would be a protocol change.

## H. Testing and validation results

| Check | Result | Evidence |
| --- | --- | --- |
| Unit tests (`yeelight`) | PASS | `cargo test -p yeelight -p yeelight-sim --offline -- --test-threads=8`. 38 passed, including `sync_establishes_session_requires_power_or_brightness` and `relocate_honors_control_policy_during_backoff`. |
| Integration tests (session) | PASS | Same command. 10 passed, including `live_session_ignores_a_second_address_until_it_fails`. |
| Regression tests | PASS | Same command. 3 passed in `security_regressions.rs`. They pin discovery validation and the LAN constants. They do not exercise relocate deferral. |
| `yeelight-sim` unit tests | PASS | 0 tests. The simulator is the session harness. |
| App tests (`lumen`) | FAIL | Toolbox `yeelight-dev`, `cargo test -p lumen -- --test-threads=1`. 26 passed, 1 failed. `status_describes_power_effects_and_failures` panics in `gtk::init` with `Attempted to initialize GTK from two different threads.` `bulb_name_from_state_respects_the_protocol_text_cap` passed and is the other caller of `init()`. Store cleanup tests and the three `parse_probe_address` tests passed. `./scripts/lumen test` exited 101; its wrapper then printed `Tests failed before any result was reported` because it stops parsing at `failures:` and never reads the `test result:` line. The cargo line inside that run was the same 26/1 split. |
| Build (`yeelight`, `yeelight-sim`) | PASS | The host test and clippy compiles. |
| Build (`lumen`) | PASS | Toolbox compiled `lumen` v0.4.2 and ran the test binary. The failure is a test panic, not a compile error. |
| Clippy (`yeelight`, `yeelight-sim`, `-D warnings`) | PASS | Host, exit 0. |
| Clippy (`lumen`, `-D warnings`) | FAIL | Toolbox, exit 101. `type_complexity` in `color_popover.rs`, `too_many_arguments` in `device_card.rs`, `redundant_closure` in `group_card.rs`, and two `field_reassign_with_default` hits in the name-cap test in `device_object.rs`. The widget files are unchanged versus `main`. The name-cap test was added earlier on this branch, not in `639ae3d`. CI clippy is only `yeelight` and `yeelight-sim`. |
| `cargo fmt --all --check` | PASS | Exit 0. |
| Cargo Audit | PASS (exit 0, warnings remain) | Four warnings listed in section F. No yanked `pin-project-lite`. No vulnerability errors. DB `7720381ba`. |
| Flatpak build | NOT RUN | Manifest was not re-tested. CI still uses `--privileged`. |
| Error-line and empty-result session tests | NOT RUN | No such test exists. This review did not add one. FOLLOWUP-001 and the NEW-002 idle path are from reading `handle_line`. |
| Two-location-before-first-online test | NOT RUN | No such test exists. NEW-001 is from the `hold_address: true` assignment on insert. |

The GTK failure is not a regression of `639ae3d`. `git diff ebe0e1e HEAD -- src/model/device_object.rs` is empty. The second `gtk::init()` test was added earlier on this branch relative to `main`, which had only `status_describes_power_effects_and_failures`. Two tests that each call `gtk::init()` cannot both succeed when libtest runs them on different threads. The corrective report named the other test; which one loses depends on order. Serially, the second one loses. The panic is before any assertion. It is not evidence about relocate, names, or probe parsing.

Passing `live_session_ignores_a_second_address_until_it_fails` shows that a real simulator sync still produces `Online` and a later `DeviceSeen`, and that the first event after the two probes was not `DeviceSeen` on this run. It does not show that no `DeviceSeen` occurred before `Online`.

## I. Outstanding actions

Ordered by what still affects the relocate gate, then by items the corrective pass correctly left open.

1. **NEW-002 residual / LUMEN-SEC-001.** A non-sync success still emits `Online` and flushes `pending_seen`. Set a session-established flag only inside the sync arm that passes `sync_establishes_session`. Do not call `announce_online` from the other arms until that flag is set. Clear the scheduler when an attempt ends without that flag. Gate `SetBulbName` the same way as `send_power`. Files: `connection.rs`, `scheduler.rs`, `window.rs`. Validation: a session that queues `SetBright` or `SetName`, relocates, receives an error for `get_prop`, then receives `{"id":2,"result":["ok"]}` for the queued command. Assert no `Online` and no `DeviceSeen`.

2. **FOLLOWUP-001.** A sync that does not establish the session must end as `Unavailable` so the hold drops. Files: `connection.rs`, `manager.rs`. Validation: error line and empty result, then an advertisement of the original address, and assert the manager will accept that address again. Assert `Scan` is not required for recovery and that restart is not the only recovery.

3. **FOLLOWUP-002.** Ignore TCP notifications until the sync gate has passed. Validation: notification before a good `get_prop` does not change card state and does not persist.

4. **Tests that fail on the old bypass.** Change `live_session_ignores_a_second_address_until_it_fails` so every event until `Online` is asserted not to be `DeviceSeen`, instead of discarding those events. Add the two-location-before-first-`Online` case for NEW-001. The predicate unit test can stay; it does not replace a peer that writes JSON.

5. **GTK suite.** Run the two `device_object` tests under one `gtk::init()` on the process main thread, or split them out of the default parallel binary. Until that lands, `cargo test -p lumen` and the app CI job fail. This is independent of the relocate logic. Store and probe tests already pass beside the panic.

6. **LUMEN-SEC-005.** Move to `gettext-rs` 0.8 or 0.9, mark `setlocale` `unsafe` under that crate's conditions, rebuild, and re-run `cargo audit`. Do not add an ignore to silence RUSTSEC-2026-0244.

7. **LUMEN-SEC-008.** Pin action SHAs. Decide explicitly whether the four remaining warnings fail the audit job after SEC-005 and SEC-007 are handled. The job's current exit code treats them as success.

8. **Lower urgency, unchanged.** SEC-002 expiry or bulk removal. SEC-007 `ashpd` 0.14 with the Rust minimum the dependency plan already describes. SEC-009 interface-scoped discovery bind, after multi-homed testing. SEC-012 shorter debug summaries. SEC-011: run stored groups through `sanitize_group` on open. Move the `try_relocate` comment off `summarize_command`.

SEC-004 needs no protocol patch. After items 1 and 2, adjust `docs/SECURITY.md` so it describes a failed sync as a dropped attempt, and so it does not say the address is saved only after a property read if any other command can still flush it.

## J. Final verdict and merge readiness

**APPROVED WITH CONDITIONS.**

The corrective commit fixes the defect that made the previous review refuse the branch. A second discovery packet for an unverified location no longer saves that location. The connecting window holds the adopted address again. The sync error and the empty `get_prop` result no longer mark the peer online on their own. The card actions named in REVIEW-002 no longer enqueue while the device is offline. The earlier hardening is intact, dependencies were not papered over, and `main` is still `2c6d40b`.

The conditions are the two holes that the new gate does not actually close: a queued command can still promote the peer (NEW-002), and a failed sync can sit on the unverified socket until the process ends (FOLLOWUP-001), painting the card from notifications the whole time (FOLLOWUP-002). Both are low severity on a network the protocol already treats as trusted. Both are concrete, local, and worth a short follow-up before the security note is treated as exact. They are not the unconditional two-datagram takeover the last review demonstrated.

**Merge readiness: READY FOR FURTHER DEVELOPER REVIEW.**

The branch is a coherent delta a human can review, and the protocol tests that protect the relocate path pass. Reviewers should read `ensure_device` and `handle_line` against section C, not against the corrective report's test list. Merging is a separate step. The app test job will fail on the GTK init collision until item 5 is fixed, and items 1 and 2 should be fixed or explicitly accepted before a release that documents the sync gate as complete. CI, human review, and a release decision are not implied by this verdict.

## K. Limitations

- No test in the tree feeds a hostile `get_prop` body through `handle_line` or the session harness. FOLLOWUP-001 and the idle half of NEW-002 are source conclusions. The simulator always returns property strings for `get_prop`, so the passing relocate test never takes the failure arm.
- `wait_for` hides events. This review did not add instrumentation and did not re-run the session test under a modified harness.
- `cargo test -p lumen` did not execute `status_describes_power_effects_and_failures` past `gtk::init`. The assertions in that test were not run. The other 26 tests in the binary did run.
- Host clippy and host tests used the sandbox cargo target. Toolbox tests and lumen clippy used `$HOME/Code/workspaces/Lumen/cargo/toolbox`. Both compiled the current tree.
- Flatpak was not built. No live bulb and no LAN scan. Discovery spoofing was not replayed on a real network.
- `cargo audit` did not download a newer advisory database than `7720381ba`. A later database could add or withdraw advisories. This scan did not find a vulnerability-class advisory in the 1617 it loaded.
- GitHub Actions for this branch were not consulted. The branch has no upstream, so there is no remote CI run to compare.
- The Stage 1 plan file under `.cursor/plans/` was not required for this pass. The committed audit and the independent review agree on the finding ids, and those ids are the checklist above.
- `lumen-2026-12-03` was not re-opened. Its controls (message cap, device cap, `allows_control`, source/location check, name cleanup) were confirmed still present, not re-tested as a separate audit.
