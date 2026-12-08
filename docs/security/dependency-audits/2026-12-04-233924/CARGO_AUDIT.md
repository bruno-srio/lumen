# Cargo audit record

This file records one `cargo audit` execution. It does not change dependencies, and it does not mean the dependency tree is safer than it was before the record existed.

The original scanner text is in [cargo-audit-output.txt](cargo-audit-output.txt). The remediation plan is in [REMEDIATION_PLAN.md](REMEDIATION_PLAN.md). Nothing in either file has been applied to the tree.

## 1. Audit metadata

| Field | Value |
| --- | --- |
| Execution start | 2026-12-04 23:39:24 UTC |
| Execution end | 2026-12-04 23:39:26 UTC |
| Command | `cargo audit`, inside the `yeelight-dev` Toolbox, with the working directory set to this repository |
| Exit code | 0 |
| Cargo audit version | cargo-audit 0.23.0 |
| Rust version | rustc 1.99.1 (58cf8f9c3 2026-10-13) |
| Cargo version | cargo 1.99.1 (5f94df478 2026-08-27) |
| Git commit | `711d45873c9aa30d1b7451896318c3446682c883` |
| Branch | `security-lan-limits` |
| Advisory database | 1617 advisories loaded from `/home/bruno/.cargo/advisory-db` |
| Advisory database commit | `7720381ba9643c278c87f0a39c94c5e129d1522d` (2026-12-05 00:15:37 +0100) |
| Lockfile scope | 174 crate dependencies in `Cargo.lock` |
| Warnings reported | 5 |
| Unmaintained | 3 |
| Unsound | 1 |
| Yanked | 1 |
| Vulnerability errors | 0 |

The host does not have GTK, so Cargo for this project runs in the `yeelight-dev` Toolbox. `cargo audit` does not need GTK. The binary that ran is `/home/bruno/.cargo/bin/cargo-audit` 0.23.0, which the container sees because the home directory is mounted there. `rustc` and `cargo` on that `PATH` are the same 1.99.1 toolchain. There is no `deny.toml` and no `.cargo/audit.toml` in the repository. The exit code of 0 is cargo-audit's default for a lockfile that has informational warnings and a yanked crate, and no vulnerability advisory.

Standard output and standard error were captured as separate files. [cargo-audit-output.txt](cargo-audit-output.txt) is those bytes in this order: the four progress lines from standard error, the advisory report from standard output, and the final summary line from standard error. No line was edited. The report from standard output already ended with a blank line, so the summary line follows that blank line.

## 2. Executive summary

Cargo audit reported no vulnerability advisories. It reported the same five warnings as the [2026-12-03 record](../2026-12-03/CARGO_AUDIT.md): three informational unmaintained advisories for standalone zbus crates, one informational unsound advisory for `gettext-rs`, and one yanked-crate warning for `pin-project-lite` 0.2.17.

The installed versions are unchanged. `Cargo.toml` and `Cargo.lock` have no diff between the commit recorded on 2026-12-03 (`4399e374c81ae24ee591466a2d254f9def43649e`) and `711d45873c9aa30d1b7451896318c3446682c883`. The only commit in between records that earlier scan. None of the five findings is remediated.

`gettext-rs` 0.7.7 is still the locked version. The advisory's patched range is `>= 0.8.0`. crates.io also has 0.9.0, published 2026-11-29, which is inside that range. Lumen's requirement is `^0.7`, so `cargo update -p gettext-rs` cannot select either release. A dry run of `cargo update -p gettext-rs --precise 0.9.0` failed with `gettext-rs = "^0.7"` and did not change the lockfile.

`pin-project-lite` 0.2.17 is still yanked. 0.2.19, published 2026-12-02, is still the current non-yanked 0.2 release. A dry run of `cargo update -p pin-project-lite` would move the lockfile from 0.2.17 to 0.2.19. The dry run did not write the lockfile.

