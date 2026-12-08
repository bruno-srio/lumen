# Stage 2 remediation report

Run: `lumen-2026-12-03`

Source assessment: [SECURITY_AUDIT.md](SECURITY_AUDIT.md), copied from `.cursor/plans/lumen_security_assessment_973a26da.plan.md`. That plan file was not modified.

## Executive summary

Five findings were reviewed. All five were confirmed in the current code and fixed. None were false positives or already resolved.

| Result | Count |
| --- | --- |
| Reviewed | 5 |
| Confirmed and fixed | 5 |
| False positive | 0 |
| Already resolved | 0 |
| Left unfixed | 0 |

No critical or high findings were in the assessment. The fixes add limits on LAN input. They do not add accounts or encryption, and they do not stop a peer that is already on the LAN from talking to a bulb directly.

Behavior that changed for a normal household:

- A light on a private address is contacted only on TCP port 55443. Loopback may still use any port, so the simulator keeps working.
- A light that is currently connected is not moved when another announcement reuses its id. The new address is used after the current connection fails, which is how a DHCP address change is picked up.
- At most 64 lights are remembered. A longer `devices.json` is trimmed on startup. Rows whose address is not an allowed control endpoint are dropped.

## LUMEN-01 — Control connection reads an unbounded line

**Original severity and confidence:** Medium, high.

**Validation result:** CONFIRMED.

**Root cause:** `connect_and_serve` used `read_line`, which appends until a newline. After the sync command, an idle session waits up to an hour and that wait does not close the socket. A peer that completed the TCP handshake could grow the buffer without a newline. The same pattern was in `transact` and in the simulator.

**Changes implemented:**

- `read_limited_line` in [crates/yeelight/src/protocol.rs](../../../../crates/yeelight/src/protocol.rs) stops at 8 KB (`MAX_MESSAGE_BYTES`) and returns `LineRead::TooLong` without copying the rest of the stream into the line buffer.
- The control session and `transact` close the connection on that result and do not log the bytes.
- `LineBuffer::push` rejects an overlong chunk the same way.
- The simulator uses the same reader and drops the client connection.

**Regression tests:**

- `protocol::tests::limited_line_stops_before_reading_a_megabyte` feeds a 1 MB buffer with no newline and checks that the reader stops well below 64 KB and below the payload length.
- `protocol::tests::limited_line_returns_a_normal_result` still parses `{"id":1,"result":["ok"]}`.
- `protocol::tests::line_buffer_rejects_an_overlong_message`.

**Result:** `cargo test -p yeelight -p yeelight-sim --all-targets` passed, including these tests.

**Remaining concerns:** The socket is closed, so the unread tail is discarded with the connection. A peer can still reconnect and try again. Each attempt is capped.

## LUMEN-02 — Each discovery id becomes a device, a connection, and a saved record

**Original severity and confidence:** Medium, high.

**Validation result:** CONFIRMED.

**Root cause:** `ensure_device` inserted every new id, `DeviceStore::remember_seen` appended every new id, and startup `Track` reconnected to every saved row. Ids and text fields were bounded only by the 2048-byte UDP datagram, and the number of ids was not bounded at all.

**Changes implemented:**

- `MAX_TRACKED_DEVICES` is 64 in [crates/yeelight/src/limits.rs](../../../../crates/yeelight/src/limits.rs). New ids past that are not tracked and are not emitted as `DeviceSeen`, so the UI does not add a card or save them.
- Ids longer than 64 characters, or ids that contain control characters, are rejected. Names, models, firmware strings, and support tokens are truncated and stripped of control characters before they are parsed or saved.
- `DeviceStore::open` drops disallowed addresses, drops duplicate or illegal ids, keeps at most 64 devices, and rewrites the file when that changes the list.
- `remember_seen` applies the same rules.

The assessment also suggested a "forget unreachable devices" action. Trimming the file on open removes an already oversized list, so a separate bulk action was not added. Forgetting one light is unchanged.

**Regression tests:**

- `discovery_stops_at_the_device_cap` sends more advertisements than the cap and observes exactly 64 `DeviceSeen` events.
- `remember_seen_caps_the_list_and_rejects_other_ports` checks the saved list, the text cap, and that `10.0.0.5:80` is not stored.
- `opening_a_poisoned_file_drops_disallowed_rows_and_the_extras` loads 80 private-address rows plus one disallowed port, then reloads the rewritten file at 64 rows.

**Result:** Protocol session tests passed. `cargo test -p lumen` in the `yeelight-dev` toolbox passed, including the store tests (23 tests).

**Remaining concerns:** A LAN peer can still occupy all 64 slots with distinct ids. Further real lights are ignored until the user forgets some entries. That is the cap working, not an unlimited flood.

## LUMEN-03 — A known device is moved to a new address with no continuity check

**Original severity and confidence:** Medium, high.

**Validation result:** CONFIRMED.

**Root cause:** `ensure_device` treated a matching id as proof that the endpoint had changed and sent `Relocate` immediately. The id is chosen by the sender.

**Changes implemented:** Each tracked device holds its current address while the control session is up (`hold_address`). An advertisement with a different address is ignored, and it is not written through as `DeviceSeen`, so the saved address does not change either. `hold_address` is cleared when the session reports `Unavailable`. A later advertisement may then move the device. That is the path a bulb uses after its address changes and the old connection has died.

The assessment allowed either this behavior or a confirmation dialog. The dialog was not added. A prompt on every DHCP change would block the existing reconnect flow, and the automatic rule matches the suggested regression test.

