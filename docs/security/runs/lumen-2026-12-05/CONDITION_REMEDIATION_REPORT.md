# Condition remediation — run `lumen-2026-12-05`

Corrective implementation for the conditions in [FOLLOW_UP_VERIFICATION.md](FOLLOW_UP_VERIFICATION.md). Earlier reports in this directory were not modified.

This document records what was changed and which checks were run. It is not an independent verification and it is not a merge approval.

| Field | Value |
| --- | --- |
| Branch | `security-regression-tests` (not `main`) |
| `main` | `2c6d40b` (`Release Lumen 0.4.2.`), unchanged |
| HEAD before these edits | `15fe42f` (`Record the follow-up verification of security run lumen-2026-12-05.`) |
| Working tree | Uncommitted. Not pushed. |

## Executive summary

The follow-up review left three conditions. A command that was not the property read could still emit `Online`, and that `Online` flushed a deferred address. A failed `get_prop` left the socket open, so the unverified peer kept the id and could still push notifications. The relocate session test discarded events while it waited, so a `DeviceSeen` before `Online` could pass unnoticed.

The session now treats address verification and connectivity as different events. `DeviceEvent::Synchronized` is emitted only after `get_prop` returns power or brightness, and only that event may flush `pending_seen`. `ConnectionState::Online` still means the session may carry commands, and it no longer adopts an address. Until that property read succeeds, the scheduler does not send queued commands, notifications are not applied, and any other result closes the socket with `UnavailableReason::SyncFailed`. A later advertisement can move the light without restarting the process. Saving a name onto the bulb uses the same online check as the other card actions.

Protocol tests, including the new event-order cases, passed. `cargo clippy -p yeelight -p yeelight-sim --all-targets -- -D warnings` passed. `cargo fmt --all --check` passed. `status_describes_power_effects_and_failures` passes by itself and fails when the other GTK test has already called `gtk::init()` on a different thread. That collision is outside this change.

## Condition A: Connectivity and address trust

### Root cause

`handle_line` called `announce_online` for any successful command that was not the sync read, and for errors on those commands. The manager treated every `Online` as permission to take `pending_seen` and emit `DeviceSeen`. A brightness or rename result could therefore save a relocated address after `get_prop` had failed. Rename-to-bulb in the window was also not covered by the online guard added for the other controls.

### Previous behavior

The sync result itself had to carry power or brightness before that one result marked the peer online. The socket stayed in the command loop afterwards. The next scheduler result was allowed to mark it online, and the manager then persisted the deferred advertisement.

### Corrective implementation

- `DeviceEvent::Synchronized(SocketAddr)` means this socket's `get_prop` returned power or brightness. The manager sets `verified` to that address and emits `DeviceSeen` only when `pending_seen.location` is that same address. `Online` sets `hold_address` and does not flush `pending_seen`.
- Before `synced` is true, user commands stay in the scheduler. `connect_and_serve` does not poll it.
- A result that arrives before verification, and does not establish the session, returns `SyncRejected`. The scheduler is cleared so that queued command cannot be answered by the unverified peer or replayed as if it had been.
- After verification, ordinary command success and failure still call `announce_online`. That updates connectivity only. It cannot adopt an address.
- `Window::rename` sends `SetBulbName` only when `device_online` is true, matching power, brightness, color, effect, and sleep.
- A same-address advertisement is published only when that address is already `verified` and no sync is pending. An unverified repeat refreshes `pending_seen` and returns false. A different address is still ignored while `hold_address` is set, and it may replace the pending advertisement once the attempt has ended.

### Files

- `crates/yeelight/src/connection.rs`
- `crates/yeelight/src/manager.rs`
- `crates/yeelight/src/scheduler.rs` (`Scheduler::clear`)
- `src/widgets/window.rs`

### Regression tests

- `queued_command_and_rename_cannot_adopt_a_rejected_sync` queues `SetBrightness` and `SetBulbName`, points the session at a simulator whose `get_prop` returns an error, and records every event until `SyncFailed`. There is no `DeviceSeen`, no `Online`, and no `StateChanged`. The simulator's applied-command count stays 0 and its name stays `Spoof`.
- `live_session_ignores_a_second_address_until_it_fails` still requires a real property read before the relocated `DeviceSeen`. The read is delayed by the simulator so both advertisements are observed first.

