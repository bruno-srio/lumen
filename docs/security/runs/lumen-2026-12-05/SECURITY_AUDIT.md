# Stage 1 security assessment

Permanent copy of the Stage 1 assessment. The original Cursor plan remains at `.cursor/plans/lumen_comprehensive_security_assessment_2026-12-05.plan.md` and is not modified by remediation.

Run: `lumen-2026-12-05`

Reviewed tree: `2c6d40b` (Lumen 0.4.2 on `main`). Assessment date: 2026-12-05.

# Lumen comprehensive security assessment

Assessment only. Nothing in the repository was modified as part of Stage 1, and confirming this report does not apply fixes. Stage 2 remediation is recorded separately in [REMEDIATION_REPORT.md](REMEDIATION_REPORT.md) when complete.

## Executive summary

Lumen is a **local-first GTK 4 desktop application** with **no accounts, no cloud API, and no listening TCP server**. Its attack surface is overwhelmingly **the local network**: UDP discovery (1982) and outbound TCP control (55443), plus **user config** (`devices.json` under XDG config) and **Flatpak/XDG portals** (background run, global shortcuts).

Prior hardening (documented in [SECURITY.md](../../../SECURITY.md) and verified in [lumen-2026-12-03](../lumen-2026-12-03/SECURITY_REAUDIT.md)) addresses the worst LAN abuse cases: **8 KiB TCP read caps**, **64-device cap**, **RFC1918/link-local-only targets**, **TCP 55443-only for non-loopback control**, **live-session address hold**, and **sanitized persistence**. Those original Stage 1 findings (**LUMEN-01–05**) and **NEW-001** are **remediated in the tree reviewed** (see remediation status).

**Overall posture:** Appropriate for a trusted-home-LAN utility. **No critical or high exploitable vulnerabilities** were identified in application code under realistic deployment (Flatpak or host build, single local user). Residual risk is dominated by **inherent Yeelight protocol weakness** (no encryption/authentication) and **post-outage device identity takeover** within Lumen’s UI path.

**Main open items:** (1) **medium** business-logic risk when a bulb reconnects after outage; (2) **low** availability via filling the 64-device cap; (3) **supply-chain** hygiene (`gettext-rs` unsound advisory, yanked `pin-project-lite`, CI without `cargo audit`, floating Actions tags).

```mermaid
flowchart LR
  user[LocalUser] --> app[Lumen_GTK]
  app --> store[devices_json]
  app --> portals[XDG_Portals]
  lanPeer[LanPeer] -->|"UDP 1982"| app
  app -->|"TCP 55443 LAN only"| bulb[Yeelight_Bulb_or_Imposter]
```

## Application architecture (reconnaissance)

| Area | Detail |
| --- | --- |
| Languages | Rust 2021 (workspace: `lumen`, `yeelight`, `yeelight-sim`) |
| UI | GTK 4 / libadwaita, Blueprint UI |
| Async | Tokio (backend thread), async-channel to UI |
| Persistence | `serde_json` → `~/.config/io.github.bruno_srio.Lumen/devices.json` |
| Network | `yeelight` crate: discovery + long-lived TCP per device |
| Sandboxing | Flatpak: `--share=network`, Wayland, IPC, `dri` only (no home) |
| AuthN/Z | None (single-user desktop; device identity = self-asserted Yeelight `id`) |
| Entry points | `lumen` binary; dev tools `yeelight-sim`, `examples/control`, `examples/discover` (not installed by Meson) |

**Trust boundaries:** Untrusted LAN peers → discovery/control parsers → in-memory state → UI and config file. Local user → UI → backend commands (same trust as OS user).

## Audit coverage

