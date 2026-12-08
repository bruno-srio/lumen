# Stage 3 independent verification

Run: `lumen-2026-12-03`

Date: 3 December 2026

Reviewed tree: `53c17c0` (`Limit untrusted Yeelight LAN input so a local peer cannot exhaust Lumen or retarget a live light.`). The working tree was clean. Stage 1 and Stage 2 reports in this directory were not modified.

This is an independent check of the current code and tests. The Stage 2 report was treated as a claim to test, not as evidence.

## A. Executive summary

The five findings from the Stage 1 assessment are fixed in the code that runs. A LAN peer can no longer grow a control-connection buffer without a newline, can no longer create an unlimited device list, cannot move a light that currently has a live session, cannot make Lumen open TCP to a private address on a port other than 55443, and cannot use `transact` or `run_device` to dial a public address.

| Outcome | Count |
| --- | --- |
| Original findings reviewed | 5 |
| Resolved | 5 |
| Partially resolved | 0 |
| Unresolved | 0 |
| Regressions introduced | 0 |
| Newly identified findings | 1 (low) |

No critical or high issue remains from this review. The protocol is still unauthenticated plain text on the LAN. That is the design recorded in `docs/SECURITY.md`, and these fixes do not change it.

What remains:

- A connected peer can still put a display name of up to the 8 KB message cap on a card. Discovery names are capped at 64 characters. See NEW-001.
- Sixty-four distinct ids still fill the remembered list, and each one is removed by hand.
- After a session drops, the next advertisement for that id is accepted and saved before the new socket has completed a Yeelight exchange.
- The discovery socket still listens on every IPv4 interface. CI still uses floating action tags and a privileged Flatpak job. `cargo audit` was not added. `--socket=fallback-x11` is unchanged.

`cargo clippy -p lumen --all-targets -- -D warnings` fails on three warnings in files this remediation did not touch. That is a pre-existing lint failure, not a security regression. CI does not clippy the app crate.

## B. Original findings verification matrix

| Finding ID | Original severity | Verification status | Confidence | Notes |
| --- | --- | --- | --- | --- |
| LUMEN-01 | Medium | RESOLVED | High | Control reads stop at 8 KB and the socket is dropped. The same reader is used by `transact` and the simulator. |
| LUMEN-02 | Medium | RESOLVED | High | New ids stop at 64 in the manager and in `devices.json`. A poisoned file is trimmed on open. Text fields from discovery are bounded. |
| LUMEN-03 | Medium | RESOLVED | High | A live session keeps its address. A different address is adopted only after the session reports unavailable. |
| LUMEN-04 | Low | RESOLVED | High | Non-loopback control is port 55443 only, including discovery, startup `Track`, and saved rows. |
| LUMEN-05 | Informational | RESOLVED | High | `transact` and `run_device` refuse a disallowed address before `connect`. |

## C. Detailed verification results

### LUMEN-01 — Control connection reads an unbounded line

**Original vulnerability:** `connect_and_serve` used `read_line`. After sync, an idle session waits up to an hour. A peer that completed the TCP handshake could send bytes with no newline and grow the process until it ran out of memory. The same pattern existed in `transact` and the simulator.

**Implemented remediation:** `read_limited_line` in `crates/yeelight/src/protocol.rs` (lines 315–349) accumulates at most `MAX_MESSAGE_BYTES` (8 × 1024, `crates/yeelight/src/limits.rs` line 16). Over the cap it returns `LineRead::TooLong` and does not keep the excess. `connect_and_serve` (`crates/yeelight/src/connection.rs` lines 380–386) logs a fixed sentence and returns `ServeEnd::Lost`, which drops the split socket. `transact` (lines 654–664) returns a parse error. The simulator (`crates/yeelight-sim/src/lib.rs` lines 502–504) breaks out of the client loop. `LineBuffer::push` applies the same cap. A repository search found no remaining `read_line` on a socket.

**Independent verification:** The reader was read against the original attack: a stream with no newline must stop, and a normal result line must still parse. The production call site drops the connection instead of continuing to append. Overflow is not written into the debug line; the log text is `closing connection to {addr} because a message was too long`. Reconnect uses the existing backoff (1 second, doubling, capped at 60 seconds), so a peer can try again, but each attempt retains at most one 8 KB line plus the 8 KB `BufReader` capacity.