### Validation

`cargo test -p yeelight -p yeelight-sim --offline` passed, including both tests above (12 session tests, 38 library tests, 3 security regressions).

## Condition B: Failed synchronization lifecycle

### Root cause

A `get_prop` error, an empty result, or a result without power and brightness cleared the in-flight command and left the TCP loop running. `hold_address` had already been set by the relocate, and nothing emitted `Unavailable`, so later notifications were still parsed and the real bulb could not take the id back until the process restarted.

### Previous behavior

The card stayed on `Connecting`. The peer could hold the socket open. Property notifications were forwarded as `StateChanged` whether or not the session had been verified.

### Corrective implementation

- `LineEffect::SyncRejected` clears the scheduler and returns `ServeEnd::Lost(UnavailableReason::SyncFailed)`. Dropping `connect_and_serve` drops the socket.
- The manager clears `hold_address` on every `Unavailable`. It does not clear `verified`, and it does not flush `pending_seen`.
- With the hold clear, a different advertisement may `Relocate` during backoff. `Relocate` wakes the wait immediately, so recovery does not wait for the 30 second test backoff and does not require a process restart.
- Notifications are forwarded only after `synced` is true. A notification written ahead of the failing `get_prop` is ignored, and the socket then closes, so later notifications from that session are not read.
- The card text for `SyncFailed` is "The light did not confirm its state."

A peer that later completes `get_prop` with power or brightness is still accepted. That remains the protocol limit: the read is not authentication.

### Files

- `crates/yeelight/src/connection.rs`
- `crates/yeelight/src/manager.rs`
- `crates/yeelight-sim/src/lib.rs` (`SyncReply`: properties, error, empty result, notification-then-error)
- `src/model/device_object.rs`
- `docs/SECURITY.md` (the relocate sentence now says a command, a rename, or a notification does not replace the property read, and a failed read closes the socket)

### Regression tests

- `queued_command_and_rename_cannot_adopt_a_rejected_sync` checks the failed session, then probes a third simulator with the same id. The recovered `DeviceSeen` uses that simulator's port, not the rejected peer's, and a brightness command after `Online` is applied only there.
- `empty_sync_and_notification_do_not_update_the_card` runs the same rejection check for an empty `result` array and for a notification followed by an error. A short settled drain after `SyncFailed` must not contain `DeviceSeen` or `StateChanged`.

### Validation

Those two tests passed in the yeelight suite above. Existing reconnect coverage (`discovers_controls_and_reconnects`, quota stuck, live relocate onto a simulator that returns real properties) also passed.

## Condition C: Event ordering tests

### Previous weakness

`wait_for` returns the first matching event and drops the rest. `live_session_ignores_a_second_address_until_it_fails` sent a second probe, asserted that the first following event was not `DeviceSeen`, then waited for `Online`. A `DeviceSeen` between those two points was discarded. The legitimate order is now state, then `DeviceSeen`, then `Online`, so a waiter that skips ahead to `Online` would also hide the adoption event.

### New capture

- `collect_until` appends every event until the predicate matches, and the matching event stays in the vector.
- `collect_settled` appends events until the channel is quiet or a deadline passes. It does not drop any of them.
- `premature_device_seen` is true when a `DeviceSeen` appears before any `StateChanged` that carries power or brightness. Discovery admission emits `DeviceSeen` first. A verified sync emits the property state first.

`wait_for` remains for older tests that only need one event. The relocate, rejection, and recovery paths do not use it for the sequence under test.

### Expected order

While the relocated simulator is delaying `get_prop` (350 ms), both probes are sent and the settled batch must contain no `DeviceSeen`. After the delayed read, the following batch must not have a premature `DeviceSeen`, and the `DeviceSeen` that is present must use the second simulator's id, name, and port. `Online` is in that same batch, after the property state.

### Execution

`live_session_ignores_a_second_address_until_it_fails`, `queued_command_and_rename_cannot_adopt_a_rejected_sync`, and `empty_sync_and_notification_do_not_update_the_card` passed. `docs/TESTING.md` now points at this event-order coverage.