| Category | Status |
| --- | --- |
| Authentication and identity | Reviewed — N/A (no accounts); device `id` spoofing reviewed |
| Authorization and access control | Reviewed — single user; no IDOR across tenants |
| Input validation and injection | Reviewed — JSON protocol, store sanitization, UI text |
| API and network security | Reviewed — LAN policy, CORS/CSRF N/A |
| Cryptography and secrets | Reviewed — no app secrets; protocol plaintext by design |
| Database / data integrity | Reviewed — JSON store only |
| File handling | N/A — no uploads |
| Business logic | Reviewed — relocate, caps, group fanout |
| Dependencies and supply chain | Partially reviewed — manifests + [dependency-audits](../../dependency-audits/); live `cargo audit` not re-run (advisory DB lock in sandbox) |
| Configuration and deployment | Reviewed — Flatpak manifest, CI workflow |
| Logging and monitoring | Reviewed — `tracing`, debug command logging |

## Remediation status (prior run `lumen-2026-12-03`)

| ID | Title | Status in reviewed tree |
| --- | --- | --- |
| LUMEN-01 | Unbounded TCP `read_line` | Fixed — `read_limited_line`, `MAX_MESSAGE_BYTES` |
| LUMEN-02 | Unlimited persisted devices | Fixed — `MAX_TRACKED_DEVICES`, `sanitize_devices` |
| LUMEN-03 | Live-session relocate | Fixed — `hold_address` while `Online` |
| LUMEN-04 | Arbitrary TCP port from discovery | Fixed — `allows_control` |
| LUMEN-05 | Example/library dial public IPs | Fixed — `allows_control` in `run_device`/`transact` |
| NEW-001 | Control-channel name uncapped | Fixed — `clean_text` in `LightState::apply_raw` (`props.rs`) |

## Findings summary

| ID | Vulnerability | Severity | Confidence | Component |
| --- | --- | --- | --- | --- |
| LUMEN-SEC-001 | Post-outage device identity takeover via discovery | MEDIUM | HIGH | `manager.rs`, protocol design |
| LUMEN-SEC-002 | LAN peer can exhaust 64-device cap (persisted) | LOW | HIGH | `manager.rs`, `store.rs` |
| LUMEN-SEC-003 | `Relocate` during backoff omits `allows_control` | LOW | MEDIUM | `connection.rs` |
| LUMEN-SEC-004 | Yeelight LAN protocol has no authentication (inherited) | INFORMATIONAL | HIGH | Ecosystem / [SECURITY.md](../../../SECURITY.md) |
| LUMEN-SEC-005 | `gettext-rs` 0.7.7 — RUSTSEC-2026-0244 (unsound) | LOW | MEDIUM | `Cargo.toml`, startup i18n |
| LUMEN-SEC-006 | `pin-project-lite` 0.2.17 yanked in lockfile | LOW | HIGH | `Cargo.lock` (transitive) |
| LUMEN-SEC-007 | Unmaintained `zbus_names` / `zvariant*` (transitive) | INFORMATIONAL | HIGH | Portal stack via `ashpd` |
| LUMEN-SEC-008 | CI supply chain: floating Actions, no advisory scan | INFORMATIONAL | HIGH | `.github/workflows/ci.yml` |
| LUMEN-SEC-009 | Discovery socket binds `0.0.0.0` | INFORMATIONAL | MEDIUM | `discovery.rs` |
| LUMEN-SEC-010 | Manual UDP probe to arbitrary LAN port | LOW | HIGH | `commands.rs`, `discovery.rs` |
| LUMEN-SEC-011 | Group/custom names lack `clean_text` on persist | LOW | MEDIUM | `store.rs`, group dialog |
| LUMEN-SEC-012 | Debug logs may include full command JSON | INFORMATIONAL | HIGH | `connection.rs`, `main.rs` |

## Detailed findings

### LUMEN-SEC-001 — Post-outage device identity takeover via discovery

**Severity:** Medium. **Confidence:** High. **Category:** Business logic / device identity.

**Affected location:**

- [crates/yeelight/src/manager.rs](../../../../crates/yeelight/src/manager.rs) — `hold_address` cleared on `Unavailable`; `ensure_device` relocates when `!hold_address`
- [docs/SECURITY.md](../../../SECURITY.md) — documents attacker can claim id when connection is down

