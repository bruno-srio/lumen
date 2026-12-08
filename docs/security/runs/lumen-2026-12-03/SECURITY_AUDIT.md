# Stage 1 security assessment

Permanent copy of the Stage 1 assessment. The original Cursor plan remains at `.cursor/plans/lumen_security_assessment_973a26da.plan.md` and is not modified by remediation.

# Lumen security assessment

Assessment only. Nothing in the repository was modified, and confirming this report does not apply fixes.

## Executive summary

Lumen 0.4.1 is a local GNOME controller for Yeelight bulbs. It has no accounts, no cloud API, and no listening TCP port. Discovery and control are plain text on the LAN, which [docs/SECURITY.md](docs/SECURITY.md) states plainly. The code matches that document on the checks it claims: public IPv4 addresses are refused, a discovery `Location` must match the UDP sender, and the Flatpak sandbox does not get home-directory or general device access.

The main gaps are on the trusted-LAN side of that boundary. A peer that can speak the discovery protocol can create an unlimited number of remembered devices, can hold a control connection open and feed it an unlimited line, and can take over the address of a device the user already trusts. None of these yield remote code execution. They do let a LAN peer crash or bog down the app, persist that state across launches, or redirect later commands away from the real bulb.

No critical or high findings. Dependency CVEs were not verified: `cargo audit` was not run, because that would need a network fetch this assessment does not perform.

```mermaid
flowchart LR
  user[LocalUser] --> app[Lumen]
  app --> store[devicesJson]
  lanPeer[LanPeer] -->|"UDP 1982 notify or search reply"| app
  app -->|"TCP to Location port"| peerOrBulb[ClaimedBulb]
  app --> portals[XdgPortals]
```

## Audit coverage

- Authentication and identity: reviewed. Not applicable as an account system. Device identity is the self-asserted Yeelight `id`.
- Authorization: reviewed. Single local user. No multi-tenant objects.
- Input validation and injection: reviewed. JSON commands are encoded with `serde_json`. No shell, SQL, or markup path from bulb strings.
- API and network: reviewed. UDP discovery, TCP control, manual probe, Flatpak network share.
- Cryptography and secrets: reviewed. No app secrets. Protocol encryption is absent by design.
- Data integrity and storage: reviewed. `devices.json` under the user config directory.
- File handling: not applicable. No uploads or archive extraction.
- Business logic: reviewed. Capability flags, command clamps, relocate-on-discovery, background mode.
- Dependencies and CI: partially reviewed. Manifests, lockfile presence, and workflow text were read. No vulnerability database lookup.
- Configuration and deployment: reviewed. Flatpak finish-args, GSettings schema, Meson install of only the `lumen` binary.
- Logging and errors: reviewed. Bulb error text is not shown in the UI. Command bodies are logged only at debug level.

## Findings summary

- LUMEN-01, unbounded control-connection line, Medium severity, high confidence, TCP client in `crates/yeelight/src/connection.rs`.
- LUMEN-02, discovery can create unlimited persisted devices, Medium severity, high confidence, `crates/yeelight/src/manager.rs` and `src/store.rs`.
- LUMEN-03, known device id is relocated without a continuity check, Medium severity, high confidence, `ensure_device` in `crates/yeelight/src/manager.rs`.
- LUMEN-04, control port is whatever the peer advertises, Low severity, high confidence, discovery validation and startup `Track`.
- LUMEN-05, library example can dial a public address, Informational, high confidence, `crates/yeelight/examples/control.rs`.

## Detailed findings

### LUMEN-01 — Control connection reads an unbounded line

**Severity:** Medium. **Confidence:** High. **Category:** Input validation / availability.

**Location:** [crates/yeelight/src/connection.rs](crates/yeelight/src/connection.rs) `connect_and_serve`, the `reader.read_line(&mut line)` branch. After the initial `get_prop` completes, an idle session waits up to an hour and that wait does not close the socket or cap `line`. Discovery datagrams are capped by a 2048-byte buffer in [crates/yeelight/src/discovery.rs](crates/yeelight/src/discovery.rs). The TCP reader is not.

**What is wrong:** `read_line` keeps appending until it sees a newline. A peer that has completed the TCP handshake can send a byte stream with no newline. While a command is in flight, the command timeout drops the socket after about five seconds, which still allows a large burst. Once the session is idle, which is the normal state after sync, a missing newline does not drop the socket. The `String` grows until the process runs out of memory. The app then reconnects with backoff, so the peer can repeat this.