**Regression tests:** `live_session_ignores_a_second_address_until_it_fails` connects to a simulator, probes a second simulator with the same id, and checks that brightness commands still reach the first one. After the first simulator stops accepting connections, a new probe moves control to the second simulator.

**Result:** Passed in the protocol session suite.

**Remaining concerns:** During the outage, before the new session is online, a LAN announcement can still claim the id. That is the window the assessment accepted. A peer on the LAN can also command the real bulb without going through Lumen, because the bulb protocol has no authentication.

## LUMEN-04 — The TCP port is taken from the peer and then saved

**Original severity and confidence:** Low, high.

**Validation result:** CONFIRMED.

**Root cause:** `validate_discovery` checked the address family and that the UDP source matched `Location`, then `ensure_device` checked only `is_lan_ipv4`. Any TCP port on that address was dialed and then stored. Startup `Track` dialed the stored socket again.

**Changes implemented:** `allows_control` allows any port on loopback, and only port 55443 on other local IPv4 addresses. Discovery validation, `ensure_device`, `run_device`, and `transact` all use it. A rejected discovery packet does not open TCP and does not become a saved device. Startup restore tracks only addresses that pass the same check. Saved rows that fail it are removed when the file is opened.

The assessment said a port could be allowed when the user explicitly typed it. The address dialog does not open a control connection to the typed port. `parse_probe_address` still accepts `ip:port`, and that value is only the UDP discovery probe, which was already the case. A TCP exception for a typed port would be saved as `last_address` and would reopen this issue, so it was not added.

**Regression tests:**

- `rejects_nonstandard_ports_except_on_loopback_and_caps_text` rejects `10.0.0.5:80`, accepts `10.0.0.5:55443`, and accepts `127.0.0.1:9`.
- `limits::tests::control_policy_allows_loopback_and_the_yeelight_port_only`.
- `track_does_not_dial_a_nonstandard_lan_port` sends `Track` for `10.0.0.5:80` and fails if any connection event appears. The refusal happens before `connect`, so no SYN is sent.
- Existing simulator sessions still use ephemeral loopback ports.
- The store tests above cover a poisoned `10.0.0.5:80` row.

**Result:** Passed.

**Remaining concerns:** A bulb that really listens on a private address at a port other than 55443 will no longer be controlled. The Yeelight specification uses 55443. The discovery socket is still bound on all interfaces. Restricting that bind was a later hardening note, not this finding. See outstanding issues.

## LUMEN-05 — The control example does not apply the LAN check

**Original severity and confidence:** Informational, high.

**Validation result:** CONFIRMED.

**Root cause:** `transact` and `run_device` connected to whatever `SocketAddr` they were given. The manager checked addresses, but the example calls `transact` directly. The example is not installed by Meson. The check still belongs in the library so a later caller cannot skip it.

**Changes implemented:** Both functions refuse an address that fails `allows_control` before connecting. The example binary did not need its own change. The manager checks remain.

**Regression tests:** `transact_refuses_public_and_nonstandard_ports_before_connect` expects `Error::Rejected` for `8.8.8.8:55443` and `10.0.0.5:80`. `transact_still_dials_loopback` expects a connection error from `127.0.0.1:1`, which means the dial was attempted.

**Result:** Passed.

**Remaining concerns:** None for this finding.

## Outstanding issues

These were recommendations in the assessment, not separate findings. They were not changed.

- **Discovery socket on every interface.** `bind_advert_socket` still binds `0.0.0.0`. Limiting it to LAN interfaces can break multicast if the join is wrong, and the port check above does not depend on it.
- **CI supply chain.** Actions are still floating tags, the Flatpak job is still privileged, and `cargo audit` was not added. That would be a workflow change, not a fix in the app users install. No dependency was upgraded.
- **`--socket=fallback-x11`.** Left in place. Removing it is a support decision for X11 sessions, not a defect in the controller.
- **Cap exhaustion.** Sixty-four attacker ids can fill the device list. The user removes them with Forget. There is no new bulk action.

## Validation

- `cargo test -p yeelight -p yeelight-sim --all-targets`: 35 library tests and 9 session tests passed.
- `cargo clippy -p yeelight -p yeelight-sim --all-targets -- -D warnings`: passed.
- `cargo test -p lumen` inside the `yeelight-dev` toolbox: 23 tests passed. The host does not have the GTK development packages; the toolbox does.
- `cargo clippy -p lumen --all-targets -- -D warnings` fails on three warnings in files this change did not touch: `src/widgets/color_popover.rs`, `src/widgets/device_card.rs`, and `src/widgets/group_card.rs`. CI does not clippy the app crate. No new warning was reported in `src/store.rs` or `src/widgets/window.rs`.

No live bulb was contacted. The non-loopback cases are refused before `connect` or covered with localhost simulators.

## Files

- `crates/yeelight/src/limits.rs` (new)
- `crates/yeelight/src/connection.rs`
- `crates/yeelight/src/discovery_msg.rs`
- `crates/yeelight/src/lib.rs`
- `crates/yeelight/src/manager.rs`
- `crates/yeelight/src/protocol.rs`
- `crates/yeelight/tests/session.rs`
- `crates/yeelight-sim/src/lib.rs`
- `src/store.rs`
- `src/widgets/window.rs`
- `docs/SECURITY.md`
- `docs/security/runs/lumen-2026-12-03/SECURITY_AUDIT.md` (copy of the Stage 1 assessment)
- `docs/security/runs/lumen-2026-12-03/REMEDIATION_REPORT.md` (this file)