**Supporting evidence:**

- `protocol::tests::limited_line_stops_before_reading_a_megabyte` passed. A 1 MB buffer with no newline returns `TooLong`, and the fake reader is stopped below 64 KB and below the payload length.
- `protocol::tests::limited_line_returns_a_normal_result` passed for `{"id":1,"result":["ok"]}`.
- `protocol::tests::line_buffer_rejects_an_overlong_message` passed.
- The session suite, which speaks to the simulator over real localhost TCP, passed, including reconnect and command flows.

**Verification result:** RESOLVED.

**Remaining concerns:** The unit test allows the reader to pull up to 64 KB, so it would still pass if the cap were raised well above 8 KB. The 8 KB limit is enforced by `MAX_MESSAGE_BYTES` at the call site, which was inspected directly. There is no test that drives `connect_and_serve` from a TCP peer with no newline; the disconnect is the `TooLong` match arm. Cancelling an in-progress read (a command arrives, or the idle wait fires) drops bytes already consumed from the socket. That can split a message across reads. It does not remove the size cap, because each call has its own buffer and still stops at 8 KB. A peer that sends many legal 8 KB lines can use CPU. Memory stays bounded.

### LUMEN-02 — Each discovery id becomes a device, a connection, and a saved record

**Original vulnerability:** Every accepted discovery id spawned a device task, a TCP connection, a UI row, and a `devices.json` record. Ids and text were bounded only by the 2048-byte UDP datagram. Startup `Track` reconnected to every saved row.

**Implemented remediation:**

- `ensure_device` (`crates/yeelight/src/manager.rs` lines 345–370) rejects an id that fails `acceptable_id` (empty, longer than 64 characters, or containing a control character) and refuses a new id once `MAX_TRACKED_DEVICES` (64) is reached. A rejected id does not emit `DeviceSeen`, so the window does not add a card or call `remember_seen`.
- `parse_discovery` (`crates/yeelight/src/discovery_msg.rs` lines 66–117) applies those id rules and runs `name`, `model`, and `fw_ver` through `clean_text` at 64 characters. `support` is limited to 32 methods of 32 characters.
- `DeviceStore::remember_seen` and `sanitize_devices` (`src/store.rs` lines 154–184 and 255–295) apply the same id, address, and text rules. Open drops disallowed addresses, duplicate ids, and rows past 64, then rewrites the file when the list changed.
- `restore_known` (`src/widgets/window.rs` lines 383–391) sends `Track` only when `allows_control` accepts the saved socket.

**Independent verification:** The original attack was many distinct ids from one sender, persisted and dialed again on the next launch. The manager cap and the store cap both sit on that path. Forget removes the row from the store, the UI, and the manager map (`BackendCommand::Forget`), so a slot can be reused. Display strings from discovery are plain GTK `label` properties. A search of the tree found no `set_markup`.

**Supporting evidence:**

- `discovery_stops_at_the_device_cap` passed. More than 64 distinct loopback advertisements produced exactly 64 `DeviceSeen` events.
- `remember_seen_caps_the_list_and_rejects_other_ports` passed. `10.0.0.5:80` is not stored, the 65th id is not stored, and model and firmware are truncated to 64 characters.
- `opening_a_poisoned_file_drops_disallowed_rows_and_the_extras` passed. Eighty allowed rows plus one disallowed port reload as 64 rows, and a second open stays at 64.
- `rejects_nonstandard_ports_except_on_loopback_and_caps_text` passed for an 80-character name with an embedded CR and for a 65-character id.

**Verification result:** RESOLVED.

**Remaining concerns:** A peer can still occupy all 64 slots. Further real lights are ignored until the user forgets entries one at a time. There is still no "forget unreachable" action. The Stage 2 report said trimming on open covers an already oversized file; that part was confirmed. Filling the cap during a running session is the cap working, and it is also the recovery gap the original remediation called useful.

Names learned later from `get_prop` or a `props` notification are not passed through `clean_text`. That is NEW-001. It does not restore the unlimited device list or unbounded disk growth.