**Attack scenario:** A host on the LAN answers discovery with its own address. Lumen connects. The host accepts TCP and writes data that never contains a newline. No special privileges beyond being able to accept that connection are required. A spoofed UDP packet aimed at some other closed port does not by itself trigger the large read, because the TCP handshake would fail.

**Impact:** The desktop app can be driven into memory exhaustion. That is a loss of availability for Lumen, and under memory pressure it can affect the rest of the session. It is not code execution.

**Remediation:** Cap the line, for example at 8 KiB, which is far above any legitimate Yeelight message. On overflow, drop the connection and treat it as a protocol error. Apply the same cap anywhere else `read_line` is used on untrusted sockets, including the simulator. Do not log the discarded bytes.

**Regression tests:** A mock TCP peer that writes 1 MB without a newline must cause the device task to disconnect without retaining that buffer. A normal `{"id":1,"result":["ok"]}` line must still parse.

**References:** OWASP ASVS V5 input size limits; CWE-400 uncontrolled resource consumption.

### LUMEN-02 — Each discovery id becomes a device, a connection, and a saved record

**Severity:** Medium. **Confidence:** High. **Category:** Availability / data integrity.

**Location:** [crates/yeelight/src/manager.rs](crates/yeelight/src/manager.rs) handles every accepted discovery packet by calling `ensure_device` with no cap. [src/widgets/window.rs](src/widgets/window.rs) `handle_event` upserts a card and calls `DeviceStore::remember_seen`. [src/store.rs](src/store.rs) appends a new `StoredDevice` and rewrites `devices.json`. On the next launch, `restore_known` sends `BackendCommand::Track` for every saved row, and `Track` connects again.

**What is wrong:** The id is an arbitrary non-empty string from the peer, lowercased, with no length limit beyond the UDP packet and no limit on how many ids are kept. One sender can advertise many ids. Each id spawns a device task and a TCP connection, adds a UI row, and is written to disk. Forgetting a device is manual.

**Attack scenario:** A LAN host sends many `NOTIFY` datagrams, each with a new `id`, a `Location` on that same host, and the Yeelight discovery port. Lumen stores them and keeps dialing them, including after a restart, until the user removes each row.

**Impact:** The app becomes unusable, the config file grows, and the machine opens many outgoing connections. Fields such as `model`, `fw_ver`, and `name` are copied from the packet into the UI and the file. Those strings are plain GTK text, not markup, so this is not a markup-injection bug. The harm is resource use and a poisoned device list.

**Remediation:** Cap remembered devices at a number well above a household, and ignore new ids beyond it. Cap the length of `id`, `name`, `model`, and `fw_ver` before they reach the UI or disk. Do not persist a device that was rejected by the cap. A single "forget unreachable devices" action is a useful recovery path for an already poisoned file.

**Regression tests:** Feeding more than the cap of distinct valid advertisements must leave the device map, the list store, and `devices.json` at the cap. Relaunching from that file must not open extra connections.

**References:** CWE-770 allocation without limits; OWASP ASVS V12 resource exhaustion.

### LUMEN-03 — A known device is moved to a new address with no continuity check

**Severity:** Medium. **Confidence:** High. **Category:** Business logic / device identity.

**Location:** `ensure_device` in [crates/yeelight/src/manager.rs](crates/yeelight/src/manager.rs). If the id is already tracked and `Location` differs, it sends `DeviceCommand::Relocate` and the control task dials the new socket. The UI does not show that the address changed. [docs/SECURITY.md](docs/SECURITY.md) already says a LAN attacker can spoof a bulb. This finding is the specific behavior that makes that spoof replace an existing card instead of appearing as a second device.

**What is wrong:** The id is chosen by the sender. The only binding check is that the UDP source address equals the `Location` address and that the address is loopback, link-local, or RFC 1918. That stops a packet from pointing at a different host than the sender. It does not stop the sender from claiming another bulb's id. DHCP renumbering is why relocate exists, but the new endpoint is trusted immediately, while the old one may still be the real bulb.

**Attack scenario:** The attacker watches a normal discovery advertisement and copies the `id`. They then send their own advertisement with that id and their own LAN address. The card the user already uses starts sending power, color, and timer commands to the attacker. The real bulb does not receive the "off" command. The attacker sees the commands. Those commands are not secret, but the user is no longer controlling the light they think they are controlling.