**Description:** While a session is **online**, advertisements with the same `id` and a different `Location` are ignored (`hold_address`). When the session becomes **unavailable** (timeout, refused, closed), `hold_address` is cleared. The **next** valid discovery packet for that `id` triggers immediate `Relocate`, updates stored address via `DeviceSeen` → `remember_seen`, and sets `hold_address` **before** the new TCP session completes a successful Yeelight `get_prop` exchange.

**Attack scenario:** Attacker on the LAN monitors SSDP traffic, copies a bulb’s `id`. When the real bulb Wi‑Fi glitches or Lumen marks it unavailable, attacker sends crafted `NOTIFY` with victim `id` and attacker’s IP:55443. User sees the familiar card “online” and issues power/color commands; Lumen sends them to the attacker host (which may proxy or drop). Attacker could also impersonate responses.

**Potential impact:** **Integrity** of control through Lumen’s UI (user believes they control the original bulb). Does not grant OS-level privileges or expose credentials. Real bulbs remain controllable by any LAN peer directly (protocol limitation).

**Recommended remediation:**

1. After `Unavailable`, require **successful sync** (`get_prop` OK) before persisting a new `last_address` or showing `Online`.
2. Optionally require **user confirmation** when `id` is known but IP changed.
3. Document residual risk if accepting DHCP-style auto-relocate without proof.

**Regression tests:** Extend [crates/yeelight/tests/session.rs](../../../../crates/yeelight/tests/session.rs): after forced `Unavailable`, spoofed relocate must not update store until sync succeeds; legitimate bulb on new IP after old session dead should still work.

**References:** CWE-290 (spoofing); OWASP IoT — weak device identity; prior LUMEN-03 mitigation (partial).

### LUMEN-SEC-002 — LAN peer can exhaust 64-device cap (persisted)

**Severity:** Low. **Confidence:** High. **Category:** Availability / resource limits.

**Affected location:**

- [crates/yeelight/src/manager.rs](../../../../crates/yeelight/src/manager.rs) — `MAX_TRACKED_DEVICES`
- [src/store.rs](../../../../src/store.rs) — persist on `remember_seen`; manual `forget` only recovery

**Description:** A LAN peer can advertise up to **64** distinct valid device ids (each passing `validate_discovery`). Entries persist in `devices.json` and reconnect on launch. No bulk “forget unreachable” action.

**Attack scenario:** Malicious or buggy host floods `NOTIFY` with unique ids. User must forget devices one-by-one; new legitimate bulbs may be ignored until slots free.

**Potential impact:** **Availability** and UX degradation; modest disk/network use. Not RCE.

**Recommended remediation:** Optional “Remove all unreachable” / auto-expire entries not seen in N days; rate-limit new ids per source IP during a scan window.

**Regression tests:** Cap at 64 is covered in session tests; add rate-limit tests if implemented.

**References:** CWE-770; OWASP ASVS V12 resource limits.

### LUMEN-SEC-003 — `Relocate` during backoff omits `allows_control`

**Severity:** Low. **Confidence:** Medium. **Category:** Defense in depth / network policy.

**Affected location:**

- [crates/yeelight/src/connection.rs](../../../../crates/yeelight/src/connection.rs) — `dispatch_waiting`, `DeviceCommand::Relocate`

**Description:** In-session `Relocate` is re-checked in `connect_and_serve` (`allows_control`). **`dispatch_waiting`** assigns `*addr = new_addr` without validation when received during backoff/wait loops.

**Attack scenario:** Today only `ensure_device` sends `Relocate` after `allows_control`. A **future** caller or refactor could pass a disallowed address and have it queued until backoff ends.

**Potential impact:** Policy bypass if new code paths appear; **no current remote exploit** identified in the reviewed tree.

**Recommended remediation:** Call `allows_control(new_addr)` in `dispatch_waiting` and ignore invalid relocates (or share one `try_relocate` helper).