The cap test counts `DeviceSeen` events. It does not assert the size of the manager map after shutdown. The early `return false` in `ensure_device` is what keeps the map and the event stream together, and that function was read in full. `restore_known` itself is not covered by an automated widget test. It only iterates `store.devices()`, which the poisoned-file test already constrains.

### LUMEN-03 — A known device is moved to a new address with no continuity check

**Original vulnerability:** `ensure_device` treated a matching id and a new `Location` as proof the bulb had moved, and it sent `Relocate` immediately. The card then sent power, color, and timer commands to the new socket while the previous session could still be the real bulb.

**Implemented remediation:** Each tracked device has `hold_address` (`crates/yeelight/src/manager.rs` lines 147–149). It starts true. It is set true again when the session reports `Online`, and cleared when the session reports `Unavailable` (lines 299–304). While it is set, a different address is ignored and `DeviceSeen` is not emitted (lines 353–357), so the saved address does not change either. After it clears, a later advertisement may `Relocate`. `docs/SECURITY.md` states this rule.

**Independent verification:** The original attack is an advertisement with a known id and a different address while the user is still controlling the original socket. The session test builds that case with two localhost simulators. Brightness commands continue to reach the first simulator, and the second simulator's command counter stays at zero, until the first stops accepting connections. After `Unavailable`, a new probe moves control to the second simulator. That matches the regression the assessment asked for.

The outage path is the behavior Stage 1 allowed: adopt a new address after the current session fails, rather than asking the user. No confirmation dialog was added. The details dialog does show the current address (`src/widgets/device_details.rs` lines 71–76), and `DeviceSeen` updates it, but nothing announces that the socket changed.

**Supporting evidence:** `live_session_ignores_a_second_address_until_it_fails` passed.

**Verification result:** RESOLVED.

**Remaining concerns:** `hold_address` is cleared on every `Unavailable`, including a timeout or a refused reconnect, and it stays clear until the next `Online`. `Connecting` does not set it. During that window the first advertisement wins, the new address is saved, and `hold_address` is set true again before the new socket has answered `get_prop`. A patient LAN peer that advertises continuously can take the id after a Wi-Fi blip or a command timeout. The UI then shows the light as online. `SECURITY.md` already says a peer can claim a light whose connection is down. Anyone on the LAN can also command the real bulb directly, because the bulb protocol has no authentication. This window is the residual the assessment accepted. It is not the original live-session takeover.

### LUMEN-04 — The TCP port is taken from the peer and then saved

**Original vulnerability:** Discovery checked the address family and that the UDP source matched `Location`, then dialed whatever TCP port the packet named. That socket was saved and dialed again on startup.

**Implemented remediation:** `allows_control` (`crates/yeelight/src/limits.rs` lines 20–25) allows any port on IPv4 loopback and only port 55443 on other addresses that pass `is_lan_ipv4`. IPv6 is refused. The check is applied in `validate_discovery` (lines 139–143), `ensure_device` (lines 349–351), `run_device` before the reconnect loop (`connection.rs` lines 129–136), `transact` (lines 642–644), and again when an in-session `Relocate` returns (`connection.rs` lines 159–163). Saved rows that fail it are removed by `sanitize_device`. Startup will not `Track` them.

Manual entry still accepts `ip:port` in `parse_probe_address`. That value is only the UDP discovery probe. A reply still has to pass `validate_discovery` before any control connection. Stage 2 deliberately did not add a TCP exception for a typed port, because that port would have been saved and would have reopened this finding. That choice matches the code.

**Independent verification:** A discovery packet from `10.0.0.5` with `Location: yeelight://10.0.0.5:80` is `Error::Rejected`. The same packet with port 55443 is accepted. Loopback port 9 is accepted, which is what the simulator and the cap test use. `Track` of `10.0.0.5:80` produced no `DeviceSeen` and no `ConnectionChanged` while a separate loopback probe completed, so the refusal happens before `TcpStream::connect`. The store test refuses to persist `10.0.0.5:80` and drops that row from a crafted file.

**Supporting evidence:**