## Preserved improvements

- `ensure_device` still returns false while a relocate is waiting on `pending_seen`, including a second advertisement of the same unverified address.
- `hold_address` is still set when a location is adopted and while the session is online, and it is cleared on `Unavailable`. A different advertisement cannot move an online light.
- An error line or an empty `get_prop` still does not by itself mark the peer online. It now also closes the socket.
- Power, brightness, tint, effect, and sleep still return before they reach the backend when the card is offline. Rename-to-bulb now does the same.
- `try_relocate` / `allows_control`, the UDP 1982 probe parser, save-path name cleanup, the 8 KiB read cap, the 64-device cap, `pin-project-lite` 0.2.19, and the CI audit job were not changed.
- The first sighting of a new id is still eligible for `DeviceSeen` before its first sync. The follow-up review asked to keep that behavior and to defer only an address adopted after a failed session.
- No dependency was added or bumped.

## Outstanding issues

- `status_describes_power_effects_and_failures` passes when it is the only `lumen` test (`cargo test -p lumen status_describes_power_effects_and_failures -- --test-threads=1`, Toolbox `yeelight-dev`, 1 passed). The full binary with `--test-threads=1` fails that test with `Attempted to initialize GTK from two different threads` after `bulb_name_from_state_respects_the_protocol_text_cap` has called `gtk::init()`. The panic is in GTK, before the status assertions. The new `SyncFailed` arm is not what fails. This collision was already present before these edits. It was not changed here.
- `cargo clippy -p lumen --all-targets -- -D warnings` still fails on `type_complexity` in `color_popover.rs`, `too_many_arguments` in `device_card.rs`, `redundant_closure` in `group_card.rs`, and `field_reassign_with_default` in the existing name-cap test. None of those lines are in this diff. CI clippy does not run the `lumen` crate. `cargo clippy -p yeelight -p yeelight-sim --all-targets --offline -- -D warnings` passed.
- A queued command is dropped when sync is rejected. After recovery the user sends it again. That is deliberate: the command must not be answered by the unverified socket.
- A peer that returns power or brightness from `get_prop` is still stored. Yeelight LAN control does not authenticate that response.
- SEC-002, SEC-005, SEC-007, SEC-008, SEC-009, and SEC-012 remain as the follow-up review left them. This pass did not reopen them.
- The comment `Returns false when the address is outside the LAN control policy.` is still attached to `summarize_command`. It does not affect behavior.

## Git and validation summary

Branch `security-regression-tests`. `main` is `2c6d40b`. These edits are uncommitted on top of `15fe42f`.

| Check | Result |
| --- | --- |
| `cargo test -p yeelight -p yeelight-sim --offline` | PASS. 38 library, 3 security regressions, 12 session (10 previous + 2 new), 0 simulator unit tests. |
| `cargo clippy -p yeelight -p yeelight-sim --all-targets --offline -- -D warnings` | PASS |
| `cargo fmt --all --check` | PASS |
| `cargo test -p lumen -- --test-threads=1` (Toolbox `yeelight-dev`) | FAIL. 26 passed, 1 failed: GTK init on the second device-object test. |
| `cargo test -p lumen status_describes_power_effects_and_failures -- --test-threads=1` (Toolbox) | PASS. 1 passed, 26 filtered out. |
| `cargo clippy -p lumen --all-targets -- -D warnings` (Toolbox) | FAIL on the pre-existing lints listed above. No new lint in the files this pass edited. |
| Flatpak / live bulb | NOT RUN |

### Files touched

- `crates/yeelight/src/connection.rs`
- `crates/yeelight/src/manager.rs`
- `crates/yeelight/src/scheduler.rs`
- `crates/yeelight/tests/session.rs`
- `crates/yeelight-sim/src/lib.rs`
- `src/widgets/window.rs`
- `src/model/device_object.rs`
- `docs/SECURITY.md`
- `docs/TESTING.md`
- `docs/security/runs/lumen-2026-12-05/CONDITION_REMEDIATION_REPORT.md` (this file)

The tree is ready for another independent verification. That verification has not been done here.