`zbus_names` 4.3.5, `zvariant` 5.15.1, and `zvariant_derive` 5.15.1 are still the newest standalone releases, and each advisory still has an empty patched-version list. `ashpd` 0.14.3, published 2026-11-21, depends on `zbus` 6.0.0, which is where those crates were merged. Lumen requires `ashpd` 0.13, and a dry run of `cargo update -p ashpd` locked nothing. The published `ashpd` 0.14.3 manifest sets `rust-version` to 1.89. Lumen's manifest sets `rust-version` to 1.87.

The highest practical priority in this record is P2. There is no P0 or P1 finding. The two P2 items have a published fix that this lockfile does not use. The three P3 items are maintenance advisories with a parent upgrade that also raises the Rust version Cargo will accept.

## 3. Summary table

| Advisory | Crate | Installed | Class | Direct | Patched version in the advisory | Priority | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| RUSTSEC-2026-0371 | zbus_names | 4.3.5 | Unmaintained (informational) | No | None | P3 | OPEN |
| RUSTSEC-2026-0370 | zvariant | 5.15.1 | Unmaintained (informational) | No | None | P3 | OPEN |
| RUSTSEC-2026-0372 | zvariant_derive | 5.15.1 | Unmaintained (informational) | No | None | P3 | OPEN |
| RUSTSEC-2026-0244 | gettext-rs | 0.7.7 | Unsound (informational) | Yes | `>= 0.8.0` | P2 | PATCH AVAILABLE |
| none in the scan | pin-project-lite | 0.2.17 | Yanked crate | No | not stated by the scan; 0.2.19 is the current non-yanked 0.2 release on crates.io | P2 | FIX AVAILABLE |

No CVSS score is present in the scan or in the RustSec advisory files for these ids. This record does not invent one.

## 4. Finding classification

### RUSTSEC-2026-0371 — zbus_names 4.3.5

Unmaintained dependency. The RustSec file sets `informational = "unmaintained"`. Cargo audit printed `Warning: unmaintained` and `Solution: No fixed upgrade is available!` Date: 2026-10-16. The patched list is empty. Title: `` `zbus_names` is unmaintained ``. The standalone crate was merged into `zbus` 6.0.0 as the `names` module.

crates.io lists 4.3.5 as the newest `zbus_names` release. It is the version in `Cargo.lock`. A dry run of `cargo update -p zbus_names` locked 0 packages.

### RUSTSEC-2026-0370 — zvariant 5.15.1

Unmaintained dependency. The RustSec file sets `informational = "unmaintained"`. Cargo audit printed `Warning: unmaintained` and `Solution: No fixed upgrade is available!` Date: 2026-10-16. The patched list is empty. Title: `` `zvariant` is unmaintained ``. The standalone crate was merged into `zbus` 6.0.0 as the `wire` module. The advisory points users of the GVariant format at `zgvariant`.

crates.io lists 5.15.1 as the newest `zvariant` release. A dry run of `cargo update -p zvariant` locked 0 packages.

### RUSTSEC-2026-0372 — zvariant_derive 5.15.1

Unmaintained dependency. The RustSec file sets `informational = "unmaintained"`. Cargo audit printed `Warning: unmaintained` and `Solution: No fixed upgrade is available!` Date: 2026-10-16. The patched list is empty. Title: `` `zvariant_derive` is unmaintained ``. The derive macros moved into `zbus` 6.0.0.

crates.io lists 5.15.1 as the newest `zvariant_derive` release. A dry run of `cargo update -p zvariant_derive` locked 0 packages.

### RUSTSEC-2026-0244 — gettext-rs 0.7.7

Unsound-code advisory. The RustSec file sets `informational = "unsound"` and categories `memory-corruption` and `thread-safety`. Cargo audit printed `Warning: unsound` and `Solution: Upgrade to >=0.8.0 (patched)`. Date: 2026-08-06. Affected functions: `gettext_rs::setlocale` and `gettext_rs::TextDomain::init`, both for `< 0.8.0`.