- `limits::tests::control_policy_allows_loopback_and_the_yeelight_port_only` passed, including `8.8.8.8:55443`, `10.0.0.5:80`, and `[::1]:55443`.
- `discovery_msg::tests::rejects_nonstandard_ports_except_on_loopback_and_caps_text` passed.
- `track_does_not_dial_a_nonstandard_lan_port` passed.
- `remember_seen_caps_the_list_and_rejects_other_ports` and `opening_a_poisoned_file_drops_disallowed_rows_and_the_extras` passed.
- Existing simulator sessions use ephemeral loopback ports and passed in the session suite.

**Verification result:** RESOLVED.

**Remaining concerns:** `dispatch_waiting` (`connection.rs` lines 258–260) assigns a `Relocate` address during backoff without calling `allows_control`. The active-session path checks again. The only sender of `Relocate` today is `ensure_device`, which checks first, so this is not a current bypass. A later caller of the device command could skip the check on the backoff path. `bind_advert_socket` still binds `0.0.0.0`. That was a hardening note in Stage 1, not this finding, and it was not changed.

A bulb that listens on a private address at a port other than 55443 will no longer be controlled. The Yeelight LAN port is 55443. Loopback is the simulator exception.

### LUMEN-05 — The control example does not apply the LAN check

**Original vulnerability:** `crates/yeelight/examples/control.rs` parsed any `SocketAddr` and called `transact`. `transact` and `run_device` did not call `is_lan_ipv4`. The example is not installed. Meson installs the `lumen` binary only (`src/meson.build`).

**Implemented remediation:** Both functions return before `TcpStream::connect` when `allows_control` is false. That is stricter than the original request: it also enforces the port rule from LUMEN-04. The example binary did not need its own edit. `crates/yeelight/examples/discover.rs` goes through `run_manager`, so it uses the same admission path.

**Independent verification:** The check is the first use of the address in both functions. `transact` to `8.8.8.8:55443` and `10.0.0.5:80` returns `Error::Rejected`. `transact` to `127.0.0.1:1` returns `Error::Io`, which means the dial was attempted and the listener refused it. `run_device` emits `Unavailable(Network)` and returns. The `Track` test shows a disallowed address produces no connection event.

**Supporting evidence:** `transact_refuses_public_and_nonstandard_ports_before_connect` and `transact_still_dials_loopback` passed. `probe_rejects_public_and_closed_ports` passed for a UDP probe to `8.8.8.8:1982`.

**Verification result:** RESOLVED.

**Remaining concerns:** None for the original finding. The backoff `Relocate` path noted under LUMEN-04 does not apply to `transact`.

## D. Newly identified vulnerabilities

### NEW-001 — A control-channel name bypasses the 64-character display cap

**Severity:** Low. **Confidence:** High. **Category:** Input validation.

**Affected files:** `crates/yeelight/src/props.rs` (`LightState::apply_raw`), `src/model/device_object.rs` (`apply_state`), `src/widgets/window.rs` (failure toast).

**Description:** Discovery `name`, `model`, and `fw_ver` are passed through `clean_text` and limited to 64 characters before they reach the UI or `devices.json`. The name returned by `get_prop`, and a later `props` notification, is stored with `self.name = Some(raw.to_string())` (`props.rs` line 158). No length limit and no control-character filter are applied there. The card title is that string when the user has no custom name (`device_object.rs` `recompute_name`). A failed command toasts `"{name}: {detail}"`. The bulb's error sentence is replaced with a fixed string, which is correct, but the name is not.

The line reader from LUMEN-01 bounds the whole JSON message at 8 KB, so this is not the unbounded allocation LUMEN-01 fixed. The name is not written to `devices.json`. `StoredDevice` keeps `custom_name`, which the rename dialog and the details dialog already limit to 64 characters. GTK labels are bound to the `label` property and the tree does not call `set_markup`, so this is not markup injection.

**Realistic attack scenario:** A host on the LAN answers discovery on port 55443 with its own address. Lumen connects and sends `get_prop`. The peer answers with a `name` of several thousand characters, or sends a `props` notification with that name. The card title becomes that string. A later rejected command puts the same string in a toast.

**Potential impact:** A misleading or unwieldy label for a device Lumen has already chosen to control. Memory stays inside the 8 KB message cap. No code execution and no extra network destination.