Anyone on the LAN can also talk to the real bulb directly, because the bulb protocol has no authentication. This issue does not make the bulb itself more exposed. It makes Lumen's UI an unreliable control path.

**Impact:** Integrity of control from this app. No privilege escalation and no credential exposure.

**Remediation:** Keep using the last address that completed a Yeelight exchange. Adopt a new address only after the current session fails, or show the old and new addresses and wait for confirmation. Do not treat a single matching id as proof that the endpoint changed.

**Regression tests:** An established localhost simulator session must ignore a second advertisement with the same id and a different port while the first session is still answering `get_prop`. After the first listener closes, a later advertisement may replace it.

**References:** CWE-290 authentication bypass by spoofing, applied here to device identity rather than a user account. The protocol limitation itself is Yeelight LAN Control, not an app bug.

### LUMEN-04 — The TCP port is taken from the peer and then saved

**Severity:** Low. **Confidence:** High. **Category:** Network / confused deputy.

**Location:** `validate_discovery` in [crates/yeelight/src/discovery_msg.rs](crates/yeelight/src/discovery_msg.rs) checks the address family and the source match. It does not check the port. `ensure_device` only calls `is_lan_ipv4`. `remember_seen` stores `location` as `last_address`, and the next launch connects to that socket again. Manual entry in [src/commands.rs](src/commands.rs) `parse_probe_address` also allows any port; that path is the user typing an address, which is a different case.

**What is wrong:** A discovery reply can name any TCP port on the sender. Lumen connects and writes a Yeelight JSON command (`get_prop`, and later whatever the user does in the UI). The body is built by the app, not copied from the peer, and `serde_json` escapes string parameters. This is not a general SSRF: the address still has to be a private IPv4 address, and the UDP source has to match. It does expand the connection beyond the Yeelight control port, usually 55443, and a poisoned `devices.json` row keeps dialing that port.

**Attack scenario:** A LAN peer, or a UDP datagram with a spoofed LAN source, advertises `yeelight://<that-same-address>:<some other port>`. Lumen opens TCP to that port and sends the sync command. If the source was spoofed and nothing accepts the handshake, the impact is repeated connection attempts, not a large read. If the peer accepts, LUMEN-01 applies as well.

**Impact:** Limited. The payload is a short JSON command line, not an attacker-written request. The realistic effect is unwanted connection attempts to a LAN service, plus a saved row that retries them.

**Remediation:** For non-loopback addresses, connect only to port 55443 unless the user explicitly typed a port. Loopback can keep any port so the simulator still works. On startup, skip saved addresses that fail this rule instead of dialing them. The advertisement socket in `bind_advert_socket` listens on `0.0.0.0`; binding it to LAN interfaces only would shrink the chance of an off-LAN sender delivering a spoofed datagram to a multi-homed host. That is hardening, not a substitute for the port check.

**Regression tests:** A discovery packet from `10.0.0.5` with `Location: yeelight://10.0.0.5:80` must not open TCP. The same packet with port 55443 must. A loopback simulator on an ephemeral port must still work. A `devices.json` row containing `10.0.0.5:80` must not be tracked on startup.

**References:** CWE-939 (improper authorization in handler) is a weak fit; CWE-941 (incorrectly specified destination) is closer. OWASP ASVS V12 network trust.

### LUMEN-05 — The control example does not apply the LAN check

**Severity:** Informational. **Confidence:** High. **Category:** Defense in depth.

**Location:** [crates/yeelight/examples/control.rs](crates/yeelight/examples/control.rs) parses any `SocketAddr` and calls `transact`. `transact` and `run_device` do not call `is_lan_ipv4`. The installed app does not ship this example. Meson installs only the `lumen` binary, and the GUI reaches devices through `ensure_device` and `Probe`, which do check.

**What is wrong:** Nothing in the Flatpak build. A developer who runs the example can send a command to a public address. A later caller of `transact` or `run_device` could skip the check the manager makes today.

**Remediation:** Enforce `is_lan_ipv4` inside `transact` and at the start of `run_device`, and return a refusal for anything else. Keep the manager checks as well.

**Regression tests:** `transact` to `8.8.8.8:55443` fails before connect. `transact` to `127.0.0.1` still runs.

## What was checked and is in good shape