`setlocale` and `TextDomain::init` are safe functions before 0.8.0. They can call C locale and environment routines that are not synchronized with Rust's environment lock. Calling them while another thread uses the environment can be a data race, which Rust treats as undefined behavior. 0.8.0 marks both functions `unsafe` and documents when they may be called. The published advisory's affected-function list is those two functions. This record does not extend the finding to `gettext`.

crates.io lists 0.9.0 (2026-11-29) and 0.8.0 (2026-08-05) as later non-yanked releases. Both are inside `>= 0.8.0`. 0.7.7 is not yanked.

### Yanked crate — pin-project-lite 0.2.17

Yanked package warning. Cargo audit printed `Warning: yanked` and did not print a RustSec id, title, date, URL, or solution. The local advisory database has no advisory whose package is `pin-project-lite`. A different advisory, RUSTSEC-2026-0441, names `pin-utils` and mentions `pin-project-lite` as a replacement. `pin-utils` is not in this lockfile (`cargo tree -i pin-utils` reported no match).

crates.io, read on 2026-12-04, lists 0.2.19 as the newest release and as not yanked. 0.2.17 and 0.2.18 are yanked. The 0.2.19 changelog says 0.2.17 was yanked because of parser bugs fixed in 0.2.19. The first of those accepts `project_replace` and `PinnedDrop` on the same type, which can violate the pin drop guarantee. The others accept a handwritten `Drop` when `PinnedDrop` is disabled by `cfg`, a `PinnedDrop` impl for a different type, and unsupported trait names in `#[project(!Unpin)]`.

## 5. Dependency chains

`cargo tree -i` was run in the same Toolbox, against the current lockfile.

### zbus_names 4.3.5

Transitive.

`lumen` → `ashpd` 0.13.13 → `zbus` 5.19.0 → `zbus_names` 4.3.5.

`zbus_macros` 5.19.0, a proc-macro of `zbus` 5.19.0, also depends on it.

The `ashpd` 0.13.13 manifest requires `zbus` version `5.13` with default features disabled. That requirement cannot select `zbus` 6. A dry run of `cargo update -p zbus` locked 0 packages.

### zvariant 5.15.1

Transitive.

`lumen` → `ashpd` 0.13.13 → `zbus` 5.19.0 → `zvariant` 5.15.1.

The same version is also a dependency of `zbus_macros` 5.19.0 and of `zbus_names` 4.3.5.

### zvariant_derive 5.15.1

Transitive proc-macro.

`lumen` → `ashpd` 0.13.13 → `zbus` 5.19.0 → `zvariant` 5.15.1 → `zvariant_derive` 5.15.1.

It also sits under `zbus_macros` and `zbus_names` through the same `zvariant`.

### gettext-rs 0.7.7

Direct.

`lumen` → `gettext-rs` 0.7.7.

The root manifest depends on `gettext-rs` version `0.7` with the `gettext-system` feature. No other workspace member depends on it. `yeelight` and `yeelight-sim` do not.

### pin-project-lite 0.2.17

Transitive. One lockfile version. Direct parents, from `cargo tree -i pin-project-lite`:

| Parent | Version | Requirement in that parent's manifest |
| --- | --- | --- |
| async-broadcast | 0.7.2 | 0.2.13 |
| async-channel | 2.5.0 | 0.2.11 |
| event-listener | 5.4.2 | 0.2.12 |
| event-listener-strategy | 0.5.4 | 0.2.12 |
| futures-lite | 2.6.1 | 0.2.0 |
| futures-util | 0.3.34 | 0.2.6 |
| gio | 0.22.10 | 0.2 |
| ordered-stream | 0.2.0 | 0.2 |
| tokio | 1.54.1 | 0.2.11 |
| tracing | 0.1.44 | 0.2.9 |

Each of those reaches `lumen`, through `yeelight`, `ashpd`, `zbus`, the GTK crates, or a direct dependency. The strictest lower bound among those requirements is 0.2.13. 0.2.19 satisfies all of them. `pin-project-lite` 0.2.19 declares `rust-version` 1.37. Lumen declares 1.87.