**Recommended remediation:** Run the `name` property through `clean_text` with `MAX_TEXT_CHARS` in `apply_raw`, the same helper discovery already uses. Drop control characters there.

**Suggested regression tests:** A `props` notification whose `name` is 200 characters plus a newline should leave the device name at 64 characters with no control character. A 10-character name should still be shown unchanged. A discovery name of 80 characters should still be truncated, which the existing discovery test covers.

## E. Test and validation results

Commands were the existing project tests. Nothing was installed. No production host, bulb, or external account was contacted.

| Check | Result | Evidence / Notes |
| --- | --- | --- |
| Unit tests, `yeelight` and `yeelight-sim` | PASS | `cargo test -p yeelight -p yeelight-sim --all-targets`: 35 library tests passed. The simulator crate has no unit tests of its own. |
| Session tests | PASS | 9 tests in `crates/yeelight/tests/session.rs` passed, including the cap, live-address, and disallowed-port tests. |
| App tests, `lumen` | PASS | `toolbox run -c yeelight-dev cargo test -p lumen`: 23 tests passed, including both store security tests. The host has no GTK development packages. |
| Rustfmt | PASS | `cargo fmt --all --check`. |
| Clippy, protocol crates | PASS | `cargo clippy -p yeelight -p yeelight-sim --all-targets -- -D warnings`. |
| Clippy, `lumen` | FAIL | Inside the toolbox, `-D warnings` reports three warnings: `type_complexity` in `src/widgets/color_popover.rs:43`, `too_many_arguments` in `src/widgets/device_card.rs:157`, and `redundant_closure` in `src/widgets/group_card.rs:227`. Those files are not in commit `53c17c0`. This is a pre-existing lint failure. It does not indicate that a finding is still exploitable. |
| Test-profile compile | PASS | The test binaries for `yeelight`, `yeelight-sim`, and `lumen` compiled. |
| Release or Flatpak build | NOT RUN | Not required to judge these code paths, and no Flatpak build was started. |
| `cargo audit` or other advisory scan | NOT RUN | `cargo-audit` is not installed. Fetching an advisory database was out of scope. No dependency was upgraded by the remediation. |
| Secret scan | PASS | A search of the tree for private keys and embedded credentials found only the words already used in the security write-ups. Default log level is `info` (`src/main.rs`). Command bodies stay at `debug`. |

The security tests exercise the enforcement layer, not only a UI mock:

- The line-cap test feeds the reader used by the socket loop.
- The device-cap test runs the manager and counts events it emits after `ensure_device`.
- The relocate test sends brightness commands through the live session and reads the simulator that actually applied them.
- The port test fails if `Track` of `10.0.0.5:80` emits a connection or discovery event.
- The store tests rewrite a real temporary JSON file and reopen it.

They do not prove the GTK window, a Flatpak sandbox, or a physical bulb.

## F. Remaining security risks

**Unresolved original findings:** none.

**Partially effective remediations:** none of the five original attack paths still work. The residuals below are narrower than those findings.

**NEW-001** is the new issue: control-channel names are not held to the 64-character rule.

**Accepted residuals of the fixes:**

- The 64-device cap can be filled and persisted. Recovery is per-device Forget.
- A light whose session has dropped can be claimed by the next advertisement, and that address is saved before the new session is proven.
- After an overlong line, the app reconnects with backoff. Each attempt is capped at 8 KB.
- `dispatch_waiting` does not repeat `allows_control` for a `Relocate` received during backoff. The current caller checks first.

**Previously recorded hardening, unchanged by this remediation:**

- `bind_advert_socket` binds `0.0.0.0` and joins multicast on `INADDR_ANY` (`crates/yeelight/src/discovery.rs` lines 190–197). A public source is still rejected by `is_lan_ipv4`. Binding to LAN interfaces would shrink who can deliver a datagram. It was not part of a finding.
- `.github/workflows/ci.yml` uses floating tags (`actions/checkout@v5`, `dtolnay/rust-toolchain@stable`, `flatpak/flatpak-github-actions/flatpak-builder@v6`, `actions/upload-artifact@v6`). The Flatpak job runs the GNOME image with `--privileged`. Fork pull requests do not receive repository secrets. This is supply-chain hygiene for the build, not a bug in the installed app.
- `build-aux/io.github.bruno_srio.Lumen.json` still has `--share=network`, `--socket=fallback-x11`, Wayland, IPC, and `dri`. There is still no home-directory permission. `--share=network` remains necessary for multicast discovery. The address and port checks are what keep that permission from becoming general internet access. Under an X11 session, `fallback-x11` is the usual sandbox-escape socket for Flatpak. Removing it is a support decision.