- `is_lan_ipv4` allows only loopback, link-local, and RFC 1918, and rejects multicast, broadcast, unspecified, and public addresses such as `8.8.8.8`. Tests cover that. Probe and connect use it. IPv6 is refused.
- Discovery drops packets whose `Location` address is not the UDP sender. The app does not answer `M-SEARCH`, so it is not an SSDP amplifier. The search payload is a fixed string with no host identifier.
- There is no listening TCP socket in the app crate. Music mode is not implemented.
- User-controlled command values are clamped: brightness 1–100, hue and saturation, RGB to 24 bits, color temperature to the capability range, sleep timer 1–720 minutes. Effect expressions are built from constants. Bulb `support` strings only toggle known capability flags; they do not choose arbitrary method names.
- Rename text stored on the bulb is limited to 64 ASCII characters. Display names from the network are bound to GTK `label` properties without markup. Bulb error strings are replaced with a fixed sentence before they reach a toast.
- Flatpak finish-args in [build-aux/io.github.bruno_srio.Lumen.json](build-aux/io.github.bruno_srio.Lumen.json) are `--share=network`, `--share=ipc`, Wayland, fallback X11, and `dri`. There is no home filesystem permission. The offline cargo build uses [build-aux/cargo-sources.json](build-aux/cargo-sources.json). GSettings holds only window size and the background preference.
- An explicit background-portal refusal turns the preference back off. Portal errors still leave a process the user asked to keep running; that matches a non-portal development session and is not a bypass of a user denial.
- Config writes go through `glib::file_set_contents`. No secrets, tokens, or telemetry endpoints were found in the source.

## Prioritized roadmap

No critical or high items.

Medium, and worth doing first:

1. Cap TCP line length (LUMEN-01). Independent, and it removes the memory-exhaustion path.
2. Cap device count and string lengths, and stop persisting ids over the cap (LUMEN-02). Do this together with startup `Track`, or a poisoned file will reconnect on the next launch.
3. Stop relocating a live device on the first matching advertisement (LUMEN-03).

Low, after those:

4. Restrict non-loopback control ports to 55443, and ignore saved rows that do not qualify (LUMEN-04). This should land in the same connect path as the startup check from item 2, so old rows are covered once.

Longer term:

5. Enforce the LAN check in `transact` and `run_device` (LUMEN-05).
6. Bind the discovery socket to LAN interfaces rather than every interface.
7. Pin GitHub Actions by commit, drop the privileged Flatpak job's scope as far as the builder allows, and add a `cargo audit` or equivalent advisory check in CI. The current workflow in [.github/workflows/ci.yml](.github/workflows/ci.yml) runs on every pull request, uses floating action tags, and runs the Flatpak job with `--privileged`. Fork pull requests do not receive repository secrets, and the runner is ephemeral. This is project-supply-chain hygiene, not a vulnerability in the app users install.
8. Keep `--socket=fallback-x11` only if X11 sessions are still a support target. Under X11 that socket is a known sandbox escape for Flatpak apps. It is the usual GNOME pattern, and it is not a defect unique to this code.

Items 2 and 4 should be implemented in the same connect and startup path. Item 3 is independent. Item 1 is independent.

## Gaps and limitations

- No dynamic test was run against a live bulb, the simulator, or a Flatpak sandbox. Conclusions come from the source and the existing unit tests.
- No CVE database, `cargo audit`, or Flathub build was consulted. Outdated transitive crates would not show up in this pass.
- UDP source spoofing on a real Wi-Fi network was not tested. The relocate and port findings assume the attacker can deliver a datagram whose source address is the address they claim. On a typical home LAN without client isolation, that is a normal condition. From the public internet it depends on the host accepting inbound UDP/1982 and on upstream networks not filtering spoofed sources. The project already tells users not to forward UDP 1982 or TCP 55443.
- `yeelight-sim` listens on all interfaces and has no authentication. It is a development binary, it is not installed by Meson, and it was not treated as part of the shipped attack surface. Do not leave it running on a shared network.
- File mode of `devices.json` after `g_file_set_contents` was not measured on this machine. The file contains bulb ids, names, and private addresses, not credentials.

## Additional recommendations

- Add the regression tests listed on each finding next to the existing public-address tests in `crates/yeelight/tests/session.rs` and `crates/yeelight/src/lan.rs`.
- Leave command-body logging at debug, and avoid raising it in packaged builds. Names are the only user text in those lines.
- Re-read the Flatpak network permission when packaging. `--share=network` is required for multicast discovery, and the private-address check is the control that keeps that permission from becoming general internet access. Keep that check on every new connect path.