## 6. Application-specific relevance

### Portal crates (RUSTSEC-2026-0371, RUSTSEC-2026-0370, RUSTSEC-2026-0372)

Lumen uses `ashpd` for the background portal and global shortcuts in `src/portals.rs`. That is why `zbus` 5 and these three crates are compiled into the application. Lumen's own sources do not name `zbus` or `zvariant`.

The three advisories describe the end of standalone maintenance. They do not name a parsing bug, a crash, or an affected function. The session bus is the peer for this code: a portal process, or another connection on that bus, supplies the messages `zvariant` decodes. Whether a future defect in that codec would be reachable that way is not established by these advisories. The concrete consequence today is that these crate versions will not receive further standalone fixes.

`zvariant_derive` runs at compile time. It is still part of the build that produces the portal client. This record does not treat the proc-macro boundary as a reason to drop the warning.

Lumen does not use the GVariant format itself, so `zgvariant` is not the migration path for this application.

`ashpd` 0.14.3 is a published parent that depends on `zbus` version `6.0.0` and re-exports `zbus::wire`. Its feature list still has `tokio`, `gtk4`, `background`, and `global_shortcuts`, which are the features Lumen enables. The 0.14.3 sources still contain the methods `src/portals.rs` calls: `Background::request`, `identifier`, `auto_start`, `reason`, `send`, `Request::response`, `Background::run_in_background`, `GlobalShortcuts::new`, `create_session`, `bind_shortcuts`, `receive_activated`, `NewShortcut::new`, `preferred_trigger`, `BindShortcutsOptions` (`Default`), `CreateSessionOptions` (`Default`), `WindowIdentifier::from_native`, and `Activated::shortcut_id`. `Activated`'s options map is `HashMap<String, OwnedVariant>` in 0.14.3 and `HashMap<String, OwnedValue>` in 0.13.13. `src/portals.rs` does not read that map. This comparison is a source reading. 0.14.3 was not compiled into Lumen.

The published `ashpd` 0.14.3 package sets `edition` to 2024 and `rust-version` to 1.89. The 0.14.0 release notes say the MSRV was lowered to 1.87. Cargo records the package `rust-version`, which is 1.89. crates.io lists `zbus` 6.6.0 as the current 6 release, also with `rust-version` 1.89. The `zbus` requirement `6.0.0` allows 6.6.0. The exact packages a future lockfile would select were not computed, because that requires editing `Cargo.toml`, which this assessment does not do.

The current compiler is 1.99.1, so it can compile a 1.89 crate. Lumen's own `rust-version` is 1.87, and [DEVELOPMENT.md](../../../DEVELOPMENT.md) says Rust 1.87 or newer. Adopting `ashpd` 0.14.3 makes 1.87 insufficient for a build that uses the published package metadata.

### gettext-rs (RUSTSEC-2026-0244)

Lumen calls the affected function. `src/main.rs` `init_locale` calls `setlocale(LocaleCategory::LcAll, "")` before `application::run`. A search of the Lumen sources found no use of `TextDomain::init`. Locale setup also calls `bindtextdomain`, `bind_textdomain_codeset`, and `textdomain`. Those three, and `gettext`, are not in the advisory's affected-function list. `gettext` is used throughout the UI.

The call is on the main thread. `init_schemas` may read or set `GSETTINGS_SCHEMA_DIR` on that same thread immediately before `init_locale`. Tracing, GTK resource registration, the GTK application, and any Tokio runtime start after `init_locale` returns. The portal runtime in `src/portals.rs` is created on first use, which is after startup. No second thread of Lumen's own creation is running at the `setlocale` call. A data race would require some other thread in the process to touch the environment during that call. This review did not find one in Lumen's startup sequence. That is not a proof that no library constructor has started a thread, and it does not make the 0.7.7 function sound.