**`yeelight-sim`:** The development binary still listens on all interfaces and has no authentication. Meson does not install it. It should not be left running on a shared network. Its client reader now uses the 8 KB cap.

**File mode:** A local probe of `GLib.file_set_contents`, which is what `DeviceStore` uses, created a file mode `0644` under umask `022`. On this machine the home directory is mode `0700` and `~/.config` is mode `0755`, so other local users cannot traverse into the config file. The file holds bulb ids, names, and private addresses, not credentials. The mode was not changed by the remediation. It was not measured against a real `devices.json`.

**Checks that still hold, re-read after the diff:** `is_lan_ipv4` still allows only loopback, link-local, and RFC 1918, and its tests passed. Discovery still requires the `Location` address to equal the UDP sender and still ignores `M-SEARCH`. The app crate still has no listening TCP socket. Command builders still clamp brightness, hue, saturation, RGB, color temperature, and sleep minutes (1–720) before encoding JSON. Effect expressions still come from constants in `crates/yeelight/src/effects.rs`. An explicit background-portal refusal still turns the preference back off (`src/widgets/window.rs` `background_denied`).

## G. Final remediation recommendations

No critical or high work is outstanding from this verification.

1. **NEW-001 (low).** Filter and truncate the `name` property in `apply_raw` with the same `clean_text` limit used for discovery. That keeps a hostile peer from replacing the card title with a multi-kilobyte string after the connection is up. Add the regression test described on that finding.

2. **Backoff relocate (low, defense in depth).** Call `allows_control` in `dispatch_waiting` before replacing the socket address, and ignore the command when it fails. The active-session path already does this. It closes the one relocate path that currently trusts its caller.

3. **Cap exhaustion (low, recovery).** A single action that forgets devices whose last connection failed would clear a list filled with 64 attacker ids. The cap itself is doing its job. This is recovery, not a missing limit.

4. **Longer term, unchanged from Stage 1.** Bind the advertisement socket to LAN interfaces. Pin GitHub Actions by commit, narrow the privileged Flatpak job as far as the builder allows, and run an advisory check in CI. Decide whether X11 sessions still need `--socket=fallback-x11`. Optionally create `devices.json` with mode `0600` so a home directory that is not `0700` does not leave the device list world-readable.

## H. Audit coverage and limitations

**Fully reviewed**

- TCP line reading, `transact`, `run_device`, and the simulator client loop.
- Discovery parsing, source matching, and the port and address policy.
- Device admission, `hold_address`, and relocate.
- `devices.json` load, save, and startup `Track`.
- The control and discover examples, and what Meson installs.
- Flatpak finish-args, the CI workflow text, and `docs/SECURITY.md` against the code.
- The regression tests named by Stage 2, by reading them and running them.

**Partially reviewed**

- GTK widgets: the event handler, label bindings, rename limits, and the details address row were read. The window was not launched.
- Background portal denial was re-read and not exercised against a portal.
- Dependency manifests were not compared to a vulnerability database.

**Not applicable**

- Accounts, sessions, and multi-tenant authorization. The app has one local user.
- SQL, shell command construction, file upload, and archive extraction.
- Webhook signatures. There is no cloud callback.

**Unable to verify**

- A physical bulb, a real Wi-Fi network, or UDP source spoofing from another host. The relocate and port conclusions use localhost simulators and the checks that return before `connect`.
- The Flatpak sandbox at runtime.
- Advisory status of crates in `Cargo.lock`.
- The mode of an existing user `devices.json`. The `0644` result is from a temporary file created with the same GLib call.

No application source, configuration, dependency, or test was modified. The only file added by this stage is this report.