**Regression tests:** Unit test that disallowed `Relocate` during backoff does not change `addr` (see `connection::tests::relocate_honors_control_policy_during_backoff` when present).

**References:** CWE-1188 (initialization of resource with expired validation).

### LUMEN-SEC-004 — Yeelight LAN protocol has no authentication (inherited)

**Severity:** Informational. **Confidence:** High. **Category:** Architecture / cryptography.

**Affected location:** Entire `yeelight` crate; [SECURITY.md](../../../SECURITY.md), [LAN-CONTROL.md](../../../LAN-CONTROL.md)

**Description:** Discovery and commands are **plaintext** with **no mutual auth**. Anyone on the LAN can control bulbs with LAN control enabled.

**Recommended remediation:** User education (documented); network segmentation; do not port-forward 55443/1982. **Not fixable in Lumen alone.**

**References:** Yeelight LAN control documentation; OWASP IoT Top 10.

### LUMEN-SEC-005 — `gettext-rs` 0.7.7 (RUSTSEC-2026-0244 unsound)

**Severity:** Low. **Confidence:** Medium. **Category:** Dependencies / memory safety.

**Affected location:** [Cargo.toml](../../../../Cargo.toml), [src/main.rs](../../../../src/main.rs)

**Description:** Recorded audit ([CARGO_AUDIT.md](../../dependency-audits/2026-12-04-233924/CARGO_AUDIT.md)) flags **unsound** API in gettext-rs &lt; 0.8.0. Direct dependency; used during i18n init, not on bulb input path.

**Recommended remediation:** Bump to `gettext-rs` ≥ 0.8 per [REMEDIATION_PLAN.md](../../dependency-audits/2026-12-04-233924/REMEDIATION_PLAN.md).

**References:** RUSTSEC-2026-0244; OWASP ASVS V14 supply chain.

### LUMEN-SEC-006 — Yanked `pin-project-lite` 0.2.17

**Severity:** Low. **Confidence:** High. **Category:** Dependencies.

**Description:** Documented audit: crate version **yanked** on crates.io; 0.2.19 available via `cargo update -p pin-project-lite`.

**Recommended remediation:** Update lockfile; re-run `cargo audit`.

**References:** OWASP ASVS V14.

### LUMEN-SEC-007 — Unmaintained standalone zbus crates (transitive)

**Severity:** Informational. **Confidence:** High. **Category:** Dependencies / maintenance.

**Description:** RUSTSEC unmaintained advisories; upstream merged into `zbus` 6; Lumen pins `ashpd` 0.13 and `rust-version` 1.87.

**Recommended remediation:** Planned `ashpd` 0.14+ upgrade with Rust MSRV bump (see dependency [REMEDIATION_PLAN.md](../../dependency-audits/2026-12-04-233924/REMEDIATION_PLAN.md)).

**References:** RUSTSEC-2026-0370–0372.

### LUMEN-SEC-008 — CI supply chain hygiene

**Severity:** Informational. **Confidence:** High. **Category:** CI/CD.

**Affected location:** [.github/workflows/ci.yml](../../../../.github/workflows/ci.yml)

**Description:** Actions use **floating tags**; **no `cargo audit`** in CI; Flatpak job uses **`--privileged`** container.

**Recommended remediation:** Pin Actions to commit SHAs; add advisory scan job; minimize Flatpak privileges where the builder allows.

**References:** OWASP NCSC supply chain; SLSA.

### LUMEN-SEC-009 — Discovery socket binds all IPv4 interfaces

**Severity:** Informational. **Confidence:** Medium. **Category:** Network hardening.

**Affected location:** [crates/yeelight/src/discovery.rs](../../../../crates/yeelight/src/discovery.rs) — `bind_advert_socket` on `0.0.0.0`

**Recommended remediation:** Bind advert socket only to LAN interface list from `lan_ipv4_interfaces()` where feasible.

### LUMEN-SEC-010 — Manual UDP probe to arbitrary LAN port