The 0.8.0 and 0.9.0 sources were read, not compiled into Lumen. In both, `setlocale` and `TextDomain::init` are `unsafe`. `gettext`, `bindtextdomain`, `bind_textdomain_codeset`, and `textdomain` keep the same safe signatures Lumen already calls. The `gettext-system` feature is still present and still means `gettext-sys/gettext-system`.

0.9.0 maps `LocaleCategory` discriminants to `libc` constants and adds a `libc` dependency. 0.7.7 and 0.8.0 use fixed integers, with `LcAll = 6`. On this machine glibc defines `__LC_ALL` as 6, so the integer Lumen passes for `LcAll` matches the 0.7.7 discriminant. 0.9.0's changelog describes the mapping as the fix for platforms where those integers do not match, including Windows. Lumen only passes `LcAll`. `libc` 0.2.191 is already in `Cargo.lock`; the `gettext-rs` 0.9.0 crate lockfile also uses `libc` 0.2.191. 0.9.0 does not declare a `rust-version`.

0.9.0's safety text for `setlocale` says the safe window is to call it as early as possible, before other threads start and before POSIX signal handlers are enabled. Lumen's current order calls it before GTK and before the portal runtime. This record does not treat that order as a completed safety proof for an `unsafe` call.

### pin-project-lite 0.2.17

Lumen does not call `pin_project!`. The locked parents do, so the yanked macro is part of the build of Tokio, futures, tracing, the GTK crates, and `zbus`.

A search of those parents' source, at the versions in `Cargo.lock`, found no file that contains both `project_replace` and `PinnedDrop`. The files that contain one of them are:

- `project_replace`: `futures-util` 0.3.34 `src/unfold_state.rs` and `src/future/future/map.rs`; `ordered-stream` 0.2.0 `src/adapters.rs`; `tokio` 1.54.1 `src/future/maybe_done.rs`
- `PinnedDrop`: `async-channel` 2.5.0 `src/lib.rs`; `event-listener` 5.4.2 `src/lib.rs`; `gio` 0.22.10 `src/cancellable_future.rs`; `tokio` 1.54.1 `src/runtime/time/entry.rs` and `src/task/task_local.rs`; `tracing` 0.1.44 `src/instrument.rs`

The drop-guarantee combination described for 0.2.19 was not found in that search. The other rejected syntaxes were not each proven absent. This is not a demonstrated memory-safety bug in Lumen. It is a yanked transitive crate that the build still uses. 0.2.19 can also reject input that 0.2.17 compiled, so the update still has to be compiled before it can be called done.

## 7. Severity and priority

| Finding | Upstream class | Application exposure used for priority | Priority |
| --- | --- | --- | --- |
| RUSTSEC-2026-0244 | Informational, unsound; categories memory-corruption and thread-safety | The named function is called once, on the main thread, before Lumen starts GTK or Tokio. No race in that sequence was shown. The function remains the unsound safe API. A patched release exists and the manifest blocks it. | P2 |
| pin-project-lite 0.2.17 | Yanked. No RustSec severity. Upstream describes a pin drop-guarantee parser bug and other parser holes. | The macro is compiled into widely used parents. The specific `project_replace` plus `PinnedDrop` combination was not found in those parents. A compatible 0.2.19 is selectable without a manifest edit. | P2 |
| RUSTSEC-2026-0371, RUSTSEC-2026-0370, RUSTSEC-2026-0372 | Informational, unmaintained. No affected function. | The crates are in the portal client. No defect is stated. No patched standalone release exists. Clearing them means moving to `zbus` 6 through `ashpd` 0.14, which raises `rust-version` to 1.89. | P3 |

P2 is a meaningful dependency fix with a published replacement and a limited demonstrated exposure. P3 is a maintenance upgrade. Neither is an emergency release by itself. No finding is P0 or P1.

## 8. Historical comparison

Previous record: [2026-12-03](../2026-12-03/CARGO_AUDIT.md), commit `4399e374c81ae24ee591466a2d254f9def43649e`, 1597 advisories, the same five warnings, the same installed versions, exit code 0. That directory has no separate remediation plan. Its recommendations are in section 5 of that file.

| Question | Result |
| --- | --- |
| New advisories for this lockfile | None. The warning set is the same five. |
| Advisories that disappeared from the scan | None. |
| Version changes for the five crates | None. `Cargo.toml` and `Cargo.lock` are unchanged since `4399e374`. |
| Classification changes | None. |
| Previously recommended fixes | Still outstanding. No dependency was updated. |

The database grew from 1597 loaded advisories to 1617. Commits in the advisory database since 2026-12-03 touch `wasmtime`, `wasmtime-wasi-http`, `calamine`, `smartstring`, `libz-sys`, `hipstr`, `crypto-bigint`, and `bcrypt`. None of those names is a package in `Cargo.lock`. One of those commits says `smartstring` is no longer unmaintained. `smartstring` is not in this tree, so that withdrawal does not close a Lumen finding.

What this scan adds to the earlier recommendations, without changing their status:

- `gettext-rs` 0.9.0 is the current crates.io release and is inside the advisory's patched range. The earlier record named 0.8.0. `cargo update` still cannot select 0.8.0 or 0.9.0 while the requirement is `^0.7`.
- `cargo update -p pin-project-lite --dry-run` now shows `pin-project-lite v0.2.17 -> v0.2.19`. The earlier record recommended that refresh. It has not been applied.
- `ashpd` 0.14.3 is a concrete parent release that depends on `zbus` 6. The earlier record left that migration as future work without naming this release. Its published `rust-version` is 1.89.

A missing warning would not, by itself, mean a fix. Here the warnings are still present and the locked versions are still the ones the earlier scan named.

## 9. Limitations

- Patched releases were not compiled, and no dependency was updated. Dry runs of `cargo update` were used only to see what the resolver would do. The lockfile checksum stayed `27a5bd48c0b54ce03bbf9d5c5d055d6fe963e03c6bb64f23d4326f82e3bf8336`.
- The pin-project-lite conclusion about the drop-guarantee pattern is a source search of the locked parents named above. It is not a proof that every macro expansion is identical to 0.2.19, and it does not prove the other rejected syntaxes are absent.
- The `ashpd` 0.14.3 API notes are from the published crate sources. They are not a successful Lumen build.
- The joined scanner file is the two captured streams in the order described in section 1. It is not a single tty recording.
- No CVSS scores were available, so none are stated.
- This assessment did not install tools and did not change application source, manifests, the lockfile, or audit configuration.

## 10. References

- [cargo-audit-output.txt](cargo-audit-output.txt)
- [REMEDIATION_PLAN.md](REMEDIATION_PLAN.md)
- Previous dependency audit: [CARGO_AUDIT.md](../2026-12-03/CARGO_AUDIT.md), [cargo-audit-output.txt](../2026-12-03/cargo-audit-output.txt)
- https://rustsec.org/advisories/RUSTSEC-2026-0371
- https://rustsec.org/advisories/RUSTSEC-2026-0370
- https://rustsec.org/advisories/RUSTSEC-2026-0372
- https://rustsec.org/advisories/RUSTSEC-2026-0244
- https://github.com/z-galaxy/zbus/issues/2043
- https://github.com/gettext-rs/gettext-rs/issues/64
- https://github.com/gettext-rs/gettext-rs/pull/156
- https://crates.io/crates/gettext-rs
- https://crates.io/crates/pin-project-lite
- https://github.com/taiki-e/pin-project-lite/blob/v0.2.19/CHANGELOG.md
- https://crates.io/crates/ashpd
- https://github.com/bilelmoussaoui/ashpd/releases/tag/0.14.0
- Application assessment: [SECURITY_AUDIT.md](../../runs/lumen-2026-12-03/SECURITY_AUDIT.md)
- Remediation of that assessment: [REMEDIATION_REPORT.md](../../runs/lumen-2026-12-03/REMEDIATION_REPORT.md)
- Independent verification: [SECURITY_REAUDIT.md](../../runs/lumen-2026-12-03/SECURITY_REAUDIT.md)