**Severity:** Low. **Confidence:** High. **Category:** Network abuse (LAN-scoped).

**Affected location:** [src/commands.rs](../../../../src/commands.rs), [crates/yeelight/src/discovery.rs](../../../../crates/yeelight/src/discovery.rs)

**Description:** User-entered probe is not restricted to UDP 1982. Control connections still require `validate_discovery` + `allows_control` on reply.

**Recommended remediation:** Default manual probe to `DISCOVERY_PORT`; optional advanced port override.

**References:** CWE-918 (SSRF) — mitigated by LAN-only scope.

### LUMEN-SEC-011 — Group names and stored custom names lack `clean_text` on persist

**Severity:** Low. **Confidence:** Medium. **Category:** Input validation / local integrity.

**Affected location:** [src/store.rs](../../../../src/store.rs), [src/widgets/group_dialog.rs](../../../../src/widgets/group_dialog.rs)

**Description:** Bulb-derived fields are sanitized; **user-entered** group names and custom names may contain control characters or very long strings (groups unbounded), persisted to JSON and shown in GTK labels (not markup).

**Recommended remediation:** Apply `clean_text(..., MAX_TEXT_CHARS)` to custom names and group names on save; cap group name length in the dialog.

**Regression tests:** Store round-trip strips control characters; long names truncated (see `store` tests when present).

**References:** OWASP ASVS V5.

### LUMEN-SEC-012 — Debug logs may include full command JSON

**Severity:** Informational. **Confidence:** High. **Category:** Logging.

**Affected location:** [crates/yeelight/src/connection.rs](../../../../crates/yeelight/src/connection.rs), [src/main.rs](../../../../src/main.rs)

**Description:** At debug level, outbound commands (including `set_name` with user-chosen names) are logged.

**Recommended remediation:** Redact or shorten debug payloads; document safe logging in the bug report template.

**References:** OWASP ASVS V7 logging.

## Prioritized remediation roadmap

### Immediate attention

None (no critical/high findings).

### Medium priority

1. **LUMEN-SEC-001** — Defer address persistence / “online” UI until post-relocate sync succeeds; optional user prompt on IP change.

### Lower priority

2. **LUMEN-SEC-002** — Bulk forget / expiry for unreachable devices.
3. **LUMEN-SEC-003** — Validate `Relocate` in `dispatch_waiting`.
4. **LUMEN-SEC-005 / SEC-006** — Dependency updates per existing dependency remediation plan.
5. **LUMEN-SEC-010 / SEC-011** — Probe port policy and `clean_text` on user persistence fields.

### Longer-term / hygiene

6. **LUMEN-SEC-008** — CI pinning + `cargo audit`.
7. **LUMEN-SEC-009** — Interface-scoped discovery bind.
8. **LUMEN-SEC-012** — Debug log redaction.

**Dependencies:** SEC-005/006/007 can be one dependency PR series (MSRV bump before `ashpd` 0.14).

## Security gaps and limitations

- **No dynamic testing** against physical bulbs or a hostile network harness in this pass.
- **`cargo audit` not re-executed** in the assessment environment; dependency items are taken from [2026-12-04-233924](../../dependency-audits/2026-12-04-233924/CARGO_AUDIT.md).
- **Flatpak runtime** on user machines not exercised; sandbox inferred from manifest.
- **SEC-004** is inherited from Yeelight; not closable in Lumen alone.

## Additional security recommendations

1. Add **`cargo audit`** (or `cargo deny`) to CI.
2. Run **Clippy with `-D warnings`** on the `lumen` crate in CI.
3. Keep [SECURITY.md](../../../SECURITY.md) synchronized when changing `hold_address` / relocate rules.
4. See [TESTING.md](../../../TESTING.md) — security regression tests section — when adding fixes.

## Findings summary (count)

12 findings: 0 critical, 0 high, 1 medium, 5 low, 6 informational. No exploitable remote code execution path identified on the reviewed tree.